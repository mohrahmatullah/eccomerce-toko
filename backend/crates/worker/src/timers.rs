//! Penjadwalan timer order baru: pengingat 30% dan 70% lalu batal otomatis di 100% batas respons penjual.

use crate::registry::job_type;
use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

/// Antrekan job dengan `dedupe_key` per order+tipe dalam transaksi pemanggil (idempoten).
pub async fn enqueue_conn(
    conn: &mut PgConnection,
    kind: &str,
    order_id: Uuid,
    run_at: DateTime<Utc>,
    dedupe_suffix: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) VALUES ($1,$2,$3,$4,$5) \
         ON CONFLICT (dedupe_key) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(kind)
    .bind(run_at)
    .bind(json!({ "order_id": order_id.to_string() }))
    .bind(format!("{kind}:{order_id}{dedupe_suffix}"))
    .execute(conn)
    .await?;
    Ok(())
}

/// Dipanggil saat order dibuat (dalam transaksi order). `timeout_sec` = `seller_response_timeout_sec`.
pub async fn schedule_seller_timers(
    conn: &mut PgConnection,
    order_id: Uuid,
    created_at: DateTime<Utc>,
    timeout_sec: i64,
) -> Result<(), sqlx::Error> {
    let at = |pct: i64| created_at + Duration::seconds(timeout_sec * pct / 100);
    enqueue_conn(conn, job_type::SELLER_REMINDER_1, order_id, at(30), "").await?;
    enqueue_conn(conn, job_type::SELLER_REMINDER_2, order_id, at(70), "").await?;
    enqueue_conn(
        conn,
        job_type::AUTO_CANCEL_SELLER_TIMEOUT,
        order_id,
        at(100),
        "",
    )
    .await
}
