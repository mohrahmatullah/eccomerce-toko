//! fraud-reputation: pembuatan strike transaksional beserta efek otomatis (blokir COD, suspend, blacklist
//! pembeli; peringatan, suspend, penurunan peringkat penjual), tier kepercayaan, job `RELEASE_COD_BAN` dan
//! `STRIKE_DECAY`, blacklist, flag pola SEC-24 dan insiden mock GPS. Semua dalam transaksi pemanggil.

use chrono::{DateTime, Duration, Utc};
use domain::fraud::{
    buyer_effects, seller_effects, should_demote, tier_for, BuyerThresholds, SellerThresholds,
    Tier, TrustRules,
};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use sqlx::{PgConnection, PgPool};
use std::sync::OnceLock;
use uuid::Uuid;

static PEPPER: OnceLock<Vec<u8>> = OnceLock::new();

/// Pepper HMAC blacklist (sama dengan `PASSWORD_PEPPER`); dipanggil sekali saat start.
pub fn init_pepper(pepper: &[u8]) {
    let _ = PEPPER.set(pepper.to_vec());
}

/// HMAC-SHA256(pepper, `jenis|nilai`): sama dengan `services::auth::blacklist_hash`.
pub fn blacklist_hash(kind: &str, value: &str) -> Option<Vec<u8>> {
    let pepper = PEPPER.get()?;
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(pepper).ok()?;
    mac.update(kind.as_bytes());
    mac.update(b"|");
    mac.update(value.as_bytes());
    Some(mac.finalize().into_bytes().to_vec())
}

async fn int_setting(conn: &mut PgConnection, key: &str) -> Result<i64, sqlx::Error> {
    let v: Value = sqlx::query_scalar("SELECT value FROM system_settings WHERE key = $1")
        .bind(key)
        .fetch_one(conn)
        .await?;
    v.as_i64()
        .ok_or_else(|| sqlx::Error::Protocol(format!("setting {key} bukan angka")))
}

pub struct NewStrike<'a> {
    pub target: &'a str,
    pub user_id: Uuid,
    pub order_id: Option<Uuid>,
    pub code: &'a str,
    pub note: Option<&'a str>,
    pub expiry_days: i64,
}

/// Menyisipkan strike lalu menerapkan efek otomatis, semuanya pada transaksi pemanggil
/// (rollback transisi ikut membatalkan strike dan efeknya).
pub async fn strike(
    conn: &mut PgConnection,
    s: &NewStrike<'_>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO strikes (id, target, user_id, order_id, code, points, note, expires_at, created_by, created_at) \
         VALUES ($1, $2::strike_target, $3, $4, $5, 1, $6, $7, 'SYSTEM', $8)",
    )
    .bind(Uuid::new_v4())
    .bind(s.target)
    .bind(s.user_id)
    .bind(s.order_id)
    .bind(s.code)
    .bind(s.note)
    .bind(now + Duration::days(s.expiry_days))
    .bind(now)
    .execute(&mut *conn)
    .await?;
    if s.target == "BUYER" {
        buyer_after_strike(conn, s.user_id, now).await
    } else {
        seller_after_strike(conn, s.user_id, now).await
    }
}

/// (aktif dalam jendela, aktif total) untuk `target`.
async fn counts(
    conn: &mut PgConnection,
    user_id: Uuid,
    target: &str,
    window_days: i64,
    now: DateTime<Utc>,
) -> Result<(i64, i64), sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE created_at >= $3 - make_interval(days => $4::int)), count(*) \
         FROM strikes WHERE user_id = $1 AND target = $2::strike_target \
           AND cancelled_at IS NULL AND expires_at > $3",
    )
    .bind(user_id)
    .bind(target)
    .bind(now)
    .bind(window_days as i32)
    .fetch_one(conn)
    .await
}

async fn schedule_release(
    conn: &mut PgConnection,
    user_id: Uuid,
    at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) VALUES ($1, 'RELEASE_COD_BAN', $2, $3, $4) \
         ON CONFLICT (dedupe_key) DO UPDATE SET run_at = EXCLUDED.run_at, status = 'PENDING', \
                attempts = 0, last_error = NULL, locked_at = NULL",
    )
    .bind(Uuid::new_v4())
    .bind(at)
    .bind(json!({ "user_id": user_id.to_string() }))
    .bind(format!("RELEASE_COD_BAN:{user_id}"))
    .execute(conn)
    .await?;
    Ok(())
}

async fn buyer_after_strike(
    conn: &mut PgConnection,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let window = int_setting(conn, "strike_window_days").await?;
    let (win, active) = counts(conn, user_id, "BUYER", window, now).await?;
    let e = buyer_effects(
        win,
        active,
        BuyerThresholds {
            cod_ban: int_setting(conn, "strike_threshold_cod_ban").await?,
            suspend: int_setting(conn, "strike_threshold_suspend").await?,
            blacklist: int_setting(conn, "strike_threshold_blacklist").await?,
        },
    );
    if e.cod_ban {
        let until = now + Duration::days(int_setting(conn, "cod_ban_days").await?);
        sqlx::query("UPDATE buyer_profiles SET cod_blocked_until = $2 WHERE user_id = $1")
            .bind(user_id)
            .bind(until)
            .execute(&mut *conn)
            .await?;
        schedule_release(conn, user_id, until).await?;
    }
    if e.suspend && !e.blacklist {
        let until = now + Duration::days(int_setting(conn, "buyer_suspend_days").await?);
        sqlx::query(
            "UPDATE users SET status = 'SUSPENDED', status_reason = 'STRIKES_THRESHOLD', status_until = $2 \
             WHERE id = $1 AND status = 'ACTIVE'",
        )
        .bind(user_id)
        .bind(until)
        .execute(&mut *conn)
        .await?;
    }
    if e.blacklist {
        blacklist_user(conn, user_id, "STRIKES_THRESHOLD", now).await?;
    }
    recompute_tier(conn, user_id, now).await
}

/// Blacklist PHONE dan semua DEVICE milik pengguna; akun menjadi `BLACKLISTED`. Tanpa pepper terinisialisasi
/// baris tidak dibuat (akun tetap `BLACKLISTED`).
pub async fn blacklist_user(
    conn: &mut PgConnection,
    user_id: Uuid,
    reason: &str,
    _now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let phone: Option<String> = sqlx::query_scalar("SELECT phone_e164 FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&mut *conn)
        .await?;
    let fps: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT device_fingerprint FROM devices WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *conn)
            .await?;
    let mut rows = vec![];
    if let Some(p) = phone {
        rows.push(("PHONE", p));
    }
    rows.extend(fps.into_iter().map(|f| ("DEVICE", f)));
    for (kind, value) in rows {
        if let Some(h) = blacklist_hash(kind, &value) {
            blacklist_add(conn, kind, &h, reason, None, None).await?;
        }
    }
    sqlx::query("UPDATE users SET status = 'BLACKLISTED', status_reason = $2 WHERE id = $1 AND status <> 'DELETED'")
        .bind(user_id)
        .bind(reason)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn blacklist_add(
    conn: &mut PgConnection,
    kind: &str,
    value_hash: &[u8],
    reason: &str,
    admin: Option<Uuid>,
    expires_at: Option<DateTime<Utc>>,
) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query(
        "INSERT INTO blacklists (id, kind, value_hash, reason, created_by, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (kind, value_hash) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(kind)
    .bind(value_hash)
    .bind(reason)
    .bind(admin)
    .bind(expires_at)
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

pub async fn blacklist_remove(
    conn: &mut PgConnection,
    kind: &str,
    value_hash: &[u8],
) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM blacklists WHERE kind = $1 AND value_hash = $2")
            .bind(kind)
            .bind(value_hash)
            .execute(conn)
            .await?
            .rows_affected()
            == 1,
    )
}

/// `true` bila (kind, hash) ada di blacklist dan belum kedaluwarsa.
pub async fn is_blacklisted(
    conn: &mut PgConnection,
    kind: &str,
    value_hash: &[u8],
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM blacklists WHERE kind = $1 AND value_hash = $2 \
                        AND (expires_at IS NULL OR expires_at > $3))",
    )
    .bind(kind)
    .bind(value_hash)
    .bind(now)
    .fetch_one(conn)
    .await
}

async fn trust_rules(conn: &mut PgConnection) -> Result<TrustRules, sqlx::Error> {
    Ok(TrustRules {
        regular_min: int_setting(conn, "regular_min_orders").await?,
        trusted_min: int_setting(conn, "trusted_min_orders").await?,
        trusted_min_rating_x10: int_setting(conn, "trusted_min_avg_rating_x10").await?,
    })
}

/// Menghitung ulang `trust` dari riwayat dan strike aktif (naik dan turun).
pub async fn recompute_tier(
    conn: &mut PgConnection,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let row: Option<(i32, Option<i64>)> = sqlx::query_as(
        "SELECT completed_orders, (avg_rating * 10)::bigint FROM buyer_profiles WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((completed, rating)) = row else {
        return Ok(());
    };
    let (_, active) = counts(conn, user_id, "BUYER", 0, now).await?;
    let rules = trust_rules(conn).await?;
    let tier = tier_for(i64::from(completed), active, rating, rules);
    sqlx::query("UPDATE buyer_profiles SET trust = $2::trust_tier WHERE user_id = $1")
        .bind(user_id)
        .bind(tier.as_str())
        .execute(conn)
        .await?;
    Ok(())
}

/// T15 selesai: tambah pesanan selesai lalu hitung ulang tier.
pub async fn after_completed(
    conn: &mut PgConnection,
    buyer_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE buyer_profiles SET completed_orders = completed_orders + 1 WHERE user_id = $1",
    )
    .bind(buyer_id)
    .execute(&mut *conn)
    .await?;
    recompute_tier(conn, buyer_id, now).await
}

async fn seller_after_strike(
    conn: &mut PgConnection,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let window = int_setting(conn, "strike_window_days").await?;
    let (win, _) = counts(conn, user_id, "SELLER", window, now).await?;
    let e = seller_effects(
        win,
        SellerThresholds {
            warn: int_setting(conn, "seller_strike_warn_threshold").await?,
            suspend: int_setting(conn, "seller_strike_suspend_threshold").await?,
        },
    );
    if e.warn {
        crate::order_notify::strike_warning(conn, user_id, win)
            .await
            .map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
    }
    if e.suspend {
        let store: Option<Uuid> = sqlx::query_scalar(
            "UPDATE stores SET status = 'SUSPENDED' WHERE owner_id = $1 AND status = 'ACTIVE' RETURNING id",
        )
        .bind(user_id)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(id) = store {
            flag(
                conn,
                "SELLER_SUSPENDED",
                "STORE",
                &id.to_string(),
                &json!({"user_id": user_id.to_string(), "strikes": win}),
            )
            .await?;
        }
    }
    Ok(())
}

/// Hitung ulang penurunan peringkat toko dari pesanan dalam jendela.
pub async fn recompute_demotion(
    conn: &mut PgConnection,
    store_id: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let days = int_setting(conn, "seller_demote_window_days").await?;
    let (total, bad): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE status IN ('AUTO_CANCELLED','REJECTED_BY_SELLER')) \
         FROM orders WHERE store_id = $1 AND created_at >= $2 - make_interval(days => $3::int)",
    )
    .bind(store_id)
    .bind(now)
    .bind(days as i32)
    .fetch_one(&mut *conn)
    .await?;
    let demote = should_demote(
        total,
        bad,
        int_setting(conn, "seller_demote_min_orders").await?,
        int_setting(conn, "seller_demote_ratio_pct").await?,
    );
    sqlx::query("UPDATE stores SET demoted = $2 WHERE id = $1 AND demoted <> $2")
        .bind(store_id)
        .bind(demote)
        .execute(conn)
        .await?;
    Ok(demote)
}

/// Dipanggil `order_flow::change` setelah transisi tersimpan (transaksi yang sama).
pub async fn after_transition(
    conn: &mut PgConnection,
    to: &str,
    buyer_id: Uuid,
    store_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    match to {
        "COMPLETED" => after_completed(conn, buyer_id, now).await,
        "AUTO_CANCELLED" | "REJECTED_BY_SELLER" => {
            recompute_demotion(conn, store_id, now).await.map(|_| ())
        }
        "CANCELLED_BY_BUYER" => cancel_patterns(conn, buyer_id, store_id, now).await,
        _ => Ok(()),
    }
}

/// Transisi SYSTEM bertipe string (`orders::apply_system_transition`): hanya penurunan peringkat.
pub async fn after_system_transition(
    conn: &mut PgConnection,
    order_id: Uuid,
    to: &str,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    if to == "AUTO_CANCELLED" {
        let store: Uuid = sqlx::query_scalar("SELECT store_id FROM orders WHERE id = $1")
            .bind(order_id)
            .fetch_one(&mut *conn)
            .await?;
        recompute_demotion(conn, store, now).await?;
    }
    Ok(())
}

/// Satu flag `OPEN` per (jenis, subjek); `true` bila flag baru dibuat.
pub async fn flag(
    conn: &mut PgConnection,
    kind: &str,
    subject_type: &str,
    subject_id: &str,
    detail: &Value,
) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query(
        "INSERT INTO fraud_flags (id, kind, subject_type, subject_id, detail) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (kind, subject_type, subject_id) WHERE status = 'OPEN' DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(kind)
    .bind(subject_type)
    .bind(subject_id)
    .bind(detail)
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

async fn lower_tier(conn: &mut PgConnection, user_id: Uuid) -> Result<(), sqlx::Error> {
    let cur: Option<String> =
        sqlx::query_scalar("SELECT trust::text FROM buyer_profiles WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&mut *conn)
            .await?;
    if let Some(c) = cur {
        sqlx::query("UPDATE buyer_profiles SET trust = $2::trust_tier WHERE user_id = $1")
            .bind(user_id)
            .bind(Tier::parse(&c).lower().as_str())
            .execute(conn)
            .await?;
    }
    Ok(())
}

/// SEC-24: banyak pembatalan satu perangkat (24 jam) dan pembatalan berulang ke toko yang sama (7 hari).
async fn cancel_patterns(
    conn: &mut PgConnection,
    buyer_id: Uuid,
    store_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let per_device = int_setting(conn, "pattern_cancel_per_device_24h").await?;
    let fps: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT device_fingerprint FROM devices WHERE user_id = $1")
            .bind(buyer_id)
            .fetch_all(&mut *conn)
            .await?;
    for fp in fps {
        let (n, users): (i64, Vec<Uuid>) = sqlx::query_as(
            "SELECT count(*), COALESCE(array_agg(DISTINCT o.buyer_id), '{}') FROM orders o \
             WHERE o.status = 'CANCELLED_BY_BUYER' AND o.cancelled_at >= $2 - interval '24 hours' \
               AND o.buyer_id IN (SELECT user_id FROM devices WHERE device_fingerprint = $1)",
        )
        .bind(&fp)
        .bind(now)
        .fetch_one(&mut *conn)
        .await?;
        if n >= per_device
            && flag(
                conn,
                "CANCEL_BURST_DEVICE",
                "DEVICE",
                &fp,
                &json!({"cancels_24h": n, "accounts": users.len()}),
            )
            .await?
        {
            for u in users {
                lower_tier(conn, u).await?;
            }
        }
    }
    let repeat = int_setting(conn, "pattern_repeat_store_cancel").await?;
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM orders WHERE buyer_id = $1 AND store_id = $2 \
         AND status = 'CANCELLED_BY_BUYER' AND cancelled_at >= $3 - interval '7 days'",
    )
    .bind(buyer_id)
    .bind(store_id)
    .bind(now)
    .fetch_one(&mut *conn)
    .await?;
    if n >= repeat
        && flag(
            conn,
            "REPEAT_STORE_CANCEL",
            "USER",
            &buyer_id.to_string(),
            &json!({"store_id": store_id.to_string(), "cancels_7d": n}),
        )
        .await?
    {
        lower_tier(conn, buyer_id).await?;
    }
    Ok(())
}

/// Akun pembeli aktif pada perangkat melebihi ambang: flag tanpa blokir otomatis.
pub async fn check_multi_account(
    conn: &mut PgConnection,
    fingerprint: &str,
) -> Result<bool, sqlx::Error> {
    let limit = int_setting(conn, "pattern_accounts_per_device").await?;
    let n: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT d.user_id) FROM devices d JOIN users u ON u.id = d.user_id \
         WHERE d.device_fingerprint = $1 AND u.role = 'BUYER' AND u.deleted_at IS NULL",
    )
    .bind(fingerprint)
    .fetch_one(&mut *conn)
    .await?;
    if n >= limit {
        return flag(
            conn,
            "MULTI_ACCOUNT_DEVICE",
            "DEVICE",
            fingerprint,
            &json!({"accounts": n}),
        )
        .await;
    }
    Ok(false)
}

/// Insiden mock GPS: strike `MOCK_GPS` + flag tepat saat insiden 24 jam mencapai ambang (sekali per jendela).
pub async fn mock_gps_incident(
    pool: &PgPool,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let need = int_setting(&mut tx, "mock_gps_strike_incidents").await?;
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM gps_integrity_events WHERE user_id = $1 AND event = 'MOCK_FLAG' \
         AND created_at > $2 - interval '24 hours'",
    )
    .bind(user_id)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    let recent: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM strikes WHERE user_id = $1 AND code = 'MOCK_GPS' \
                        AND created_at > $2 - interval '24 hours')",
    )
    .bind(user_id)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    if n < need || recent {
        return Ok(false);
    }
    let role: String = sqlx::query_scalar("SELECT role::text FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
    let days = int_setting(&mut tx, "strike_expiry_days").await?;
    strike(
        &mut tx,
        &NewStrike {
            target: if role == "SELLER" { "SELLER" } else { "BUYER" },
            user_id,
            order_id: None,
            code: "MOCK_GPS",
            note: Some("3 insiden mock GPS dalam 24 jam"),
            expiry_days: days,
        },
        now,
    )
    .await?;
    flag(
        &mut tx,
        "MOCK_GPS_REPEAT",
        "USER",
        &user_id.to_string(),
        &json!({"incidents_24h": n}),
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// Job `RELEASE_COD_BAN`: `Some(true)` dilepas, `None` dilewati (belum jatuh tempo atau sudah kosong).
pub async fn release_cod_ban(
    conn: &mut PgConnection,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<bool>, sqlx::Error> {
    let until: Option<Option<DateTime<Utc>>> = sqlx::query_scalar(
        "SELECT cod_blocked_until FROM buyer_profiles WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?;
    match until.flatten() {
        Some(u) if u <= now => {
            sqlx::query("UPDATE buyer_profiles SET cod_blocked_until = NULL WHERE user_id = $1")
                .bind(user_id)
                .execute(conn)
                .await?;
            Ok(Some(true))
        }
        _ => Ok(None),
    }
}

/// Job harian `STRIKE_DECAY`: hitung ulang tier pembeli yang punya strike dan penurunan peringkat toko.
/// Baris strike tidak dihapus. Mengembalikan (pembeli, toko) yang diproses.
pub async fn decay(
    conn: &mut PgConnection,
    now: DateTime<Utc>,
) -> Result<(usize, usize), sqlx::Error> {
    let buyers: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT user_id FROM strikes WHERE target = 'BUYER' AND created_at > $1 - interval '1 year' \
         UNION SELECT user_id FROM buyer_profiles WHERE trust <> 'NEW'",
    )
    .bind(now)
    .fetch_all(&mut *conn)
    .await?;
    for b in &buyers {
        recompute_tier(conn, *b, now).await?;
    }
    let stores: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM stores WHERE demoted OR id IN (SELECT store_id FROM orders WHERE created_at > $1 - interval '90 days')",
    )
    .bind(now)
    .fetch_all(&mut *conn)
    .await?;
    for s in &stores {
        recompute_demotion(conn, *s, now).await?;
    }
    Ok((buyers.len(), stores.len()))
}

/// Reset SUPER_ADMIN: strike aktif ditandai dibatalkan, efek dihitung ulang (blokir COD dan suspend karena
/// strike dilepas). Mengembalikan jumlah strike yang dibatalkan.
pub async fn reset_strikes(
    conn: &mut PgConnection,
    user_id: Uuid,
    admin: Uuid,
    reason: &str,
    now: DateTime<Utc>,
) -> Result<u64, sqlx::Error> {
    let n = sqlx::query(
        "UPDATE strikes SET cancelled_at = $2, cancelled_by = $3, cancel_reason = $4 \
         WHERE user_id = $1 AND cancelled_at IS NULL AND expires_at > $2",
    )
    .bind(user_id)
    .bind(now)
    .bind(admin)
    .bind(reason)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    sqlx::query("UPDATE buyer_profiles SET cod_blocked_until = NULL WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "UPDATE users SET status = 'ACTIVE', status_reason = NULL, status_until = NULL \
         WHERE id = $1 AND status = 'SUSPENDED' AND status_reason = 'STRIKES_THRESHOLD'",
    )
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    recompute_tier(conn, user_id, now).await?;
    Ok(n)
}
