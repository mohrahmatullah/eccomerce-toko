//! Housekeeping terjadwal (FRD SYS-05): purge OTP/token kedaluwarsa dan arsip log > 12 bulan.
//! Bukti sengketa (retensi 24 bulan) TIDAK PERNAH disentuh di sini; penghapusannya milik change
//! `disputes-refunds`. Penghapusan media yatim > 7 hari dimiliki `media-upload-pipeline` (butuh layanan S3).

use crate::queue::enqueue;
use crate::runner::Runner;
use chrono::{DateTime, Utc};
use domain::clock::Clock;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::sync::Arc;

pub const PURGE_EXPIRED_OTP: &str = "PURGE_EXPIRED_OTP";
pub const PURGE_EXPIRED_TOKENS: &str = "PURGE_EXPIRED_TOKENS";
pub const ARCHIVE_LOGS: &str = "ARCHIVE_LOGS";
/// Usia log (bulan) sebelum diarsipkan, FRD SYS-05.
pub const LOG_ARCHIVE_MONTHS: i32 = 12;

pub async fn purge_expired_otp(pool: &PgPool, now: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM otp_requests WHERE expires_at < $1")
            .bind(now)
            .execute(pool)
            .await?
            .rows_affected(),
    )
}

pub async fn purge_expired_tokens(pool: &PgPool, now: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM refresh_tokens WHERE expires_at < $1")
            .bind(now)
            .execute(pool)
            .await?
            .rows_affected(),
    )
}

/// Arsip log keamanan lama. Tabel yang boleh disentuh: `gps_integrity_events` saja.
/// Belum ada penyimpanan arsip di v1, sehingga baris lama dihapus (dicatat di `docs/runbook.md`).
pub async fn archive_logs(
    pool: &PgPool,
    now: DateTime<Utc>,
    max_age_months: i32,
) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(
        "DELETE FROM gps_integrity_events WHERE created_at < $1::timestamptz - make_interval(months => $2)",
    )
    .bind(now)
    .bind(max_age_months)
    .execute(pool)
    .await?
    .rows_affected())
}

/// Pasang handler standar pada runner.
pub fn register(runner: &mut Runner, clock: Arc<dyn Clock>) {
    let pool = runner.pool().clone();
    let (p, c) = (pool.clone(), clock.clone());
    runner.register(PURGE_EXPIRED_OTP, move |_| {
        let (p, c) = (p.clone(), c.clone());
        async move {
            purge_expired_otp(&p, c.now())
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    let (p, c) = (pool.clone(), clock.clone());
    runner.register(PURGE_EXPIRED_TOKENS, move |_| {
        let (p, c) = (p.clone(), c.clone());
        async move {
            purge_expired_tokens(&p, c.now())
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
    runner.register(ARCHIVE_LOGS, move |payload: Value| {
        let (p, c) = (pool.clone(), clock.clone());
        async move {
            let months = payload
                .get("max_age_months")
                .and_then(Value::as_i64)
                .and_then(|m| i32::try_from(m).ok())
                .unwrap_or(LOG_ARCHIVE_MONTHS);
            archive_logs(&p, c.now(), months)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    });
}

/// Antrekan job harian (idempoten lewat `dedupe_key` per tanggal). Mengembalikan jumlah job baru.
pub async fn ensure_scheduled(pool: &PgPool, now: DateTime<Utc>) -> Result<usize, sqlx::Error> {
    let day = now.format("%Y-%m-%d");
    let mut created = 0;
    for (job_type, payload) in [
        (PURGE_EXPIRED_OTP, json!({})),
        (PURGE_EXPIRED_TOKENS, json!({})),
        (
            ARCHIVE_LOGS,
            json!({ "max_age_months": LOG_ARCHIVE_MONTHS }),
        ),
    ] {
        let key = format!("{job_type}:{day}");
        if enqueue(pool, job_type, &payload, now, Some(&key))
            .await?
            .is_some()
        {
            created += 1;
        }
    }
    Ok(created)
}
