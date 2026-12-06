//! order-lifecycle-handover: helper bersama rute pesanan (pembeli, penjual, admin): jam, galat alur,
//! setting, publikasi real-time, kursor, dan bentuk JSON yang aman (tanpa PIN, nomor sesuai aturan buka).

use super::seller_store::db_err;
use crate::error::{AppError, ErrorKind};
use crate::state::AppState;
use chrono::{DateTime, Utc};
use db::order_flow::{FlowError, Published};
use domain::clock::{Clock, OffsetClock};
use domain::order_state::Status;
use serde_json::{json, Value};
use sqlx::postgres::PgRow;
use sqlx::Row;
use uuid::Uuid;

pub const MSG_TRANSITION: &str = "Perubahan status tidak diizinkan.";

pub fn now(state: &AppState) -> DateTime<Utc> {
    if state.config.notify.e2e_test_hooks {
        OffsetClock.now()
    } else {
        Utc::now()
    }
}

pub fn flow_err(e: FlowError) -> AppError {
    match e {
        FlowError::NotFound => AppError::not_found(),
        FlowError::Invalid => AppError::new(ErrorKind::INVALID_STATE_TRANSITION),
        FlowError::VersionConflict => AppError::new(ErrorKind::VERSION_CONFLICT)
            .with_message("Pesanan sudah berubah, muat ulang."),
        FlowError::InsufficientStock => AppError::new(ErrorKind::INSUFFICIENT_STOCK),
        FlowError::Db(e) => db_err(e),
    }
}

pub async fn int_setting(state: &AppState, key: &str) -> Result<i64, AppError> {
    state
        .settings
        .get(key)
        .await
        .map_err(AppError::internal)?
        .as_i64()
        .ok_or_else(|| AppError::internal(format!("setting {key} bukan angka")))
}

pub async fn bool_setting(state: &AppState, key: &str) -> Result<bool, AppError> {
    state
        .settings
        .get(key)
        .await
        .map_err(AppError::internal)?
        .as_bool()
        .ok_or_else(|| AppError::internal(format!("setting {key} bukan boolean")))
}

/// Publikasi `{order_id,status,version}` ke `ch:orders:{store}` dan `ch:orders:admin` setelah commit.
/// Redis mati tidak menggagalkan aksi: klien jatuh ke polling `updated_since`.
pub async fn publish(state: &AppState, p: &Published) {
    if let Some(r) = &state.redis {
        let msg = p.payload();
        let _ = r
            .publish(&cache::keys::ch_orders(&p.store_id.to_string()), &msg)
            .await;
        let _ = r.publish(cache::keys::CH_ORDERS_ADMIN, &msg).await;
    }
}

pub fn cursor_decode(c: Option<&str>) -> Result<Option<(DateTime<Utc>, Uuid)>, AppError> {
    let Some(c) = c else { return Ok(None) };
    let bad = || AppError::validation("cursor", "INVALID");
    let (ts, id) = c.split_once('_').ok_or_else(bad)?;
    let micros: i64 = ts.parse().map_err(|_| bad())?;
    Ok(Some((
        DateTime::from_timestamp_micros(micros).ok_or_else(bad)?,
        Uuid::parse_str(id).map_err(|_| bad())?,
    )))
}

pub fn cursor_encode(at: DateTime<Utc>, id: Uuid) -> String {
    format!("{}_{id}", at.timestamp_micros())
}

pub fn parse_since(v: Option<&str>) -> Result<Option<DateTime<Utc>>, AppError> {
    match v {
        None | Some("") => Ok(None),
        Some(s) => DateTime::parse_from_rfc3339(s)
            .map(|d| Some(d.with_timezone(&Utc)))
            .map_err(|_| AppError::validation("updated_since", "INVALID")),
    }
}

/// `DELIVERY_FAILED` non-final selama jendela sanggah (keputusan R2).
pub fn is_final(
    status: &str,
    failed_at: Option<DateTime<Utc>>,
    contest_h: i64,
    now: DateTime<Utc>,
) -> bool {
    let contest_open = failed_at.is_some_and(|t| now < t + chrono::Duration::hours(contest_h));
    Status::parse(status).is_some_and(|s| s.is_final(contest_open))
}

/// `+62812****0001`: sisakan awal dan 4 digit akhir.
pub fn mask_phone(p: &str) -> String {
    let n = p.chars().count();
    if n <= 8 {
        return "****".to_owned();
    }
    let head: String = p.chars().take(6).collect();
    let tail: String = p.chars().skip(n - 4).collect();
    format!("{head}****{tail}")
}

pub async fn items_json(state: &AppState, order_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query(
        "SELECT product_id, product_name, unit::text AS unit, unit_price, qty::float8 AS qty, line_total, note \
         FROM order_items WHERE order_id = $1 ORDER BY product_name, id",
    )
    .bind(order_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(rows
        .iter()
        .map(|r| {
            json!({
                "product_id": r.get::<Uuid, _>("product_id"),
                "product_name": r.get::<String, _>("product_name"),
                "unit": r.get::<String, _>("unit"),
                "unit_price": r.get::<i64, _>("unit_price"),
                "qty": r.get::<f64, _>("qty"),
                "line_total": r.get::<i64, _>("line_total"),
                "note": r.get::<Option<String>, _>("note"),
            })
        })
        .collect())
}

pub async fn timeline_json(state: &AppState, order_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query(
        "SELECT from_status::text AS f, to_status::text AS t, actor::text AS a, reason, created_at \
         FROM order_status_history WHERE order_id = $1 ORDER BY id",
    )
    .bind(order_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(rows
        .iter()
        .map(|r| {
            json!({
                "from": r.get::<Option<String>, _>("f"),
                "to": r.get::<String, _>("t"),
                "actor": r.get::<String, _>("a"),
                "reason": r.get::<Option<String>, _>("reason"),
                "at": r.get::<DateTime<Utc>, _>("created_at"),
            })
        })
        .collect())
}

/// Kolom dasar pesanan yang dipakai semua peran (makro agar bisa dirangkai `concat!`).
macro_rules! base_cols {
    () => {
        "o.id, o.order_code, o.short_code, o.status::text AS status, o.version, o.total_amount, \
    o.subtotal_amount, o.delivery_fee, o.distance_m, o.expires_at, o.created_at, o.updated_at, o.accepted_at, \
    o.dispatched_at, o.delivered_at, o.completed_at, o.cancelled_at, o.cancel_reason, o.cancelled_by::text AS cancelled_by, \
    o.delivery_failed_at, o.delivery_failed_final_at, o.complaint_deadline_at, o.dispatch_deadline_at, o.seller_phone_revealed, o.store_id, \
    s.name AS store_name, (SELECT count(*) FROM order_items i WHERE i.order_id = o.id) AS items_count"
    };
}
pub(crate) use base_cols;

pub fn base_json(r: &PgRow, contest_h: i64, now: DateTime<Utc>) -> Value {
    let status: String = r.get("status");
    let failed_at: Option<DateTime<Utc>> = r.get("delivery_failed_at");
    let finalized: Option<DateTime<Utc>> = r.get("delivery_failed_final_at");
    json!({
        "id": r.get::<Uuid, _>("id"),
        "order_code": r.get::<String, _>("order_code"),
        "short_code": r.get::<String, _>("short_code"),
        "is_final": finalized.is_some() || is_final(&status, failed_at, contest_h, now),
        "status": status,
        "version": r.get::<i32, _>("version"),
        "total_amount": r.get::<i64, _>("total_amount"),
        "subtotal_amount": r.get::<i64, _>("subtotal_amount"),
        "delivery_fee": r.get::<i64, _>("delivery_fee"),
        "distance_m": r.get::<i32, _>("distance_m"),
        "items_count": r.get::<i64, _>("items_count"),
        "store": {"id": r.get::<Uuid, _>("store_id"), "name": r.get::<String, _>("store_name")},
        "expires_at": r.get::<Option<DateTime<Utc>>, _>("expires_at"),
        "accepted_at": r.get::<Option<DateTime<Utc>>, _>("accepted_at"),
        "dispatched_at": r.get::<Option<DateTime<Utc>>, _>("dispatched_at"),
        "delivered_at": r.get::<Option<DateTime<Utc>>, _>("delivered_at"),
        "completed_at": r.get::<Option<DateTime<Utc>>, _>("completed_at"),
        "cancelled_at": r.get::<Option<DateTime<Utc>>, _>("cancelled_at"),
        "cancel_reason": r.get::<Option<String>, _>("cancel_reason"),
        "cancelled_by": r.get::<Option<String>, _>("cancelled_by"),
        "complaint_deadline_at": r.get::<Option<DateTime<Utc>>, _>("complaint_deadline_at"),
        "created_at": r.get::<DateTime<Utc>, _>("created_at"),
        "updated_at": r.get::<DateTime<Utc>, _>("updated_at"),
    })
}

// ------------------------------------------------------------------ chat order

pub async fn messages_list(
    state: &AppState,
    order_id: Uuid,
    me: Uuid,
) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query(
        "SELECT id, sender_id, body, created_at FROM order_messages WHERE order_id = $1 ORDER BY id",
    )
    .bind(order_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<i64, _>("id"),
                "mine": r.get::<Uuid, _>("sender_id") == me,
                "body": r.get::<String, _>("body"),
                "at": r.get::<DateTime<Utc>, _>("created_at"),
            })
        })
        .collect())
}

/// Hanya setelah `ACCEPTED` (status lain yang sudah lewat tahap itu juga boleh dibaca; kirim hanya saat berjalan).
pub async fn message_post(
    state: &AppState,
    order_id: Uuid,
    status: Status,
    me: Uuid,
    body: &str,
) -> Result<Value, AppError> {
    let n = body.chars().count();
    if n == 0 || n > 300 {
        return Err(AppError::validation("body", "LENGTH_1_300")
            .with_message("Pesan harus 1 sampai 300 karakter."));
    }
    if !matches!(
        status,
        Status::Accepted | Status::Preparing | Status::OutForDelivery | Status::DeliveredPaid
    ) {
        return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION)
            .with_message("Chat hanya tersedia setelah pesanan diterima."));
    }
    let r = sqlx::query(
        "INSERT INTO order_messages (order_id, sender_id, body) VALUES ($1, $2, $3) RETURNING id, created_at",
    )
    .bind(order_id)
    .bind(me)
    .bind(body)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(
        json!({"id": r.get::<i64, _>("id"), "mine": true, "body": body, "at": r.get::<DateTime<Utc>, _>("created_at")}),
    )
}
