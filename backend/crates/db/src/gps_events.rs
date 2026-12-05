//! `gps_integrity_events` (SEC-10..13): hanya insiden yang disimpan; fix normal tidak pernah ditulis (BUY-GPS-03).

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

#[allow(clippy::too_many_arguments)]
pub async fn insert_event(
    pool: &PgPool,
    user_id: Uuid,
    device_id: Option<Uuid>,
    event: &str,
    point: Option<(f64, f64)>,
    accuracy_m: Option<f32>,
    detail: &Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO gps_integrity_events (user_id, device_id, event, point, accuracy_m, detail) \
         VALUES ($1, $2, $3, \
                 CASE WHEN $4::float8 IS NULL THEN NULL \
                      ELSE ST_SetSRID(ST_MakePoint($5::float8, $4::float8), 4326)::geography END, \
                 $6, $7)",
    )
    .bind(user_id)
    .bind(device_id)
    .bind(event)
    .bind(point.map(|p| p.0))
    .bind(point.map(|p| p.1))
    .bind(accuracy_m)
    .bind(detail)
    .execute(pool)
    .await?;
    Ok(())
}

/// Jumlah event `event` milik pengguna dalam `hours` jam terakhir.
pub async fn count_recent(
    pool: &PgPool,
    user_id: Uuid,
    event: &str,
    hours: i32,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM gps_integrity_events \
         WHERE user_id = $1 AND event = $2 AND created_at > now() - make_interval(hours => $3)",
    )
    .bind(user_id)
    .bind(event)
    .bind(hours)
    .fetch_one(pool)
    .await
}

/// Catat hasil Play Integrity terakhir pada perangkat (best effort).
pub async fn set_integrity_level(
    pool: &PgPool,
    device_id: Uuid,
    level: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE devices SET integrity_level = $2 WHERE id = $1")
        .bind(device_id)
        .bind(level)
        .execute(pool)
        .await?;
    Ok(())
}
