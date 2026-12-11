//! buyer-profile-reviews-privacy: `ANONYMISE_USER`, `EXPORT_USER_DATA`, `PURGE_DISPUTE_EVIDENCE`, `PURGE_KYC`.
//! Semua idempoten: menjalankan ulang tidak mengubah hasil dan tidak menimbulkan galat.

use crate::queue::enqueue;
use crate::registry::job_type;
use crate::runner::{Outcome, Runner};
use chrono::{DateTime, Utc};
use domain::clock::Clock;
use integrations::s3::S3Client;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

fn payload_uuid(p: &Value, key: &str) -> Result<Uuid, String> {
    p.get(key)
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("payload.{key} tidak valid"))
}

async fn int_setting(pool: &PgPool, key: &str) -> Result<i64, String> {
    let v: Value = sqlx::query_scalar("SELECT value FROM system_settings WHERE key = $1")
        .bind(key)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    v.as_i64()
        .ok_or_else(|| format!("setting {key} bukan angka"))
}

pub fn register(
    runner: &mut Runner,
    pool: PgPool,
    clock: Arc<dyn Clock>,
    s3: Option<Arc<S3Client>>,
) {
    let (p, c) = (pool.clone(), clock.clone());
    runner.register_outcome(job_type::ANONYMISE_USER, move |payload| {
        let (p, c) = (p.clone(), c.clone());
        async move {
            let user = payload_uuid(&payload, "user_id")?;
            let mut tx = p.begin().await.map_err(|e| e.to_string())?;
            let done = db::privacy::anonymise_user(&mut tx, user, c.now())
                .await
                .map_err(|e| e.to_string())?;
            tx.commit().await.map_err(|e| e.to_string())?;
            Ok(if done {
                Outcome::Done
            } else {
                Outcome::Skipped
            })
        }
    });

    let (p, c) = (pool.clone(), clock.clone());
    runner.register_outcome(job_type::PURGE_DISPUTE_EVIDENCE, move |_| {
        let (p, c) = (p.clone(), c.clone());
        async move {
            let months = int_setting(&p, "retention_dispute_evidence_months").await?;
            let mut conn = p.acquire().await.map_err(|e| e.to_string())?;
            let n = db::privacy::purge_dispute_evidence(&mut conn, c.now(), months)
                .await
                .map_err(|e| e.to_string())?;
            tracing::info!(removed = n, "PURGE_DISPUTE_EVIDENCE selesai");
            Ok(Outcome::Done)
        }
    });

    let (p, c) = (pool.clone(), clock.clone());
    runner.register_outcome(job_type::PURGE_KYC, move |_| {
        let (p, c) = (p.clone(), c.clone());
        async move {
            let months = int_setting(&p, "retention_kyc_months").await?;
            let mut conn = p.acquire().await.map_err(|e| e.to_string())?;
            let n = db::privacy::purge_kyc(&mut conn, c.now(), months)
                .await
                .map_err(|e| e.to_string())?;
            tracing::info!(stores = n, "PURGE_KYC selesai");
            Ok(Outcome::Done)
        }
    });

    runner.register_outcome(job_type::EXPORT_USER_DATA, move |payload| {
        let (p, c, s3) = (pool.clone(), clock.clone(), s3.clone());
        async move {
            let export_id = payload_uuid(&payload, "export_id")?;
            let user = payload_uuid(&payload, "user_id")?;
            let status: Option<String> =
                sqlx::query_scalar("SELECT status FROM user_exports WHERE id = $1 AND user_id = $2")
                    .bind(export_id)
                    .bind(user)
                    .fetch_optional(&p)
                    .await
                    .map_err(|e| e.to_string())?;
            if status.as_deref() != Some("PENDING") {
                return Ok(Outcome::Skipped);
            }
            let s3 = s3.ok_or_else(|| "S3_NOT_CONFIGURED".to_owned())?;
            let data = db::privacy::build_export(&p, user).await.map_err(|e| e.to_string())?;
            let body = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
            let key = format!("exports/{user}/{export_id}.json");
            s3.put_object(&key, "application/json", body).await.map_err(|e| e.to_string())?;
            let ttl = int_setting(&p, "export_file_ttl_hours").await?;
            let expires = c.now() + chrono::Duration::hours(ttl);
            let mut tx = p.begin().await.map_err(|e| e.to_string())?;
            sqlx::query(
                "UPDATE user_exports SET status = 'READY', object_key = $2, expires_at = $3 WHERE id = $1 AND status = 'PENDING'",
            )
            .bind(export_id)
            .bind(&key)
            .bind(expires)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
            let tokens: Vec<String> = sqlx::query_scalar(
                "SELECT fcm_token FROM devices WHERE user_id = $1 AND fcm_token IS NOT NULL AND NOT is_blocked",
            )
            .bind(user)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
            for token in tokens {
                db::outbox::enqueue(
                    &mut tx,
                    &db::outbox::NewOutbox {
                        channel: db::outbox::Channel::Fcm,
                        to_user_id: Some(user),
                        to_address: token,
                        order_id: None,
                        template: "data_ekspor_siap".into(),
                        params: json!({}),
                    },
                )
                .await
                .map_err(|e| e.to_string())?;
            }
            tx.commit().await.map_err(|e| e.to_string())?;
            Ok(Outcome::Done)
        }
    });
}

/// Jadwal harian retensi (idempoten lewat `dedupe_key` per tanggal). Mengembalikan jumlah job baru.
pub async fn ensure_scheduled(pool: &PgPool, now: DateTime<Utc>) -> Result<usize, sqlx::Error> {
    let day = now.format("%Y-%m-%d");
    let mut created = 0;
    for t in [job_type::PURGE_DISPUTE_EVIDENCE, job_type::PURGE_KYC] {
        let key = format!("{t}:{day}");
        if enqueue(pool, t, &json!({}), now, Some(&key))
            .await?
            .is_some()
        {
            created += 1;
        }
    }
    Ok(created)
}
