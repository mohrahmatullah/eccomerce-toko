//! order-lifecycle-handover: pesanan pembeli: daftar, detail, batal (T4/T7/T13), PIN serah-terima,
//! konfirmasi diterima (T15) dan chat. Setiap kueri disaring `buyer_id` (IDOR -> 404). PIN hanya di sini.

use super::buyer_cart::{bad, parse, uid};
use super::buyer_discover::buyer;
use super::order_common::*;
use super::{ok, ok_page};
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthBuyer};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Duration, Utc};
use db::order_flow::{self, Change, Scope};
use domain::geo::{buyer_may_cancel_in_delivery, haversine_m};
use domain::order_state::{Actor, Status};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

const REASONS: [&str; 4] = ["CHANGED_MIND", "WRONG_ORDER", "TOO_LONG", "OTHER"];
const WARNING: &str = "Jangan berikan PIN sebelum barang diperiksa & dibayar.";

fn reason_label(code: &str) -> &'static str {
    match code {
        "CHANGED_MIND" => "pembeli berubah pikiran",
        "WRONG_ORDER" => "pembeli salah memesan",
        "TOO_LONG" => "pengantaran terlalu lama",
        _ => "alasan lain dari pembeli",
    }
}

fn query_map(q: Option<&str>) -> HashMap<String, String> {
    crate::extract::query_pairs(q.unwrap_or("")).collect()
}

pub(super) fn dist_m(a: (f64, f64), b: (f64, f64)) -> i64 {
    haversine_m(a, b).round() as i64
}

#[utoipa::path(get, path = "/api/v1/buyer/orders", tag = "order-lifecycle-handover",
    params(("tab" = Option<String>, Query, description = "active | history"),
           ("updated_since" = Option<String>, Query, description = "RFC 3339, untuk polling"),
           ("limit" = Option<u32>, Query, description = "1-50"), ("cursor" = Option<String>, Query, description = "kursor buram")),
    responses((status = 200, description = "Daftar pesanan milik pembeli"), (status = 400, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    let q = query_map(uri.query());
    let tab = q.get("tab").map(String::as_str);
    if tab.is_some_and(|t| !matches!(t, "active" | "history")) {
        return Err(AppError::validation("tab", "INVALID"));
    }
    let limit: i64 = match q.get("limit") {
        None => 20,
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| (1..=50).contains(n))
            .ok_or_else(|| AppError::validation("limit", "INVALID"))?,
    };
    let after = cursor_decode(q.get("cursor").map(String::as_str))?;
    let since = parse_since(q.get("updated_since").map(String::as_str))?;
    let contest_h = int_setting(&state, "delivery_failed_contest_hours").await?;
    let rows = sqlx::query(concat!(
        "SELECT ",
        base_cols!(),
        " FROM orders o JOIN stores s ON s.id = o.store_id WHERE o.buyer_id = $1 \
           AND ($2::text IS NULL OR ($2 = 'active') = (o.status NOT IN ('COMPLETED','REJECTED_BY_SELLER','CANCELLED_BY_BUYER','CANCELLED_BY_SELLER','AUTO_CANCELLED','REFUNDED'))) \
           AND ($3::timestamptz IS NULL OR o.updated_at > $3) \
           AND ($4::timestamptz IS NULL OR (o.created_at, o.id) < ($4, $5)) \
         ORDER BY o.created_at DESC, o.id DESC LIMIT $6"
    ))
    .bind(uid(&a))
    .bind(tab)
    .bind(since)
    .bind(after.map(|x| x.0))
    .bind(after.map(|x| x.1))
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await
    .map_err(super::seller_store::db_err)?;
    let now = now(&state);
    let more = rows.len() as i64 > limit;
    let mut next = None;
    let mut items = vec![];
    for r in rows.iter().take(limit as usize) {
        items.push(base_json(r, contest_h, now));
        if more {
            next = Some(cursor_encode(
                r.get::<DateTime<Utc>, _>("created_at"),
                r.get::<Uuid, _>("id"),
            ));
        }
    }
    Ok(ok_page(items, next))
}

#[utoipa::path(get, path = "/api/v1/buyer/orders/{id}", tag = "order-lifecycle-handover",
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "Detail, linimasa, dampak batal"), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn detail(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    let r = sqlx::query(concat!(
        "SELECT ",
        base_cols!(),
        ", o.recipient_name, o.address_text, o.landmark, o.buyer_note, u.phone_e164 AS seller_phone, \
           ST_Y(o.delivery_point::geometry) AS dlat, ST_X(o.delivery_point::geometry) AS dlng, \
           ST_Y(o.seller_last_gps::geometry) AS glat, ST_X(o.seller_last_gps::geometry) AS glng \
         FROM orders o JOIN stores s ON s.id = o.store_id JOIN users u ON u.id = s.owner_id \
         WHERE o.id = $1 AND o.buyer_id = $2"
    ))
    .bind(id)
    .bind(uid(&a))
    .fetch_optional(&state.pool)
    .await
    .map_err(super::seller_store::db_err)?
    .ok_or_else(AppError::not_found)?;
    let contest_h = int_setting(&state, "delivery_failed_contest_hours").await?;
    let free_sec = int_setting(&state, "buyer_free_cancel_window_sec").await?;
    let min_dist = int_setting(&state, "cancel_during_delivery_min_seller_distance_m").await?;
    let now = now(&state);
    let mut out = base_json(&r, contest_h, now);
    let status = Status::parse(&r.get::<String, _>("status")).unwrap_or(Status::PendingSeller);
    let accepted_at: Option<DateTime<Utc>> = r.get("accepted_at");
    let revealed: bool = r.get("seller_phone_revealed");
    let free_until = accepted_at.map(|t| t + Duration::seconds(free_sec));
    let seller_dist = r
        .get::<Option<f64>, _>("glat")
        .zip(r.get::<Option<f64>, _>("glng"))
        .map(|g| dist_m(g, (r.get("dlat"), r.get("dlng"))));
    let impact = match status {
        Status::PendingSeller => "NONE",
        Status::Accepted | Status::Preparing => {
            if free_until.is_some_and(|t| now <= t) {
                "NONE"
            } else {
                "STRIKE"
            }
        }
        Status::OutForDelivery => {
            if buyer_may_cancel_in_delivery(seller_dist, min_dist) {
                "STRIKE"
            } else {
                "BLOCKED"
            }
        }
        _ => "UNAVAILABLE",
    };
    out["recipient_name"] = json!(r.get::<String, _>("recipient_name"));
    out["address_text"] = json!(r.get::<String, _>("address_text"));
    out["landmark"] = json!(r.get::<Option<String>, _>("landmark"));
    // Titik antar milik pembeli sendiri (peta detail pesanan, mobile-maps C07).
    out["delivery_point"] = json!({"lat": r.get::<f64, _>("dlat"), "lng": r.get::<f64, _>("dlng")});
    out["buyer_note"] = json!(r.get::<Option<String>, _>("buyer_note"));
    out["reviewed"] = json!(sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM reviews WHERE order_id = $1)"
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await
    .map_err(super::seller_store::db_err)?);
    out["seller_phone_revealed"] = json!(revealed);
    out["seller_phone"] = if revealed {
        json!(r.get::<String, _>("seller_phone"))
    } else {
        Value::Null
    };
    out["cancel_impact"] = json!(impact);
    out["free_cancel_until"] = json!(free_until);
    out["items"] = json!(items_json(&state, id).await?);
    out["timeline"] = json!(timeline_json(&state, id).await?);
    Ok(ok(out))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelBody {
    pub reason_code: Option<String>,
    pub reason_text: Option<String>,
}

fn reason_text(t: Option<String>) -> Result<Option<String>, AppError> {
    let t = t.map(|s| sanitize_text(&s)).filter(|s| !s.is_empty());
    if t.as_ref().is_some_and(|s| s.chars().count() > 200) {
        return Err(bad(
            "Alasan maksimal 200 karakter.",
            "reason_text",
            "MAX_200",
        ));
    }
    Ok(t)
}

#[utoipa::path(post, path = "/api/v1/buyer/orders/{id}/cancel", tag = "order-lifecycle-handover", request_body = CancelBody,
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "T4 / T7 / T13"), (status = 400, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, description = "INVALID_STATE_TRANSITION", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn cancel(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    let b: CancelBody = parse(&body)?;
    let code = b
        .reason_code
        .filter(|c| REASONS.contains(&c.as_str()))
        .ok_or_else(|| bad("Alasan pembatalan wajib diisi.", "reason_code", "REQUIRED"))?;
    let text = reason_text(b.reason_text)?;
    let free_sec = int_setting(&state, "buyer_free_cancel_window_sec").await?;
    let min_dist = int_setting(&state, "cancel_during_delivery_min_seller_distance_m").await?;
    let expiry = int_setting(&state, "strike_expiry_days").await?;
    let now = now(&state);
    let user = uid(&a);
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(super::seller_store::db_err)?;
    let o = order_flow::lock(&mut tx, id, Scope::Buyer(user))
        .await
        .map_err(flow_err)?;
    let mut strike: Option<&str> = None;
    match o.status {
        Status::PendingSeller => {}
        Status::Accepted | Status::Preparing => {
            let free_until = o.accepted_at.map(|t| t + Duration::seconds(free_sec));
            if !free_until.is_some_and(|t| now <= t) {
                strike = Some("BUYER_LATE_CANCEL");
            }
        }
        Status::OutForDelivery => {
            let d = o.seller_last.map(|g| dist_m(g, o.delivery));
            if !buyer_may_cancel_in_delivery(d, min_dist) {
                return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION)
                    .with_message("Penjual sudah dekat, gunakan komplain saat serah-terima."));
            }
            strike = Some("BUYER_CANCEL_IN_DELIVERY");
        }
        _ => return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION)),
    }
    let reason = match &text {
        Some(t) => format!("{code}: {t}"),
        None => code.clone(),
    };
    let p = order_flow::change(
        &mut tx,
        &o,
        &Change {
            to: Status::CancelledByBuyer,
            actor: Actor::Buyer,
            actor_id: Some(user),
            reason: Some(&reason),
            meta: json!({"reason_code": code}),
        },
        now,
    )
    .await
    .map_err(flow_err)?;
    if let Some(sc) = strike {
        order_flow::request_strike(&mut tx, "BUYER", user, id, sc, expiry, now)
            .await
            .map_err(super::seller_store::db_err)?;
    }
    db::order_notify::seller_cancelled(&mut tx, id, reason_label(&code))
        .await
        .map_err(AppError::internal)?;
    tx.commit().await.map_err(super::seller_store::db_err)?;
    publish(&state, &p).await;
    Ok(ok(
        json!({"id": id, "status": p.status.as_str(), "version": p.version, "strike": strike.is_some()}),
    ))
}

#[utoipa::path(get, path = "/api/v1/buyer/orders/{id}/handover", tag = "order-lifecycle-handover",
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "PIN, qr_payload, expires_at, warning; expired=true bila kedaluwarsa"),
              (status = 404, body = dto::ApiError), (status = 409, description = "INVALID_STATE_TRANSITION", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn handover(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    let a = buyer(auth)?;
    let now = now(&state);
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(super::seller_store::db_err)?;
    let o = order_flow::lock(&mut tx, id, Scope::Buyer(uid(&a)))
        .await
        .map_err(flow_err)?;
    if o.status != Status::OutForDelivery {
        return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION));
    }
    let h = order_flow::handover_lock(&mut tx, id)
        .await
        .map_err(super::seller_store::db_err)?
        .ok_or_else(|| AppError::new(ErrorKind::INVALID_STATE_TRANSITION))?;
    sqlx::query("UPDATE order_handovers SET view_count = view_count + 1 WHERE order_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(super::seller_store::db_err)?;
    let expired = now >= h.expires_at;
    let mut out = json!({"expires_at": h.expires_at, "expired": expired, "warning": WARNING,
                          "locked_until": h.locked_until});
    if !expired {
        let pin = services::handover_pin::reveal(&state.keyring, &h.encrypted, id)
            .map_err(AppError::internal)?;
        out["qr_payload"] = json!(domain::pin::qr_payload(&id.to_string(), &pin));
        out["pin"] = json!(pin);
    }
    tx.commit().await.map_err(super::seller_store::db_err)?;
    let mut res = (StatusCode::OK, ok(out)).into_response();
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(res)
}

#[utoipa::path(post, path = "/api/v1/buyer/orders/{id}/confirm-received", tag = "order-lifecycle-handover",
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "T15: COMPLETED"), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn confirm_received(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    let now = now(&state);
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(super::seller_store::db_err)?;
    let o = order_flow::lock(&mut tx, id, Scope::Buyer(uid(&a)))
        .await
        .map_err(flow_err)?;
    let p = order_flow::complete(&mut tx, &o, Actor::Buyer, now)
        .await
        .map_err(flow_err)?;
    tx.commit().await.map_err(super::seller_store::db_err)?;
    publish(&state, &p).await;
    Ok(ok(
        json!({"id": id, "status": p.status.as_str(), "version": p.version}),
    ))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MessageBody {
    pub body: String,
}

async fn peek(state: &AppState, id: Uuid, buyer_id: Uuid) -> Result<Status, AppError> {
    let s: Option<String> =
        sqlx::query_scalar("SELECT status::text FROM orders WHERE id = $1 AND buyer_id = $2")
            .bind(id)
            .bind(buyer_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(super::seller_store::db_err)?;
    s.and_then(|s| Status::parse(&s))
        .ok_or_else(AppError::not_found)
}

#[utoipa::path(get, path = "/api/v1/buyer/orders/{id}/messages", tag = "order-lifecycle-handover",
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "Chat order"), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn messages(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    peek(&state, id, uid(&a)).await?;
    Ok(ok(messages_list(&state, id, uid(&a)).await?))
}

#[utoipa::path(post, path = "/api/v1/buyer/orders/{id}/messages", tag = "order-lifecycle-handover", request_body = MessageBody,
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 201, description = "Terkirim"), (status = 400, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn post_message(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    let b: MessageBody = parse(&body)?;
    let status = peek(&state, id, uid(&a)).await?;
    let m = message_post(&state, id, status, uid(&a), &sanitize_text(&b.body)).await?;
    Ok((StatusCode::CREATED, ok(m)))
}
