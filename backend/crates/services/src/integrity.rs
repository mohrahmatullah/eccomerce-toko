//! Verifikasi Play Integrity (SEC-12), standard request.
//!
//! `Stub` (dev/test) menerjemahkan token uji ke verdict; `Real` mendekode token lewat Google dan baru
//! dihubungkan saat deploy (tasks 8.1): sebelum itu `Real` menolak semua token (fail-closed).
//! Pemeriksaan verdict (`check_verdict`) sama untuk kedua mode.

use cache::keys::{self, Digest};
use cache::redis::RedisCache;
use chrono::{DateTime, Duration, Utc};
use sha2::{Digest as _, Sha256};

pub const MAX_TOKEN_AGE_SECS: i64 = 120;
pub const STUB_PACKAGE_WRONG: &str = "com.evil.fake";
pub const STUB_CERT_OK: &str = "STUB-CERT";
pub const STUB_REPLAY_NONCE: &str = "STUB-REPLAY-NONCE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityMode {
    Stub,
    Real,
}

impl IntegrityMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "STUB" => Some(Self::Stub),
            "REAL" => Some(Self::Real),
            _ => None,
        }
    }
    /// STUB hanya untuk dev/test; prod wajib REAL (M06). Dipanggil saat boot.
    pub fn validate_for_env(self, app_env: &str) -> Result<(), String> {
        if self == Self::Stub && app_env == "prod" {
            return Err("INTEGRITY_MODE=STUB tidak boleh dipakai bila APP_ENV=prod".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct IntegrityConfig {
    pub mode: IntegrityMode,
    /// SHA-256 sertifikat penandatangan resmi (`PLAY_INTEGRITY_CERT_SHA256_BUYER/SELLER`).
    pub cert_allowlist: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub package: String,
    pub app_recognized: bool,
    pub cert_sha256: String,
    pub meets_device_integrity: bool,
    pub issued_at: DateTime<Utc>,
    pub nonce: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum IntegrityError {
    #[error("token integritas tidak dikirim")]
    Missing,
    #[error("verifikasi gagal: {0}")]
    Failed(&'static str),
}

/// Nonce klien: `sha256(user_id‖request_hash‖timestamp_ms)` dalam hex.
pub fn expected_nonce(user_id: &str, request_hash: &str, timestamp_ms: i64) -> String {
    let mut h = Sha256::new();
    h.update(user_id.as_bytes());
    h.update(request_hash.as_bytes());
    h.update(timestamp_ms.to_string().as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Pemeriksaan verdict: paket = `X-App-Id`, dikenali Play, sertifikat resmi, integritas perangkat, usia, nonce.
pub fn check_verdict(
    v: &Verdict,
    expected_pkg: &str,
    cert_allowlist: &[String],
    expected_nonce: &str,
    now: DateTime<Utc>,
) -> Result<(), IntegrityError> {
    if v.package != expected_pkg {
        return Err(IntegrityError::Failed("PACKAGE_MISMATCH"));
    }
    if !v.app_recognized {
        return Err(IntegrityError::Failed("APP_NOT_RECOGNIZED"));
    }
    if !cert_allowlist
        .iter()
        .any(|c| c.eq_ignore_ascii_case(&v.cert_sha256))
    {
        return Err(IntegrityError::Failed("CERT_NOT_ALLOWED"));
    }
    if !v.meets_device_integrity {
        return Err(IntegrityError::Failed("DEVICE_INTEGRITY"));
    }
    if now - v.issued_at > Duration::seconds(MAX_TOKEN_AGE_SECS)
        || v.issued_at > now + Duration::seconds(30)
    {
        return Err(IntegrityError::Failed("TOKEN_AGE"));
    }
    if v.nonce != expected_nonce {
        return Err(IntegrityError::Failed("NONCE_MISMATCH"));
    }
    Ok(())
}

pub struct IntegrityRequest<'a> {
    pub user_id: &'a str,
    pub app_pkg: &'a str,
    pub request_hash: &'a str,
    pub token: Option<&'a str>,
    pub now: DateTime<Utc>,
}

pub struct IntegrityService {
    cfg: IntegrityConfig,
    redis: Option<RedisCache>,
}

impl IntegrityService {
    pub fn new(cfg: IntegrityConfig, redis: Option<RedisCache>) -> Self {
        Self { cfg, redis }
    }

    pub fn mode(&self) -> IntegrityMode {
        self.cfg.mode
    }

    /// Terjemahan token uji (konvensi STUB, design.md Gate 0) menjadi verdict.
    fn stub_verdict(req: &IntegrityRequest<'_>, token: &str) -> Option<(Verdict, String)> {
        let ts = req.now.timestamp_millis();
        let nonce = expected_nonce(req.user_id, req.request_hash, ts);
        let mut v = Verdict {
            package: req.app_pkg.to_owned(),
            app_recognized: true,
            cert_sha256: STUB_CERT_OK.into(),
            meets_device_integrity: true,
            issued_at: req.now,
            nonce: nonce.clone(),
        };
        // `replay_nonce` = nonce yang disimpan; dibuat unik per panggilan kecuali STUB-REPLAY.
        let mut stored = format!("{nonce}-{}", uuid::Uuid::new_v4());
        match token {
            "STUB-OK" => {}
            "STUB-REPLAY" => {
                stored = STUB_REPLAY_NONCE.into();
            }
            "STUB-FAIL-VERDICT" => v.app_recognized = false,
            "STUB-WRONG-PKG" => v.package = STUB_PACKAGE_WRONG.into(),
            "STUB-BAD-CERT" => v.cert_sha256 = "BAD-CERT".into(),
            "STUB-BAD-NONCE" => v.nonce = "nonce-dari-body-lain".into(),
            _ => return None,
        }
        Some((v, stored))
    }

    /// Verifikasi token; mengembalikan level integritas bila lolos. Nonce sekali pakai, fail-closed tanpa Redis.
    pub async fn verify(&self, req: &IntegrityRequest<'_>) -> Result<&'static str, IntegrityError> {
        let token = req
            .token
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or(IntegrityError::Missing)?;
        let (verdict, stored_nonce, allow, level) = match self.cfg.mode {
            IntegrityMode::Stub => {
                let (v, n) = Self::stub_verdict(req, token)
                    .ok_or(IntegrityError::Failed("UNKNOWN_STUB_TOKEN"))?;
                (v, n, vec![STUB_CERT_OK.to_owned()], "STUB")
            }
            IntegrityMode::Real => {
                // Dekode Google belum terhubung sebelum deploy: tolak (fail-closed).
                return Err(IntegrityError::Failed("REAL_DECODER_UNAVAILABLE"));
            }
        };
        let expected = expected_nonce(
            req.user_id,
            req.request_hash,
            verdict.issued_at.timestamp_millis(),
        );
        // Mode REAL membandingkan dengan nonce hitung ulang; STUB memakai hasil terjemahan di atas.
        let allowlist = if self.cfg.mode == IntegrityMode::Stub {
            allow
        } else {
            self.cfg.cert_allowlist.clone()
        };
        check_verdict(&verdict, req.app_pkg, &allowlist, &expected, req.now)?;
        let redis = self
            .redis
            .as_ref()
            .ok_or(IntegrityError::Failed("NONCE_STORE_DOWN"))?;
        let digest = Digest::of(&format!("{}|{}", req.user_id, stored_nonce));
        match redis.set_nx(&keys::integrity_nonce(&digest), "1").await {
            Ok(true) => Ok(level),
            Ok(false) => Err(IntegrityError::Failed("NONCE_REPLAY")),
            Err(_) => Err(IntegrityError::Failed("NONCE_STORE_DOWN")),
        }
    }
}
