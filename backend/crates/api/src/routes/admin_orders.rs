//! order-lifecycle-handover: monitoring pesanan admin (ADM-ORD-01) dan batalkan paksa. Baca untuk semua
//! sub-peran admin (`ViewOrders`); batal paksa butuh `ForceCancelOrder` (OPS, MEDIATOR, SUPER) dengan
//! alasan wajib, tercatat di `admin_audit_logs`, stok kembali, tanpa strike otomatis.

use super::buyer_cart::{bad, parse};
use super::order_common::*;
use super::seller_store::db_err;
use super::{ok, ok_page};
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthAdmin};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use db::order_flow::{self, Change, Scope};
use domain::order_state::{Actor, Status};
use domain::permissions::Permission;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

macro_rules! stuck {
    () => {
        // COALESCE: batas waktu NULL (data lama/seed) membuat ekspresi NULL dan `get::<bool>` panik.
        "COALESCE((o.status = 'PENDING_SELLER' AND o.expires_at < $1) \
  OR (o.status IN ('ACCEPTED','PREPARING') AND o.dispatch_deadline_at < $1) \
  OR (o.status = 'OUT_FOR_DELIVERY' AND EXISTS (SELECT 1 FROM order_handovers h WHERE h.order_id = o.id AND h.expires_at < $1)), false)"
    };
}

#[utoipa::path(get, path = "/api/v1/admin/orders", tag = "order-lifecycle-handover",
    params(("status" = Option<String>, Query, description = "filter status"), ("store_id" = Option<Uuid>, Query, description = "filter toko"),
           ("q" = Option<String>, Query, description = "kode pesanan"), ("stuck" = Option<bool>, Query, description = "hanya pesanan macet"),
           ("from" = Option<String>, Query, description = "RFC 3339"), ("to" = Option<String>, Query, description = "RFC 3339"),
           ("updated_since" = Option<String>, Query, description = "RFC 3339"),
           ("limit" = Option<u32>, Query, description = "1-50"), ("cursor" = Option<String>, Query, description = "kursor buram")),
    responses((status = 200, description = "Pesanan semua toko dengan penanda macet"), (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthAdmin,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewOrders)?;
    let q: std::collections::HashMap<String, String> =
        crate::extract::query_pairs(uri.query().unwrap_or("")).collect();
    if q.get("status").is_some_and(|s| Status::parse(s).is_none()) {
        return Err(AppError::validation("status", "INVALID"));
    }
    let store = match q.get("store_id") {
        None => None,
        Some(s) => {
            Some(Uuid::parse_str(s).map_err(|_| AppError::validation("store_id", "INVALID_UUID"))?)
        }
    };
    let limit: i64 = match q.get("limit") {
        None => 20,
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| (1..=50).contains(n))
            .ok_or_else(|| AppError::validation("limit", "INVALID"))?,
    };
    let only_stuck = matches!(q.get("stuck").map(String::as_str), Some("true" | "1"));
    let after = cursor_decode(q.get("cursor").map(String::as_str))?;
    let since = parse_since(q.get("updated_since").map(String::as_str))?;
    let from = parse_since(q.get("from").map(String::as_str))?;
    let to = parse_since(q.get("to").map(String::as_str))?;
    let code = q
        .get("q")
        .map(|s| sanitize_text(s))
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.replace('%', "\\%").replace('_', "\\_")));
    let contest_h = int_setting(&state, "delivery_failed_contest_hours").await?;
    let now = now(&state);
    let rows = sqlx::query(concat!(
        "SELECT ",
        base_cols!(),
        ", ",
        stuck!(),
        " AS stuck, \
           (SELECT h.lockout_flagged_at FROM order_handovers h WHERE h.order_id = o.id) AS lockout_flagged_at \
         FROM orders o JOIN stores s ON s.id = o.store_id \
         WHERE ($2::text IS NULL OR o.status = $2::order_status) AND ($3::uuid IS NULL OR o.store_id = $3) \
           AND ($4::text IS NULL OR o.order_code ILIKE $4) \
           AND ($5::timestamptz IS NULL OR o.updated_at > $5) \
           AND ($6::timestamptz IS NULL OR o.created_at >= $6) AND ($7::timestamptz IS NULL OR o.created_at < $7) \
           AND ($8::timestamptz IS NULL OR (o.created_at, o.id) < ($8, $9)) \
           AND (NOT $10 OR ",
        stuck!(),
        ") ORDER BY o.created_at DESC, o.id DESC LIMIT $11"
    ))
    .bind(now)
    .bind(q.get("status"))
    .bind(store)
    .bind(code)
    .bind(since)
    .bind(from)
    .bind(to)
    .bind(after.map(|x| x.0))
    .bind(after.map(|x| x.1))
    .bind(only_stuck)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let more = rows.len() as i64 > limit;
    let mut next = None;
    let mut items = vec![];
    for r in rows.iter().take(limit as usize) {
        let mut v = base_json(r, contest_h, now);
        v["stuck"] = json!(r.get::<bool, _>("stuck"));
        v["pin_lockout_flagged_at"] =
            json!(r.get::<Option<DateTime<Utc>>, _>("lockout_flagged_at"));
        items.push(v);
        if more {
            next = Some(cursor_encode(r.get("created_at"), r.get("id")));
        }
    }
    Ok(ok_page(items, next))
}

#[utoipa::path(get, path = "/api/v1/admin/orders/{id}", tag = "order-lifecycle-handover",
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "Detail, linimasa, log PIN/GPS (tanpa PIN)"), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn detail(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewOrders)?;
    let r = sqlx::query(concat!(
        "SELECT ",
        base_cols!(),
        ", o.recipient_name, o.recipient_phone, o.address_text, o.buyer_note, o.seller_last_gps_at \
         FROM orders o JOIN stores s ON s.id = o.store_id WHERE o.id = $1"
    ))
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    let contest_h = int_setting(&state, "delivery_failed_contest_hours").await?;
    let now = now(&state);
    let mut out = base_json(&r, contest_h, now);
    out["recipient_name"] = json!(r.get::<String, _>("recipient_name"));
    out["recipient_phone"] = json!(r.get::<String, _>("recipient_phone"));
    out["address_text"] = json!(r.get::<String, _>("address_text"));
    let h = sqlx::query(
        "SELECT expires_at, attempts, locked_until, lockout_flagged_at, reissue_count, view_count, verified_at, \
                seller_distance_m, override_reason, photo_media_id, \
                ST_Y(seller_gps::geometry) AS lat, ST_X(seller_gps::geometry) AS lng \
         FROM order_handovers WHERE order_id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    out["handover"] = match h {
        Some(h) => json!({
            "expires_at": h.get::<DateTime<Utc>, _>("expires_at"),
            "attempts": h.get::<i32, _>("attempts"),
            "locked_until": h.get::<Option<DateTime<Utc>>, _>("locked_until"),
            "lockout_flagged_at": h.get::<Option<DateTime<Utc>>, _>("lockout_flagged_at"),
            "reissue_count": h.get::<i32, _>("reissue_count"),
            "view_count": h.get::<i32, _>("view_count"),
            "verified_at": h.get::<Option<DateTime<Utc>>, _>("verified_at"),
            "seller_distance_m": h.get::<Option<i32>, _>("seller_distance_m"),
            "seller_gps": h.get::<Option<f64>, _>("lat").zip(h.get::<Option<f64>, _>("lng")).map(|(la, ln)| json!({"lat": la, "lng": ln})),
            "override_reason": h.get::<Option<String>, _>("override_reason"),
            "photo_media_id": h.get::<Option<Uuid>, _>("photo_media_id"),
        }),
        None => Value::Null,
    };
    let f = sqlx::query(
        "SELECT distance_m, waited_minutes, note, contact_attempts, failed_at FROM order_delivery_failures WHERE order_id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    out["delivery_failure"] = match f {
        Some(f) => json!({
            "distance_m": f.get::<i32, _>("distance_m"), "waited_minutes": f.get::<i32, _>("waited_minutes"),
            "note": f.get::<Option<String>, _>("note"), "contact_attempts": f.get::<i32, _>("contact_attempts"),
            "failed_at": f.get::<DateTime<Utc>, _>("failed_at"),
        }),
        None => Value::Null,
    };
    out["items"] = json!(items_json(&state, id).await?);
    out["timeline"] = json!(timeline_json(&state, id).await?);
    Ok(ok(out))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ForceCancelBody {
    pub reason: Option<String>,
}

#[utoipa::path(post, path = "/api/v1/admin/orders/{id}/force-cancel", tag = "order-lifecycle-handover", request_body = ForceCancelBody,
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "CANCELLED_BY_SELLER dengan cancelled_by=ADMIN, stok kembali, audit, tanpa strike"),
              (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn force_cancel(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ForceCancelOrder)?;
    let b: ForceCancelBody = parse(&body)?;
    let reason = b
        .reason
        .map(|r| sanitize_text(&r))
        .filter(|r| r.chars().count() >= 3)
        .ok_or_else(|| bad("Alasan pembatalan wajib diisi.", "reason", "REQUIRED"))?;
    if reason.chars().count() > 300 {
        return Err(bad("Alasan maksimal 300 karakter.", "reason", "MAX_300"));
    }
    let now = now(&state);
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let o = order_flow::lock(&mut tx, id, Scope::Any)
        .await
        .map_err(flow_err)?;
    let before = o.status;
    let p = order_flow::change(
        &mut tx,
        &o,
        &Change {
            to: Status::CancelledBySeller,
            actor: Actor::Admin,
            actor_id: Some(auth.0.user_id),
            reason: Some(&reason),
            meta: json!({"force_cancel": true}),
        },
        now,
    )
    .await
    .map_err(flow_err)?;
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason) \
         VALUES ($1, 'ORDER_FORCE_CANCEL', 'ORDER', $2, $3, $4, $5)",
    )
    .bind(auth.0.user_id)
    .bind(id.to_string())
    .bind(json!({"status": before.as_str()}))
    .bind(json!({"status": p.status.as_str(), "cancelled_by": "ADMIN"}))
    .bind(&reason)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    db::order_notify::order_cancelled(&mut tx, id, "dibatalkan oleh admin")
        .await
        .map_err(AppError::internal)?;
    tx.commit().await.map_err(db_err)?;
    publish(&state, &p).await;
    Ok(ok(
        json!({"id": id, "status": p.status.as_str(), "version": p.version, "cancelled_by": "ADMIN"}),
    ))
}

/// SSE `ch:orders:admin`; Redis mati -> 503 dan klien memakai polling.
pub async fn stream(State(state): State<AppState>, auth: AuthAdmin) -> Result<Response, AppError> {
    auth.require(Permission::ViewOrders)?;
    super::seller_orders::sse(&state, cache::keys::CH_ORDERS_ADMIN).await
}

#[allow(dead_code)]
fn _kind() -> ErrorKind {
    ErrorKind::NOT_FOUND
}
