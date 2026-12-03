//! Mengantrekan job. `dedupe_key` UNIK: job kedua dengan kunci sama tidak membuat baris baru (E09).

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

/// Antrekan job. Mengembalikan `Some(id)` bila baris baru dibuat, `None` bila `dedupe_key` sudah ada.
pub async fn enqueue(
    pool: &PgPool,
    job_type: &str,
    payload: &Value,
    run_at: DateTime<Utc>,
    dedupe_key: Option<&str>,
) -> Result<Option<Uuid>, sqlx::Error> {
    let id = Uuid::new_v4();
    let inserted = sqlx::query(
        "INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) VALUES ($1,$2,$3,$4,$5)
         ON CONFLICT (dedupe_key) DO NOTHING",
    )
    .bind(id)
    .bind(job_type)
    .bind(run_at)
    .bind(payload)
    .bind(dedupe_key)
    .execute(pool)
    .await?
    .rows_affected();
    Ok((inserted == 1).then_some(id))
}
