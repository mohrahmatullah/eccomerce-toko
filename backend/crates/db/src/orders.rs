//! Transisi status oleh sistem (worker). Kontrak yang dipakai handler job; change order-lifecycle-handover
//! memperluasnya dengan `OrderStateMachine` penuh. Trigger DB tetap menjaga pasangan transisi yang sah.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

/// Ubah status `from` -> `to` hanya bila status saat ini masih `from` (idempoten terhadap balapan).
/// Menulis `order_status_history` (aktor SYSTEM) dan, untuk status batal, `cancelled_at/by/reason`.
/// Mengembalikan `false` bila status sudah berubah (handler menandai job `SKIPPED`).
pub async fn apply_system_transition(
    conn: &mut PgConnection,
    order_id: Uuid,
    from: &str,
    to: &str,
    reason: Option<&str>,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let cancelled = to.contains("CANCELLED");
    let changed = sqlx::query(
        "UPDATE orders SET status = $3::order_status, \
                cancelled_at = CASE WHEN $5 THEN $6 ELSE cancelled_at END, \
                cancel_reason = CASE WHEN $5 THEN $4 ELSE cancel_reason END, \
                cancelled_by = CASE WHEN $5 THEN 'SYSTEM'::actor_type ELSE cancelled_by END \
         WHERE id = $1 AND status = $2::order_status",
    )
    .bind(order_id)
    .bind(from)
    .bind(to)
    .bind(reason)
    .bind(cancelled)
    .bind(now)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    if changed == 0 {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO order_status_history (order_id, from_status, to_status, actor, reason) \
         VALUES ($1, $2::order_status, $3::order_status, 'SYSTEM', $4)",
    )
    .bind(order_id)
    .bind(from)
    .bind(to)
    .bind(reason)
    .execute(&mut *conn)
    .await?;
    crate::fraud::after_system_transition(conn, order_id, to, now).await?;
    Ok(true)
}
