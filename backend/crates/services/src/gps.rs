//! Pemeriksaan lokasi (BUY-GPS-02/03, SEC-10..15): validasi fix, integritas perangkat, heuristik server,
//! kebijakan mock. Posisi hanya diterima sebagai parameter; yang disimpan hanya insiden dan fix terakhir di Redis.

use crate::integrity::{IntegrityError, IntegrityRequest, IntegrityService};
use crate::settings::SettingsService;
use crate::tokens::Audience;
use cache::keys::{self, Digest};
use cache::redis::RedisCache;
use chrono::{DateTime, TimeZone, Utc};
use domain::clock::Clock;
use domain::geo::GpsFix;
use domain::gps_risk::{assess, Decision, Event, Thresholds};
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

pub const MOCK_THRESHOLD_COUNT: i64 = 3;
pub const MOCK_THRESHOLD_HOURS: i32 = 24;
pub const CH_MOCK_THRESHOLD: &str = "gps.mock_threshold_reached";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpsReject {
    /// `(field, issue)` dari validasi fix.
    Validation(Vec<(&'static str, &'static str)>),
    /// `MOCK_LOCATION_DETECTED`; `issue` per sinyal (`MOCK_FLAG`, `IMPOSSIBLE_SPEED`, `ACCURACY_ANOMALY`).
    Mock(Vec<&'static str>),
    /// `INTEGRITY_FAILED`.
    Integrity,
    Internal(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpsOutcome {
    pub ok: bool,
    pub reason: Option<&'static str>,
}

pub struct GpsInput<'a> {
    pub user_id: Uuid,
    pub device_id: Option<Uuid>,
    pub app_pkg: &'a str,
    pub fix: GpsFix,
    pub integrity_token: Option<&'a str>,
    pub request_hash: &'a str,
}

pub struct GpsService {
    pool: PgPool,
    redis: Option<RedisCache>,
    settings: SettingsService,
    integrity: IntegrityService,
    clock: Arc<dyn Clock>,
}

fn me(e: impl std::fmt::Display) -> GpsReject {
    GpsReject::Internal(e.to_string())
}

impl GpsService {
    pub fn new(
        pool: PgPool,
        redis: Option<RedisCache>,
        settings: SettingsService,
        integrity: IntegrityService,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            pool,
            redis,
            settings,
            integrity,
            clock,
        }
    }

    async fn setting_u32(&self, key: &str) -> Result<u32, GpsReject> {
        self.settings
            .get(key)
            .await
            .map_err(me)?
            .as_u64()
            .map(|n| n as u32)
            .ok_or_else(|| GpsReject::Internal(format!("setting {key} bukan bilangan")))
    }

    async fn record(&self, i: &GpsInput<'_>, event: &str, detail: serde_json::Value) {
        let f = &i.fix;
        if let Err(e) = db::gps_events::insert_event(
            &self.pool,
            i.user_id,
            i.device_id,
            event,
            Some((f.lat, f.lng)),
            Some(f.accuracy_m as f32),
            &detail,
        )
        .await
        {
            tracing::warn!(error = %e, event, "gagal mencatat gps_integrity_events");
            return;
        }
        if event == "MOCK_FLAG" {
            // fraud-reputation: tiga insiden mock dalam 24 jam menjadi strike MOCK_GPS (best effort).
            if let Err(e) =
                db::fraud::mock_gps_incident(&self.pool, i.user_id, self.clock.now()).await
            {
                tracing::warn!(error = %e, "gagal memproses insiden mock GPS");
            }
        }
    }

    async fn previous(&self, user: &Digest) -> Option<((f64, f64), DateTime<Utc>)> {
        let raw = match self.redis.as_ref()?.get(&keys::gps_last(user)).await {
            Ok(v) => v?,
            // Redis mati: cek kecepatan fail-open (pengguna sah tidak ditolak).
            Err(e) => {
                tracing::warn!(error = %e, "gps:last tidak terbaca, cek kecepatan dilewati");
                return None;
            }
        };
        let mut p = raw.split(',');
        let lat = p.next()?.parse().ok()?;
        let lng = p.next()?.parse().ok()?;
        let ms: i64 = p.next()?.parse().ok()?;
        Some(((lat, lng), Utc.timestamp_millis_opt(ms).single()?))
    }

    pub async fn check(&self, i: &GpsInput<'_>) -> Result<GpsOutcome, GpsReject> {
        let now = self.clock.now();
        let problems = i.fix.validate(now);
        if !problems.is_empty() {
            return Err(GpsReject::Validation(problems));
        }
        let uid = i.user_id.to_string();
        // Audience web tidak punya Play Integrity (frd-review A43): cek integritas dilewati,
        // sedangkan mock dan loncat kecepatan tetap dinilai di bawah.
        let level = if matches!(
            crate::tokens::app_pkg_audience(i.app_pkg),
            Some(Audience::SellerWeb | Audience::AdminWeb)
        ) {
            "WEB"
        } else {
            match self
                .integrity
                .verify(&IntegrityRequest {
                    user_id: &uid,
                    app_pkg: i.app_pkg,
                    request_hash: i.request_hash,
                    token: i.integrity_token,
                    now,
                })
                .await
            {
                Ok(level) => level,
                Err(IntegrityError::Missing) => return Err(GpsReject::Integrity),
                Err(IntegrityError::Failed(why)) => {
                    self.record(i, "INTEGRITY_FAIL", json!({ "why": why }))
                        .await;
                    return Err(GpsReject::Integrity);
                }
            }
        };
        let policy = self.settings.get("mock_gps_policy").await.map_err(me)?;
        let block_mock = policy.as_str() != Some("WARN");
        let th = Thresholds {
            challenge_min: self.setting_u32("gps_risk_challenge_min").await?,
            block_min: self.setting_u32("gps_risk_block_min").await?,
        };
        let user_digest = Digest::of(&uid);
        let prev = self.previous(&user_digest).await;
        // Kebijakan mock ditangani terpisah supaya WARN tidak ikut menaikkan skor blokir.
        let mut clean = i.fix.clone();
        clean.is_mock = false;
        let a = assess(&clean, prev, th);

        for ev in &a.events {
            self.record(i, ev.as_str(), json!({ "score": a.score }))
                .await;
        }
        if i.fix.is_mock {
            let before = db::gps_events::count_recent(
                &self.pool,
                i.user_id,
                "MOCK_FLAG",
                MOCK_THRESHOLD_HOURS,
            )
            .await
            .map_err(me)?;
            let n = before + 1;
            let flagged = n >= MOCK_THRESHOLD_COUNT;
            self.record(
                i,
                Event::MockFlag.as_str(),
                json!({ "policy": if block_mock { "BLOCK" } else { "WARN" }, "count_24h": n, "flagged_for_review": flagged }),
            )
            .await;
            if n == MOCK_THRESHOLD_COUNT {
                self.publish_threshold(i, n).await;
            }
        }

        let mut issues: Vec<&'static str> = vec![];
        if i.fix.is_mock && block_mock {
            issues.push(Event::MockFlag.as_str());
        }
        if a.decision == Decision::Block {
            issues.extend(a.events.iter().map(|e| e.as_str()));
        }
        if !issues.is_empty() {
            return Err(GpsReject::Mock(issues));
        }

        // Hanya fix yang lolos menjadi pembanding berikutnya (fix lompat tidak menjadi baseline).
        if let Some(r) = &self.redis {
            let val = format!(
                "{},{},{}",
                i.fix.lat,
                i.fix.lng,
                i.fix.captured_at.timestamp_millis()
            );
            if let Err(e) = r.set(&keys::gps_last(&user_digest), &val).await {
                tracing::warn!(error = %e, "gps:last gagal ditulis");
            }
        }
        if let Some(d) = i.device_id {
            let _ = db::gps_events::set_integrity_level(&self.pool, d, level).await;
        }
        Ok(if a.decision == Decision::Challenge {
            GpsOutcome {
                ok: false,
                reason: Some("ACCURACY_LOW"),
            }
        } else if i.fix.is_mock {
            GpsOutcome {
                ok: true,
                reason: Some("MOCK_WARN"),
            }
        } else {
            GpsOutcome {
                ok: true,
                reason: None,
            }
        })
    }

    /// Publikasi sekali saat hitungan mencapai ambang; dikonsumsi `fraud-reputation`. Gagal publish tidak menolak pengguna.
    async fn publish_threshold(&self, i: &GpsInput<'_>, count: i64) {
        let payload = json!({ "user_id": i.user_id.to_string(), "device_id": i.device_id.map(|d| d.to_string()), "count": count }).to_string();
        tracing::warn!(user_id = %i.user_id, count, "gps.mock_threshold_reached");
        if let Some(r) = &self.redis {
            if let Err(e) = r.publish(CH_MOCK_THRESHOLD, &payload).await {
                tracing::warn!(error = %e, "publish gps.mock_threshold_reached gagal");
            }
        }
    }
}
