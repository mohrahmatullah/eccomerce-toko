//! disputes-refunds: sengketa dan refund sisi penjual: lihat, tanggapi (ACCEPT/CONTEST), bukti susulan, retur,
//! tandai refund sudah dibayar. Disaring `stores.owner_id` (IDOR -> 404); token pembeli -> 403 `FORBIDDEN_ROLE`.

use super::buyer_cart::{bad, parse};
use super::buyer_disputes::{limit_of, order_filter, status_of};
use super::dispute_common::*;
use super::order_common::{cursor_decode, publish};
use super::seller_store::{db_err, owner_id};
use super::{ok, ok_page};
use crate::error::AppError;
use crate::extract::{sanitize_text, AuthSeller};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use db::dispute_flow::{self, Reply, SellerAction, Who};
use serde::Deserialize;
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DisputeRespondBody {
    /// `ACCEPT` atau `CONTEST`.
    pub action: String,
    pub message: Option<String>,
    pub media_ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SellerDisputeMessageBody {
    pub body: String,
    pub media_ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RefundMarkPaidBody {
    pub proof_media_id: Option<String>,
    pub note: String,
}

fn query_map(q: Option<&str>) -> std::collections::HashMap<String, String> {
    crate::extract::query_pairs(q.unwrap_or("")).collect()
}

#[utoipa::path(get, path = "/api/v1/seller/disputes", tag = "disputes-refunds",
    params(("status" = Option<String>, Query, description = "filter status"), ("order_id" = Option<Uuid>, Query, description = "filter pesanan"),
           ("limit" = Option<u32>, Query, description = "1-50"), ("cursor" = Option<String>, Query, description = "kursor buram")),
    responses((status = 200, description = "Sengketa toko sendiri"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let q = query_map(uri.query());
    let cursor = cursor_decode(q.get("cursor").map(String::as_str))?;
    let (rows, next) = super::dispute_common::list(
        &state,
        Who::Seller(owner_id(&a)),
        status_of(&q)?.as_deref(),
        order_filter(&q)?,
        false,
        limit_of(&q)?,
        cursor,
    )
    .await?;
    Ok(ok_page(rows, next))
}

#[utoipa::path(get, path = "/api/v1/seller/disputes/{id}", tag = "disputes-refunds",
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 200, description = "Detail tanpa data pribadi pembeli"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn get(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let o = owner_id(&a);
    Ok(ok(detail(&state, id, Who::Seller(o), Some(o)).await?))
}

#[utoipa::path(post, path = "/api/v1/seller/disputes/{id}/respond", tag = "disputes-refunds", request_body = DisputeRespondBody,
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 200, description = "ACCEPT: RESOLVED_REFUND + ledger; CONTEST: SELLER_RESPONDED"),
              (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn respond(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let owner = owner_id(&a);
    let b: DisputeRespondBody = parse(&body)?;
    let action = match b.action.as_str() {
        "ACCEPT" => SellerAction::Accept,
        "CONTEST" => SellerAction::Contest,
        _ => return Err(bad("Tindakan tidak valid.", "action", "INVALID")),
    };
    let msg = b
        .message
        .as_deref()
        .map(sanitize_text)
        .filter(|m| !m.is_empty());
    if msg.as_ref().is_some_and(|m| m.chars().count() > 1000) {
        return Err(bad("Pesan maksimal 1000 karakter.", "message", "MAX_1000"));
    }
    if action == SellerAction::Contest && msg.is_none() {
        return Err(bad("Pesan bantahan wajib diisi.", "message", "REQUIRED"));
    }
    let ids = uuid_list(&b.media_ids, "media_ids")?;
    let (photos, videos) = evidence_media(&state, owner, &ids).await?;
    let media: Vec<Uuid> = photos.into_iter().chain(videos).collect();
    let cfg = cfg(&state).await?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let r = dispute_flow::respond(
        &mut tx,
        id,
        owner,
        &Reply {
            action,
            message: msg.as_deref(),
            media: &media,
        },
        &cfg,
        clock(&state),
    )
    .await
    .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    if let Some(p) = &r.published {
        publish(&state, p).await;
    }
    Ok(ok(
        json!({"id": id, "status": r.status, "refund_id": r.ledger_id}),
    ))
}

#[utoipa::path(post, path = "/api/v1/seller/disputes/{id}/messages", tag = "disputes-refunds", request_body = SellerDisputeMessageBody,
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 201, description = "Bukti susulan tersimpan"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn post_message(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let owner = owner_id(&a);
    let b: SellerDisputeMessageBody = parse(&body)?;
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
    let (photos, videos) = evidence_media(&state, owner, &ids).await?;
    let media: Vec<Uuid> = photos.into_iter().chain(videos).collect();
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let mid = dispute_flow::seller_message(&mut tx, id, owner, &text, &media)
        .await
        .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok((StatusCode::CREATED, ok(json!({"id": mid}))))
}

#[utoipa::path(post, path = "/api/v1/seller/disputes/{id}/return-picked-up", tag = "disputes-refunds",
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 200, description = "Retur: barang diambil, menunggu konfirmasi pembeli"), (status = 403, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn return_picked_up(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    dispute_flow::return_step(&mut tx, id, Who::Seller(owner_id(&a)), "PICKED_UP")
        .await
        .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"return_status": "PICKED_UP"})))
}

#[utoipa::path(post, path = "/api/v1/seller/refunds/{id}/mark-paid", tag = "disputes-refunds", request_body = RefundMarkPaidBody,
    params(("id" = Uuid, Path, description = "id ledger refund")),
    responses((status = 200, description = "SELLER_CLAIMS_PAID, pembeli diminta konfirmasi"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn mark_paid(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let owner = owner_id(&a);
    let b: RefundMarkPaidBody = parse(&body)?;
    let note = sanitize_text(&b.note);
    let n = note.chars().count();
    if n == 0 || n > 300 {
        return Err(bad(
            "Catatan 1 sampai 300 karakter.",
            "note",
            "LENGTH_1_300",
        ));
    }
    let proof = match &b.proof_media_id {
        None => None,
        Some(s) => {
            let m = Uuid::parse_str(s)
                .map_err(|_| AppError::validation("proof_media_id", "INVALID_UUID"))?;
            let (p, v) = evidence_media(&state, owner, &[m]).await?;
            p.into_iter().chain(v).next()
        }
    };
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let l = dispute_flow::mark_paid(&mut tx, id, owner, proof, &note, clock(&state))
        .await
        .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"id": l.id, "status": l.status.as_str()})))
}

#[utoipa::path(get, path = "/api/v1/seller/disputes/{id}/evidence/{media_id}/url", tag = "disputes-refunds",
    params(("id" = Uuid, Path, description = "id sengketa"), ("media_id" = Uuid, Path, description = "id media bukti")),
    responses((status = 200, description = "URL baca berumur pendek"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn evidence_url(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path((id, media)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    evidence_visible(&state, id, media, Who::Seller(owner_id(&a))).await?;
    Ok(ok(review_url(&state, media).await?))
}
