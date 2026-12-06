//! order-lifecycle-handover: pesanan penjual: daftar, detail, T2/T3/T6/T8/T10/T11/T12, reissue PIN, posisi,
//! chat, rekap/ekspor CSV dan SSE. Semua kueri disaring `stores.owner_id` (IDOR -> 404). Nomor dan alamat
//! pembeli baru terlihat setelah `ACCEPTED`; PIN tidak pernah ada di respons penjual.

use super::buyer_cart::{bad, parse};
use super::buyer_orders::dist_m;
use super::order_common::*;
use super::seller_store::{db_err, owner_id, seller};
use super::{ok, ok_page};
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthSeller};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Duration, Utc};
use db::order_flow::{self, Change, DeliverEvidence, FailureEvidence, Scope};
use domain::geo::{dispatch_in_range, handover_in_range, waited_minutes};
use domain::order_state::{Actor, Status};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, Row};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

const REJECT_REASONS: [&str; 4] = ["OUT_OF_STOCK", "TOO_FAR", "STORE_BUSY", "OTHER"];
const CANCEL_REASONS: [&str; 5] = [
    "OUT_OF_STOCK",
    "BUYER_UNREACHABLE",
    "ADDRESS_INVALID",
    "STORE_CLOSED",
    "OTHER",
];

fn q_map(uri: &axum::http::Uri) -> HashMap<String, String> {
    crate::extract::query_pairs(uri.query().unwrap_or("")).collect()
}

fn text_of(t: Option<String>) -> Result<Option<String>, AppError> {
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

fn sub_gps(v: &Value) -> Result<(Vec<u8>, (f64, f64)), AppError> {
    let g = v
        .get("gps")
        .filter(|g| g.is_object())
        .ok_or_else(|| AppError::validation("gps", "REQUIRED"))?;
    let lat = g.get("lat").and_then(Value::as_f64);
    let lng = g.get("lng").and_then(Value::as_f64);
    let (Some(lat), Some(lng)) = (lat, lng) else {
        return Err(AppError::validation("gps", "INVALID"));
    };
    Ok((
        serde_json::to_vec(g).map_err(AppError::internal)?,
        (lat, lng),
    ))
}

/// Body JSON ketat: `allowed` = nama field yang dikenal (field lain -> 400 `UNKNOWN_FIELD`).
fn strict(bytes: &[u8], allowed: &[&str]) -> Result<Value, AppError> {
    if bytes.len() > 8 * 1024 {
        return Err(AppError::validation("body", "BODY_TOO_LARGE"));
    }
    let v: Value = serde_json::from_slice(bytes)
        .map_err(|_| bad("Isi permintaan tidak valid.", "body", "INVALID_BODY"))?;
    let obj = v
        .as_object()
        .ok_or_else(|| bad("Isi permintaan tidak valid.", "body", "INVALID_BODY"))?;
    for k in obj.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(bad("Field tidak dikenal.", k, "UNKNOWN_FIELD"));
        }
    }
    Ok(v)
}

async fn begin(state: &AppState) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, AppError> {
    state.pool.begin().await.map_err(db_err)
}

/// Kepemilikan tanpa mengunci (dipakai sebelum cek GPS agar IDOR tetap 404).
async fn owns(state: &AppState, id: Uuid, owner: Uuid) -> Result<(), AppError> {
    let n: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM orders o JOIN stores s ON s.id = o.store_id WHERE o.id = $1 AND s.owner_id = $2",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    n.map(|_| ()).ok_or_else(AppError::not_found)
}

fn status_text(to: Status) -> &'static str {
    match to {
        Status::Accepted => "diterima penjual",
        Status::Preparing => "sedang disiapkan",
        Status::OutForDelivery => "sedang diantar. Buka aplikasi untuk melihat PIN",
        Status::DeliveredPaid => "sudah diterima dan dibayar tunai",
        Status::RejectedBySeller => "ditolak penjual",
        Status::CancelledBySeller => "dibatalkan penjual",
        Status::DeliveryFailed => "gagal diantar",
        _ => "diperbarui",
    }
}

async fn notify_buyer(tx: &mut PgConnection, id: Uuid, text: &str) -> Result<(), AppError> {
    db::order_notify::buyer_status(tx, id, text)
        .await
        .map_err(AppError::internal)
}

// ------------------------------------------------------------------ daftar dan detail

fn viewer_fields(
    r: &sqlx::postgres::PgRow,
    mask: bool,
    full: bool,
    visible_days: i64,
    now: DateTime<Utc>,
) -> Value {
    let revealed: bool = r.get("seller_phone_revealed");
    // SEC-27: alamat dihapus dari tampilan penjual setelah pesanan final + masa tampil; admin tetap penuh.
    let hidden = domain::fraud::address_visibility(
        revealed,
        r.get::<Option<DateTime<Utc>>, _>("final_at"),
        visible_days,
        now,
    ) == domain::fraud::AddressVisibility::Hidden;
    let phone: String = r.get("recipient_phone");
    let mut v = json!({"recipient_name": r.get::<String, _>("recipient_name")});
    if revealed {
        v["recipient_phone"] = json!(phone);
        if hidden {
            v["address_hidden"] = json!(true);
        } else if full {
            v["address_text"] = json!(r.get::<String, _>("address_text"));
            v["landmark"] = json!(r.get::<Option<String>, _>("landmark"));
        }
    } else {
        if mask {
            v["recipient_phone_masked"] = json!(mask_phone(&phone));
        }
        let km = r.get::<i32, _>("distance_m") as f64 / 1000.0;
        v["address_summary"] = json!(format!("Sekitar {km:.1} km dari toko"));
    }
    v
}

#[utoipa::path(get, path = "/api/v1/seller/orders", tag = "order-lifecycle-handover",
    params(("status" = Option<String>, Query, description = "filter status"),
           ("from" = Option<String>, Query, description = "tanggal mulai (RFC 3339)"),
           ("to" = Option<String>, Query, description = "tanggal akhir (RFC 3339)"),
           ("updated_since" = Option<String>, Query, description = "RFC 3339, polling"),
           ("limit" = Option<u32>, Query, description = "1-50"), ("cursor" = Option<String>, Query, description = "kursor buram")),
    responses((status = 200, description = "Pesanan toko pemanggil"), (status = 403, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let q = q_map(&uri);
    if let Some(s) = q.get("status") {
        if Status::parse(s).is_none() {
            return Err(AppError::validation("status", "INVALID"));
        }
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
    let from = parse_since(q.get("from").map(String::as_str))?;
    let to = parse_since(q.get("to").map(String::as_str))?;
    let contest_h = int_setting(&state, "delivery_failed_contest_hours").await?;
    let mask = bool_setting(&state, "mask_phone").await?;
    let visible_days = int_setting(&state, "seller_address_visible_days").await?;
    let rows = sqlx::query(concat!(
        "SELECT ",
        base_cols!(),
        ", o.recipient_name, o.recipient_phone, o.address_text, o.landmark, \
           CASE WHEN o.status IN ('COMPLETED','REJECTED_BY_SELLER','CANCELLED_BY_BUYER','CANCELLED_BY_SELLER','AUTO_CANCELLED','REFUNDED') \
                THEN COALESCE(o.completed_at, o.cancelled_at, o.updated_at) END AS final_at \
         FROM orders o JOIN stores s ON s.id = o.store_id \
         WHERE s.owner_id = $1 AND o.buyer_integrity_ok \
           AND ($2::text IS NULL OR o.status = $2::order_status) \
           AND ($3::timestamptz IS NULL OR o.updated_at > $3) \
           AND ($4::timestamptz IS NULL OR o.created_at >= $4) \
           AND ($5::timestamptz IS NULL OR o.created_at < $5) \
           AND ($6::timestamptz IS NULL OR (o.created_at, o.id) < ($6, $7)) \
         ORDER BY o.created_at DESC, o.id DESC LIMIT $8"
    ))
    .bind(owner_id(&a))
    .bind(q.get("status"))
    .bind(since)
    .bind(from)
    .bind(to)
    .bind(after.map(|x| x.0))
    .bind(after.map(|x| x.1))
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let now = now(&state);
    let more = rows.len() as i64 > limit;
    let mut next = None;
    let mut items = vec![];
    for r in rows.iter().take(limit as usize) {
        let mut v = base_json(r, contest_h, now);
        if let (Some(o), Some(extra)) = (
            v.as_object_mut(),
            viewer_fields(r, mask, false, visible_days, now).as_object(),
        ) {
            o.extend(extra.clone());
        }
        items.push(v);
        if more {
            next = Some(cursor_encode(r.get("created_at"), r.get("id")));
        }
    }
    Ok(ok_page(items, next))
}

#[utoipa::path(get, path = "/api/v1/seller/orders/{id}", tag = "order-lifecycle-handover",
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "Detail; recipient_phone hanya setelah ACCEPTED"), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn detail(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let r = sqlx::query(concat!(
        "SELECT ",
        base_cols!(),
        ", o.recipient_name, o.recipient_phone, o.address_text, o.landmark, o.buyer_note, o.seller_arrived_at, \
           CASE WHEN o.status IN ('COMPLETED','REJECTED_BY_SELLER','CANCELLED_BY_BUYER','CANCELLED_BY_SELLER','AUTO_CANCELLED','REFUNDED') \
                THEN COALESCE(o.completed_at, o.cancelled_at, o.updated_at) END AS final_at, \
           ST_Y(o.delivery_point::geometry) AS dlat, ST_X(o.delivery_point::geometry) AS dlng, \
           ST_Y(o.seller_last_gps::geometry) AS glat, ST_X(o.seller_last_gps::geometry) AS glng \
         FROM orders o JOIN stores s ON s.id = o.store_id \
         WHERE o.id = $1 AND s.owner_id = $2 AND o.buyer_integrity_ok"
    ))
    .bind(id)
    .bind(owner_id(&a))
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    let contest_h = int_setting(&state, "delivery_failed_contest_hours").await?;
    let mask = bool_setting(&state, "mask_phone").await?;
    let visible_days = int_setting(&state, "seller_address_visible_days").await?;
    let now = now(&state);
    let mut out = base_json(&r, contest_h, now);
    if let (Some(o), Some(extra)) = (
        out.as_object_mut(),
        viewer_fields(&r, mask, true, visible_days, now).as_object(),
    ) {
        o.extend(extra.clone());
    }
    let revealed: bool = r.get("seller_phone_revealed");
    out["buyer_note"] = json!(r.get::<Option<String>, _>("buyer_note"));
    if revealed && out["address_hidden"] != json!(true) {
        out["delivery_point"] =
            json!({"lat": r.get::<f64, _>("dlat"), "lng": r.get::<f64, _>("dlng")});
    }
    let arrived: Option<DateTime<Utc>> = r.get("seller_arrived_at");
    let dist = r
        .get::<Option<f64>, _>("glat")
        .zip(r.get::<Option<f64>, _>("glng"))
        .map(|g| dist_m(g, (r.get("dlat"), r.get("dlng"))));
    out["seller_distance_m"] = json!(dist);
    out["seller_arrived_at"] = json!(arrived);
    out["waited_minutes"] = json!(waited_minutes(arrived, now));
    out["delivery_failed_min_wait_min"] =
        json!(int_setting(&state, "delivery_failed_min_wait_min").await?);
    out["handover_max_distance_m"] = json!(int_setting(&state, "handover_max_distance_m").await?);
    out["require_handover_photo"] = json!(bool_setting(&state, "require_handover_photo").await?);
    // Keadaan serah-terima tanpa PIN (hash/ciphertext tidak pernah keluar).
    let h = sqlx::query(
        "SELECT expires_at, attempts, locked_until, verified_at, reissue_count FROM order_handovers WHERE order_id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    out["handover"] = match h {
        Some(h) => json!({
            "expires_at": h.get::<DateTime<Utc>, _>("expires_at"),
            "attempts_left": domain::pin::attempts_left(h.get("attempts")),
            "locked_until": h.get::<Option<DateTime<Utc>>, _>("locked_until"),
            "verified_at": h.get::<Option<DateTime<Utc>>, _>("verified_at"),
            "reissue_count": h.get::<i32, _>("reissue_count"),
        }),
        None => Value::Null,
    };
    out["items"] = json!(items_json(&state, id).await?);
    out["timeline"] = json!(timeline_json(&state, id).await?);
    Ok(ok(out))
}

// ------------------------------------------------------------------ T2, T3, T6, T8

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AcceptBody {
    pub version: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReasonBody {
    pub reason_code: Option<String>,
    pub reason_text: Option<String>,
}

fn version_of(v: &Value) -> Result<i32, AppError> {
    v.get("version")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| bad("Versi pesanan tidak valid.", "version", "INVALID_INTEGER"))
}

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/accept", tag = "order-lifecycle-handover", request_body = AcceptBody,
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "T2: ACCEPTED, stok dikurangi"), (status = 404, body = dto::ApiError),
              (status = 409, description = "INVALID_STATE_TRANSITION / INSUFFICIENT_STOCK / VERSION_CONFLICT", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn accept(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let v = strict(&body, &["version"])?;
    let version = version_of(&v)?;
    let params = order_flow::AcceptParams {
        expected_version: version,
        dispatch_deadline_min: int_setting(&state, "dispatch_deadline_min").await?,
    };
    let now = now(&state);
    let mut tx = begin(&state).await?;
    let o = order_flow::lock(&mut tx, id, Scope::Seller(owner_id(&a)))
        .await
        .map_err(flow_err)?;
    let p = order_flow::accept(&mut tx, &o, &params, now)
        .await
        .map_err(flow_err)?;
    notify_buyer(&mut tx, id, status_text(Status::Accepted)).await?;
    tx.commit().await.map_err(db_err)?;
    publish(&state, &p).await;
    Ok(ok(
        json!({"id": id, "status": p.status.as_str(), "version": p.version}),
    ))
}

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/reject", tag = "order-lifecycle-handover", request_body = ReasonBody,
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "T3: REJECTED_BY_SELLER"), (status = 400, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn reject(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let b: ReasonBody = parse(&body)?;
    let code = b
        .reason_code
        .filter(|c| REJECT_REASONS.contains(&c.as_str()))
        .ok_or_else(|| bad("Alasan penolakan wajib diisi.", "reason_code", "REQUIRED"))?;
    let text = text_of(b.reason_text)?;
    simple_change(&state, &a, id, Status::RejectedBySeller, Some(code), text).await
}

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/cancel", tag = "order-lifecycle-handover", request_body = ReasonBody,
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "T8: CANCELLED_BY_SELLER, strike SELLER_CANCEL kecuali alasan terbukti"),
              (status = 400, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn cancel(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let b: ReasonBody = parse(&body)?;
    let code = b
        .reason_code
        .filter(|c| CANCEL_REASONS.contains(&c.as_str()))
        .ok_or_else(|| bad("Alasan pembatalan wajib diisi.", "reason_code", "REQUIRED"))?;
    let text = text_of(b.reason_text)?;
    simple_change(&state, &a, id, Status::CancelledBySeller, Some(code), text).await
}

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/preparing", tag = "order-lifecycle-handover",
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "T6: PREPARING"), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn preparing(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    simple_change(&state, &a, id, Status::Preparing, None, None).await
}

/// T3, T6, T8: satu langkah tanpa GPS. `reject` tidak meminta strike; T8 meminta kecuali alasan terbukti.
async fn simple_change(
    state: &AppState,
    a: &AuthSeller,
    id: Uuid,
    to: Status,
    code: Option<String>,
    text: Option<String>,
) -> Result<Response, AppError> {
    let now = now(state);
    let expiry = int_setting(state, "strike_expiry_days").await?;
    let mut tx = begin(state).await?;
    let o = order_flow::lock(&mut tx, id, Scope::Seller(owner_id(a)))
        .await
        .map_err(flow_err)?;
    let reason = code.as_ref().map(|c| match &text {
        Some(t) => format!("{c}: {t}"),
        None => c.clone(),
    });
    let p = order_flow::change(
        &mut tx,
        &o,
        &Change {
            to,
            actor: Actor::Seller,
            actor_id: Some(o.seller_id),
            reason: reason.as_deref(),
            meta: json!({"reason_code": code}),
        },
        now,
    )
    .await
    .map_err(flow_err)?;
    let mut strike = false;
    if to == Status::CancelledBySeller {
        let excused = matches!(
            code.as_deref(),
            Some("BUYER_UNREACHABLE" | "ADDRESS_INVALID")
        ) && sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM order_messages WHERE order_id = $1 AND sender_id = $2)",
        )
        .bind(id)
        .bind(o.seller_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        if !excused {
            order_flow::request_strike(
                &mut tx,
                "SELLER",
                o.seller_id,
                id,
                "SELLER_CANCEL",
                expiry,
                now,
            )
            .await
            .map_err(db_err)?;
            strike = true;
        }
    }
    notify_buyer(&mut tx, id, status_text(to)).await?;
    tx.commit().await.map_err(db_err)?;
    publish(state, &p).await;
    Ok(
        ok(json!({"id": id, "status": p.status.as_str(), "version": p.version, "strike": strike}))
            .into_response(),
    )
}

// ------------------------------------------------------------------ T10 dispatch

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/dispatch", tag = "order-lifecycle-handover",
    request_body(content = String, description = "{gps:{lat,lng,accuracy_m,captured_at,is_mock}}"),
    params(("id" = Uuid, Path, description = "id pesanan"),
           ("X-Integrity-Token" = Option<String>, Header, description = "Token Play Integrity (dev: STUB-OK)")),
    responses((status = 200, description = "T10: OUT_FOR_DELIVERY; PIN dikirim ke pembeli, tidak ada di respons"),
              (status = 403, description = "MOCK_LOCATION_DETECTED / INTEGRITY_FAILED", body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError), (status = 422, description = "OUT_OF_RANGE", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn dispatch(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let v = strict(&body, &["gps"])?;
    let (fix, gps) = sub_gps(&v)?;
    owns(&state, id, owner_id(&a)).await?;
    super::location::run_check_hashed(&state, &a.0, &headers, &fix, &body).await?;
    let tol = int_setting(&state, "dispatch_radius_tolerance_m").await?;
    let ttl = int_setting(&state, "out_for_delivery_max_min").await?;
    let now = now(&state);
    let mut tx = begin(&state).await?;
    let o = order_flow::lock(&mut tx, id, Scope::Seller(owner_id(&a)))
        .await
        .map_err(flow_err)?;
    if o.status != Status::Preparing {
        return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION));
    }
    let d = dist_m(gps, o.store);
    if !dispatch_in_range(d as f64, i64::from(o.store_radius_m), tol) {
        return Err(AppError::new(ErrorKind::OUT_OF_RANGE)
            .with_message(format!("Anda terlalu jauh dari titik toko ({d} m).")));
    }
    let issued =
        services::handover_pin::issue(state.config.password_pepper.as_bytes(), &state.keyring, id)
            .map_err(AppError::internal)?;
    let p = order_flow::dispatch(&mut tx, &o, &issued.hash, &issued.encrypted, ttl, gps, now)
        .await
        .map_err(flow_err)?;
    notify_buyer(&mut tx, id, status_text(Status::OutForDelivery)).await?;
    tx.commit().await.map_err(db_err)?;
    publish(&state, &p).await;
    Ok(ok(
        json!({"id": id, "status": p.status.as_str(), "version": p.version, "message": "PIN dikirim ke pembeli"}),
    ))
}

// ------------------------------------------------------------------ posisi penjual

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/location", tag = "order-lifecycle-handover",
    request_body(content = String, description = "{gps:{...}}; [DERIVED] dasar T12 (waktu tunggu) dan T13 (jarak penjual)"),
    params(("id" = Uuid, Path, description = "id pesanan"),
           ("X-Integrity-Token" = Option<String>, Header, description = "Token Play Integrity (dev: STUB-OK)")),
    responses((status = 200, description = "distance_m, arrived_at, waited_minutes"), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn location(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let v = strict(&body, &["gps"])?;
    let (fix, gps) = sub_gps(&v)?;
    owns(&state, id, owner_id(&a)).await?;
    super::location::run_check_hashed(&state, &a.0, &headers, &fix, &body).await?;
    let max = int_setting(&state, "handover_max_distance_m").await?;
    let now = now(&state);
    let mut tx = begin(&state).await?;
    let o = order_flow::lock(&mut tx, id, Scope::Seller(owner_id(&a)))
        .await
        .map_err(flow_err)?;
    if o.status != Status::OutForDelivery {
        return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION));
    }
    let d = dist_m(gps, o.delivery);
    order_flow::set_seller_position(&mut tx, id, gps, now)
        .await
        .map_err(db_err)?;
    let near = handover_in_range(d, max);
    order_flow::set_arrival(&mut tx, id, near, now)
        .await
        .map_err(db_err)?;
    let arrived = if near {
        o.seller_arrived_at.or(Some(now))
    } else {
        None
    };
    tx.commit().await.map_err(db_err)?;
    Ok(ok(
        json!({"distance_m": d, "arrived_at": arrived, "waited_minutes": waited_minutes(arrived, now)}),
    ))
}

// ------------------------------------------------------------------ T11 deliver

async fn verified_photo(
    state: &AppState,
    owner: Uuid,
    media: Uuid,
    purpose: &str,
) -> Result<(), AppError> {
    let m = db::media::find_owned(&state.pool, media, owner)
        .await
        .map_err(db_err)?
        .ok_or_else(|| bad("Foto bukti tidak valid.", "photo_media_id", "NOT_FOUND"))?;
    if m.purpose != purpose || m.verified_at.is_none() {
        return Err(bad(
            "Foto bukti tidak valid.",
            "photo_media_id",
            "NOT_VERIFIED",
        ));
    }
    Ok(())
}

fn uuid_field(v: &Value, k: &str) -> Result<Option<Uuid>, AppError> {
    match v.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(x) => x
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .map(Some)
            .ok_or_else(|| AppError::validation(k, "INVALID_UUID")),
    }
}

fn rupiah(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/deliver", tag = "order-lifecycle-handover",
    request_body(content = String, description = "{pin | qr_payload, gps, photo_media_id?, override_reason?}"),
    params(("id" = Uuid, Path, description = "id pesanan"),
           ("X-Integrity-Token" = Option<String>, Header, description = "Token Play Integrity (dev: STUB-OK)")),
    responses((status = 200, description = "T11: DELIVERED_PAID"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError),
              (status = 410, description = "PIN_EXPIRED", body = dto::ApiError),
              (status = 422, description = "PIN_INVALID / OUT_OF_RANGE", body = dto::ApiError),
              (status = 423, description = "PIN_LOCKED", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn deliver(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let owner = owner_id(&a);
    let v = strict(
        &body,
        &[
            "pin",
            "qr_payload",
            "gps",
            "photo_media_id",
            "override_reason",
        ],
    )?;
    let pin = match (
        v.get("pin").and_then(Value::as_str),
        v.get("qr_payload").and_then(Value::as_str),
    ) {
        (Some(p), None) => p.to_owned(),
        (None, Some(q)) => domain::pin::pin_from_qr(&id.to_string(), q)
            .ok_or_else(|| bad("PIN harus 6 digit.", "qr_payload", "INVALID"))?,
        _ => return Err(bad("PIN harus 6 digit.", "pin", "REQUIRED")),
    };
    if !domain::pin::is_valid_format(&pin) {
        return Err(bad("PIN harus 6 digit.", "pin", "INVALID_FORMAT"));
    }
    let (fix, gps) = sub_gps(&v)?;
    let photo = uuid_field(&v, "photo_media_id")?;
    let override_reason = text_of(
        v.get("override_reason")
            .and_then(Value::as_str)
            .map(str::to_owned),
    )?;
    owns(&state, id, owner).await?;
    super::location::run_check_hashed(&state, &a.0, &headers, &fix, &body).await?;
    let max_d = int_setting(&state, "handover_max_distance_m").await?;
    let need_photo = bool_setting(&state, "require_handover_photo").await?;
    let hours = int_setting(&state, "complaint_window_hours").await?;
    let now = now(&state);
    if let Some(m) = photo {
        verified_photo(&state, owner, m, "HANDOVER").await?;
    }
    let mut tx = begin(&state).await?;
    let o = order_flow::lock(&mut tx, id, Scope::Seller(owner))
        .await
        .map_err(flow_err)?;
    if o.status != Status::OutForDelivery {
        return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION));
    }
    let d = dist_m(gps, o.delivery);
    let far = !handover_in_range(d, max_d);
    if far && override_reason.is_none() {
        return Err(AppError::new(ErrorKind::OUT_OF_RANGE)
            .with_message(format!("Anda terlalu jauh dari titik antar ({d} m).")));
    }
    if (far || need_photo) && photo.is_none() {
        return Err(bad(
            "Foto bukti wajib dilampirkan.",
            "photo_media_id",
            "REQUIRED",
        ));
    }
    let h = order_flow::handover_lock(&mut tx, id)
        .await
        .map_err(db_err)?
        .ok_or_else(|| AppError::new(ErrorKind::INVALID_STATE_TRANSITION))?;
    if let Some(until) = h.locked_until {
        if now < until {
            return Err(AppError::new(ErrorKind::PIN_LOCKED)
                .with_message("Terlalu banyak percobaan. Coba lagi 30 menit."));
        }
        order_flow::reset_attempts(&mut tx, id)
            .await
            .map_err(db_err)?;
    }
    if now >= h.expires_at {
        return Err(AppError::new(ErrorKind::PIN_EXPIRED).with_message("PIN sudah kedaluwarsa."));
    }
    if !services::handover_pin::verify(state.config.password_pepper.as_bytes(), &h.hash, &pin) {
        let (n, _) = order_flow::record_pin_failure(
            &mut tx,
            id,
            domain::pin::MAX_ATTEMPTS,
            domain::pin::LOCKOUT_MIN,
            now,
        )
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        let left = domain::pin::attempts_left(n);
        return Err(if left == 0 {
            AppError::new(ErrorKind::PIN_LOCKED)
                .with_message("Terlalu banyak percobaan. Coba lagi 30 menit.")
        } else {
            AppError::new(ErrorKind::PIN_INVALID)
                .with_message(format!("PIN salah. Sisa percobaan: {left}"))
                .with_detail("attempts_left", &left.to_string())
        });
    }
    let p = order_flow::deliver(
        &mut tx,
        &o,
        &DeliverEvidence {
            gps,
            distance_m: d,
            photo_media_id: photo,
            override_reason: override_reason.as_deref(),
        },
        hours,
        now,
    )
    .await
    .map_err(flow_err)?;
    notify_buyer(&mut tx, id, status_text(Status::DeliveredPaid)).await?;
    tx.commit().await.map_err(db_err)?;
    publish(&state, &p).await;
    Ok(ok(json!({
        "id": id, "status": p.status.as_str(), "version": p.version, "seller_distance_m": d,
        "cash_text": format!("Terima tunai Rp {}", rupiah(o.total_amount)),
    })))
}

// ------------------------------------------------------------------ reissue PIN

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/handover/reissue", tag = "order-lifecycle-handover",
    request_body(content = String, description = "{reason}"),
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 204, description = "PIN baru terbit untuk pembeli"), (status = 400, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn reissue(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let v = strict(&body, &["reason"])?;
    let reason = v
        .get("reason")
        .and_then(Value::as_str)
        .map(sanitize_text)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("Alasan penerbitan ulang wajib diisi.", "reason", "REQUIRED"))?;
    if reason.chars().count() > 200 {
        return Err(bad("Alasan maksimal 200 karakter.", "reason", "MAX_200"));
    }
    let ttl = int_setting(&state, "out_for_delivery_max_min").await?;
    let now = now(&state);
    let mut tx = begin(&state).await?;
    let o = order_flow::lock(&mut tx, id, Scope::Seller(owner_id(&a)))
        .await
        .map_err(flow_err)?;
    if o.status != Status::OutForDelivery {
        return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION));
    }
    order_flow::handover_lock(&mut tx, id)
        .await
        .map_err(db_err)?
        .ok_or_else(|| AppError::new(ErrorKind::INVALID_STATE_TRANSITION))?;
    let issued =
        services::handover_pin::issue(state.config.password_pepper.as_bytes(), &state.keyring, id)
            .map_err(AppError::internal)?;
    let expires = now + Duration::minutes(ttl);
    order_flow::reissue_pin(&mut tx, id, &issued.hash, &issued.encrypted, expires, now)
        .await
        .map_err(db_err)?;
    sqlx::query(
        "INSERT INTO order_status_history (order_id, from_status, to_status, actor, actor_id, reason, meta) \
         VALUES ($1, 'OUT_FOR_DELIVERY', 'OUT_FOR_DELIVERY', 'SELLER', $2, $3, '{\"event\":\"PIN_REISSUED\"}')",
    )
    .bind(id)
    .bind(o.seller_id)
    .bind(format!("PIN diterbitkan ulang: {reason}"))
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    notify_buyer(
        &mut tx,
        id,
        "PIN baru diterbitkan. Buka aplikasi untuk melihatnya",
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT)
}

// ------------------------------------------------------------------ T12 delivery failed

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/delivery-failed", tag = "order-lifecycle-handover",
    request_body(content = String, description = "{gps, note, photo_media_id, contact_attempts}"),
    params(("id" = Uuid, Path, description = "id pesanan"),
           ("X-Integrity-Token" = Option<String>, Header, description = "Token Play Integrity (dev: STUB-OK)")),
    responses((status = 200, description = "T12: DELIVERY_FAILED, strike BUYER_NO_SHOW diminta"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError),
              (status = 422, description = "OUT_OF_RANGE / DELIVERY_FAILED_TOO_EARLY", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn delivery_failed(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let owner = owner_id(&a);
    let v = strict(
        &body,
        &["gps", "note", "photo_media_id", "contact_attempts"],
    )?;
    let (fix, gps) = sub_gps(&v)?;
    let note = v
        .get("note")
        .and_then(Value::as_str)
        .map(sanitize_text)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("Catatan wajib diisi.", "note", "REQUIRED"))?;
    if note.chars().count() > 300 {
        return Err(bad("Catatan maksimal 300 karakter.", "note", "MAX_300"));
    }
    let photo = uuid_field(&v, "photo_media_id")?.ok_or_else(|| {
        bad(
            "Foto lokasi wajib dilampirkan.",
            "photo_media_id",
            "REQUIRED",
        )
    })?;
    let attempts = v
        .get("contact_attempts")
        .and_then(Value::as_i64)
        .filter(|n| (0..=20).contains(n))
        .ok_or_else(|| {
            bad(
                "Jumlah upaya menghubungi tidak valid.",
                "contact_attempts",
                "INVALID",
            )
        })? as i32;
    owns(&state, id, owner).await?;
    super::location::run_check_hashed(&state, &a.0, &headers, &fix, &body).await?;
    verified_photo(&state, owner, photo, "DELIVERY_FAIL").await?;
    let max_d = int_setting(&state, "handover_max_distance_m").await?;
    let min_wait = int_setting(&state, "delivery_failed_min_wait_min").await?;
    let expiry = int_setting(&state, "strike_expiry_days").await?;
    let now = now(&state);
    let mut tx = begin(&state).await?;
    let o = order_flow::lock(&mut tx, id, Scope::Seller(owner))
        .await
        .map_err(flow_err)?;
    if o.status != Status::OutForDelivery {
        return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION));
    }
    let d = dist_m(gps, o.delivery);
    if !handover_in_range(d, max_d) {
        return Err(AppError::new(ErrorKind::OUT_OF_RANGE)
            .with_message(format!("Anda terlalu jauh dari titik antar ({d} m).")));
    }
    let waited = waited_minutes(o.seller_arrived_at, now);
    if waited < min_wait {
        return Err(
            AppError::new(ErrorKind::DELIVERY_FAILED_TOO_EARLY).with_message(format!(
                "Tunggu minimal {min_wait} menit sebelum menandai gagal."
            )),
        );
    }
    let p = order_flow::delivery_failed(
        &mut tx,
        &o,
        &FailureEvidence {
            gps,
            distance_m: d,
            waited_minutes: waited,
            note: &note,
            photo_media_id: photo,
            contact_attempts: attempts,
        },
        now,
    )
    .await
    .map_err(flow_err)?;
    order_flow::request_strike(
        &mut tx,
        "BUYER",
        o.buyer_id,
        id,
        "BUYER_NO_SHOW",
        expiry,
        now,
    )
    .await
    .map_err(db_err)?;
    let contest_h = int_setting(&state, "delivery_failed_contest_hours").await?;
    db::dispute_flow::schedule_finalize(&mut tx, id, now, contest_h)
        .await
        .map_err(db_err)?;
    notify_buyer(&mut tx, id, status_text(Status::DeliveryFailed)).await?;
    tx.commit().await.map_err(db_err)?;
    publish(&state, &p).await;
    Ok(ok(
        json!({"id": id, "status": p.status.as_str(), "version": p.version, "waited_minutes": waited}),
    ))
}

// ------------------------------------------------------------------ chat

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MessageBody {
    pub body: String,
}

async fn peek(state: &AppState, id: Uuid, owner: Uuid) -> Result<Status, AppError> {
    let s: Option<String> = sqlx::query_scalar(
        "SELECT o.status::text FROM orders o JOIN stores s ON s.id = o.store_id WHERE o.id = $1 AND s.owner_id = $2",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    s.and_then(|s| Status::parse(&s))
        .ok_or_else(AppError::not_found)
}

#[utoipa::path(get, path = "/api/v1/seller/orders/{id}/messages", tag = "order-lifecycle-handover",
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 200, description = "Chat order"), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn messages(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    peek(&state, id, owner_id(&a)).await?;
    Ok(ok(messages_list(&state, id, owner_id(&a)).await?))
}

#[utoipa::path(post, path = "/api/v1/seller/orders/{id}/messages", tag = "order-lifecycle-handover", request_body = MessageBody,
    params(("id" = Uuid, Path, description = "id pesanan")),
    responses((status = 201, description = "Terkirim"), (status = 400, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn post_message(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let b: MessageBody = parse(&body)?;
    let status = peek(&state, id, owner_id(&a)).await?;
    let m = message_post(&state, id, status, owner_id(&a), &sanitize_text(&b.body)).await?;
    Ok((StatusCode::CREATED, ok(m)))
}

// ------------------------------------------------------------------ rekap, CSV, SSE

fn day_range(q: &HashMap<String, String>) -> Result<(DateTime<Utc>, DateTime<Utc>), AppError> {
    let from = parse_since(q.get("from").map(String::as_str))?
        .unwrap_or_else(|| Utc::now() - Duration::days(30));
    let to = parse_since(q.get("to").map(String::as_str))?
        .unwrap_or_else(|| Utc::now() + Duration::days(1));
    Ok((from, to))
}

#[utoipa::path(get, path = "/api/v1/seller/orders/summary", tag = "order-lifecycle-handover",
    params(("from" = Option<String>, Query, description = "RFC 3339"), ("to" = Option<String>, Query, description = "RFC 3339")),
    responses((status = 200, description = "Omzet tunai harian (hari WIB) dari DELIVERED_PAID/COMPLETED")),
    security(("bearer" = [])))]
pub async fn summary(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    let a = seller(auth)?;
    let (from, to) = day_range(&q_map(&uri))?;
    let rows = sqlx::query(
        "SELECT to_char((o.delivered_at AT TIME ZONE 'Asia/Jakarta')::date, 'YYYY-MM-DD') AS day, \
                COALESCE(SUM(o.total_amount), 0)::bigint AS total, count(*) AS n \
         FROM orders o JOIN stores s ON s.id = o.store_id \
         WHERE s.owner_id = $1 AND o.status IN ('DELIVERED_PAID','COMPLETED') \
           AND o.delivered_at >= $2 AND o.delivered_at < $3 GROUP BY 1 ORDER BY 1 DESC",
    )
    .bind(owner_id(&a))
    .bind(from)
    .bind(to)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(ok(rows
        .iter()
        .map(|r| json!({"date": r.get::<String, _>("day"), "total_cash": r.get::<i64, _>("total"), "orders": r.get::<i64, _>("n")}))
        .collect::<Vec<_>>()))
}

fn csv_cell(s: &str) -> String {
    // Cegah injeksi rumus spreadsheet dan kutip nilai berisi pemisah.
    let safe = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_owned()
    };
    if safe.contains([',', '"', '\n']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

#[utoipa::path(get, path = "/api/v1/seller/orders/export.csv", tag = "order-lifecycle-handover",
    params(("from" = Option<String>, Query, description = "RFC 3339"), ("to" = Option<String>, Query, description = "RFC 3339")),
    responses((status = 200, description = "CSV: order_code,status,total_amount,delivered_at; hanya toko pemanggil", content_type = "text/csv")),
    security(("bearer" = [])))]
pub async fn export_csv(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    uri: axum::http::Uri,
) -> Result<Response, AppError> {
    let a = seller(auth)?;
    let (from, to) = day_range(&q_map(&uri))?;
    let rows = sqlx::query(
        "SELECT o.order_code, o.status::text AS status, o.total_amount, o.delivered_at \
         FROM orders o JOIN stores s ON s.id = o.store_id \
         WHERE s.owner_id = $1 AND o.created_at >= $2 AND o.created_at < $3 \
         ORDER BY o.created_at DESC, o.id LIMIT 5000",
    )
    .bind(owner_id(&a))
    .bind(from)
    .bind(to)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let mut out = String::from("order_code,status,total_amount,delivered_at\n");
    for r in &rows {
        let at: Option<DateTime<Utc>> = r.get("delivered_at");
        out.push_str(&format!(
            "{},{},{},{}\n",
            csv_cell(&r.get::<String, _>("order_code")),
            r.get::<String, _>("status"),
            r.get::<i64, _>("total_amount"),
            at.map(|t| t.to_rfc3339()).unwrap_or_default()
        ));
    }
    let mut res = (StatusCode::OK, out).into_response();
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    h.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"pesanan.csv\""),
    );
    Ok(res)
}

/// SSE `ch:orders:{store_id}`. Redis mati -> 503; klien memakai polling `updated_since`.
pub async fn stream(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
) -> Result<Response, AppError> {
    let a = seller(auth)?;
    let (store, _) = super::seller_store::my_store(&state, owner_id(&a)).await?;
    sse(&state, &cache::keys::ch_orders(&store.to_string())).await
}

pub(super) async fn sse(state: &AppState, channel: &str) -> Result<Response, AppError> {
    let redis = state
        .redis
        .as_ref()
        .ok_or_else(|| AppError::new(ErrorKind::SERVICE_UNAVAILABLE))?;
    let rx = cache::pubsub::subscribe(redis.client(), channel)
        .await
        .map_err(|_| AppError::new(ErrorKind::SERVICE_UNAVAILABLE))?;
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|m| {
            (
                Ok::<Event, std::convert::Infallible>(Event::default().event("order").data(m)),
                rx,
            )
        })
    });
    Ok(Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response())
}
