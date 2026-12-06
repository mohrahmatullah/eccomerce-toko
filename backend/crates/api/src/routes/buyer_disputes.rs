//! disputes-refunds: sengketa pembeli: ajukan (T14/T16/T21), daftar, detail, pesan, konfirmasi refund dan
//! retur. Semua kueri disaring `opened_by`/`buyer_id` (IDOR -> 404); token penjual -> 403 `FORBIDDEN_ROLE`.

use super::buyer_cart::{bad, parse, uid};
use super::dispute_common::*;
use super::order_common::{cursor_decode, publish};
use super::{ok, ok_page};
use crate::error::AppError;
use crate::extract::{sanitize_text, AuthBuyer, IdempotencyKey};
use crate::idempotency;
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use db::dispute_flow::{self, OpenInput, Who};
use domain::disputes::Reason;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

use super::seller_store::db_err;

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenDisputeItem {
    pub order_item_id: String,
    pub qty: f64,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenDisputeBody {
    /// `NOT_RECEIVED|WRONG_ITEM|DAMAGED|QUANTITY_SHORT|QUALITY_BAD|OVERCHARGED|OTHER`; diabaikan untuk sanggahan T21.
    pub reason: Option<String>,
    pub description: String,
    pub items: Option<Vec<OpenDisputeItem>>,
    pub requested_amount: Option<i64>,
    pub media_ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DisputeMessageBody {
    pub body: String,
    pub media_ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RefundConfirmBody {
    pub received: bool,
    pub note: Option<String>,
}

#[utoipa::path(post, path = "/api/v1/buyer/orders/{id}/disputes", tag = "disputes-refunds", request_body = OpenDisputeBody,
    params(("id" = Uuid, Path, description = "id pesanan"), ("Idempotency-Key" = String, Header, description = "UUID wajib")),
    responses((status = 201, description = "Dispute OPEN; T14 (OUT_FOR_DELIVERY), T16 (DELIVERED_PAID), T21 (DELIVERY_FAILED)"),
              (status = 200, description = "Replay kunci sama (Idempotent-Replay: true)"),
              (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError),
              (status = 409, description = "ALREADY_EXISTS / INVALID_STATE_TRANSITION", body = dto::ApiError),
              (status = 422, description = "COMPLAINT_WINDOW_CLOSED / IDEMPOTENCY_KEY_REUSED", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn open(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(order_id): Path<Uuid>,
    key: Result<IdempotencyKey, AppError>,
    body: Bytes,
) -> Result<Response, AppError> {
    let a = forbid(auth)?;
    let user = uid(&a);
    let IdempotencyKey(key) = key.map_err(|e| e.with_message("Idempotency-Key wajib diisi."))?;
    let b: OpenDisputeBody = parse(&body)?;
    let reason = match b.reason.as_deref() {
        None => None,
        Some(r) => Some(
            Reason::parse_form(r)
                .ok_or_else(|| bad("Data komplain tidak valid.", "reason", "INVALID"))?,
        ),
    };
    let media = uuid_list(&b.media_ids, "media_ids")?;
    let mut items = vec![];
    for i in b.items.iter().flatten() {
        let id = Uuid::parse_str(&i.order_item_id)
            .map_err(|_| AppError::validation("items", "INVALID_UUID"))?;
        items.push((id, i.qty));
    }
    let desc = sanitize_text(&b.description);
    let payload = json!({"order": order_id, "body": &b});
    let st = state.clone();
    idempotency::run(
        &state.pool,
        user,
        "POST /buyer/orders/{id}/disputes",
        key,
        &payload,
        move || async move {
            let (photos, videos) = evidence_media(&st, user, &media).await?;
            let cfg = cfg(&st).await?;
            let now = clock(&st);
            let mut tx = st.pool.begin().await.map_err(db_err)?;
            let total_default: Option<i64> = sqlx::query_scalar(
                "SELECT total_amount FROM orders WHERE id = $1 AND buyer_id = $2",
            )
            .bind(order_id)
            .bind(user)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_err)?;
            let Some(total) = total_default else {
                return Err(AppError::not_found());
            };
            let opened = dispute_flow::open(
                &mut tx,
                order_id,
                user,
                &OpenInput {
                    reason,
                    description: &desc,
                    requested_amount: b.requested_amount.unwrap_or(total),
                    items,
                    photos,
                    videos,
                },
                &cfg,
                now,
            )
            .await
            .map_err(dispute_err)?;
            tx.commit().await.map_err(db_err)?;
            publish(&st, &opened.published).await;
            let d = detail(&st, opened.dispute_id, Who::Buyer(user), Some(user)).await?;
            Ok((StatusCode::CREATED, d))
        },
    )
    .await
}

fn query_map(q: Option<&str>) -> std::collections::HashMap<String, String> {
    crate::extract::query_pairs(q.unwrap_or("")).collect()
}

pub fn limit_of(q: &std::collections::HashMap<String, String>) -> Result<i64, AppError> {
    match q.get("limit") {
        None => Ok(20),
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| (1..=50).contains(n))
            .ok_or_else(|| AppError::validation("limit", "INVALID")),
    }
}

pub fn status_of(
    q: &std::collections::HashMap<String, String>,
) -> Result<Option<String>, AppError> {
    match q.get("status") {
        None => Ok(None),
        Some(s)
            if matches!(
                s.as_str(),
                "OPEN"
                    | "SELLER_RESPONDED"
                    | "UNDER_REVIEW"
                    | "RESOLVED_REFUND"
                    | "RESOLVED_REJECTED"
                    | "RESOLVED_DELIVERY_FAILED"
            ) =>
        {
            Ok(Some(s.clone()))
        }
        Some(_) => Err(AppError::validation("status", "INVALID")),
    }
}

pub fn order_filter(
    q: &std::collections::HashMap<String, String>,
) -> Result<Option<Uuid>, AppError> {
    match q.get("order_id") {
        None => Ok(None),
        Some(s) => Uuid::parse_str(s)
            .map(Some)
            .map_err(|_| AppError::validation("order_id", "INVALID_UUID")),
    }
}

#[utoipa::path(get, path = "/api/v1/buyer/disputes", tag = "disputes-refunds",
    params(("status" = Option<String>, Query, description = "filter status"), ("order_id" = Option<Uuid>, Query, description = "filter pesanan"),
           ("limit" = Option<u32>, Query, description = "1-50"), ("cursor" = Option<String>, Query, description = "kursor buram")),
    responses((status = 200, description = "Sengketa milik pembeli, terbaru dulu"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let q = query_map(uri.query());
    let cursor = cursor_decode(q.get("cursor").map(String::as_str))?;
    let (rows, next) = super::dispute_common::list(
        &state,
        Who::Buyer(uid(&a)),
        status_of(&q)?.as_deref(),
        order_filter(&q)?,
        false,
        limit_of(&q)?,
        cursor,
    )
    .await?;
    Ok(ok_page(rows, next))
}

#[utoipa::path(get, path = "/api/v1/buyer/disputes/{id}", tag = "disputes-refunds",
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 200, description = "Detail, bukti, pesan, ledger"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn get(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let u = uid(&a);
    Ok(ok(detail(&state, id, Who::Buyer(u), Some(u)).await?))
}

#[utoipa::path(post, path = "/api/v1/buyer/disputes/{id}/messages", tag = "disputes-refunds", request_body = DisputeMessageBody,
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 201, description = "Pesan tersimpan"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError), (status = 422, description = "DISPUTE_MESSAGE_LIMIT", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn post_message(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let u = uid(&a);
    let b: DisputeMessageBody = parse(&body)?;
    let text = sanitize_text(&b.body);
    let n = text.chars().count();
    if n == 0 || n > 1000 {
        return Err(bad(
            "Pesan harus 1 sampai 1000 karakter.",
            "body",
            "LENGTH_1_1000",
        ));
    }
    let ids = uuid_list(&b.media_ids, "media_ids")?;
    let (photos, videos) = evidence_media(&state, u, &ids).await?;
    let media: Vec<Uuid> = photos.into_iter().chain(videos).collect();
    let limit = super::order_common::int_setting(&state, "dispute_buyer_message_limit").await?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let mid = dispute_flow::buyer_message(&mut tx, id, u, &text, &media, limit)
        .await
        .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok((StatusCode::CREATED, ok(json!({"id": mid}))))
}

#[utoipa::path(post, path = "/api/v1/buyer/disputes/{id}/refund/confirm", tag = "disputes-refunds", request_body = RefundConfirmBody,
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 200, description = "received=true: CONFIRMED_BY_BUYER; received=false: laporan belum menerima"),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn confirm_refund(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let u = uid(&a);
    let b: RefundConfirmBody = parse(&body)?;
    let note = b
        .note
        .as_deref()
        .map(sanitize_text)
        .filter(|n| !n.is_empty());
    if note.as_ref().is_some_and(|n| n.chars().count() > 300) {
        return Err(bad("Catatan maksimal 300 karakter.", "note", "MAX_300"));
    }
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let l = dispute_flow::buyer_confirm(&mut tx, id, u, b.received, note.as_deref(), clock(&state))
        .await
        .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(
        json!({"refund_id": l.id, "status": l.status.as_str(), "buyer_reported_not_received": l.reported}),
    ))
}

#[utoipa::path(post, path = "/api/v1/buyer/disputes/{id}/return/confirm", tag = "disputes-refunds",
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 200, description = "Retur dikonfirmasi pembeli"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn confirm_return(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    dispute_flow::return_step(&mut tx, id, Who::Buyer(uid(&a)), "CONFIRMED")
        .await
        .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"return_status": "CONFIRMED"})))
}

#[utoipa::path(get, path = "/api/v1/buyer/disputes/{id}/evidence/{media_id}/url", tag = "disputes-refunds",
    params(("id" = Uuid, Path, description = "id sengketa"), ("media_id" = Uuid, Path, description = "id media bukti")),
    responses((status = 200, description = "URL baca berumur pendek"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn evidence_url(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path((id, media)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    evidence_visible(&state, id, media, Who::Buyer(uid(&a))).await?;
    Ok(ok(review_url(&state, media).await?))
}

#[allow(dead_code)]
fn _v() -> Value {
    Value::Null
}
