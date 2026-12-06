//! disputes-refunds: mediasi admin (ADM-DSP-01): antrean berurut `admin_sla_at`, detail dengan log PIN/GPS,
//! keputusan, minta bukti, wanprestasi dan paksa refund. Baca untuk semua sub-peran (`ViewOrders`); aksi hanya
//! `DecideDispute` (DISPUTE_MEDIATOR, SUPER_ADMIN). Keputusan butuh re-auth (SEC-03, keputusan Gate 0).

use super::buyer_cart::{bad, parse};
use super::buyer_disputes::{limit_of, order_filter, status_of};
use super::dispute_common::*;
use super::order_common::{cursor_decode, publish};
use super::seller_store::db_err;
use super::{ok, ok_page};
use crate::error::AppError;
use crate::extract::{sanitize_text, AuthAdmin};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use db::dispute_flow::{self, DecideInput, Who};
use domain::disputes::Decision;
use domain::permissions::Permission;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DisputeDecisionBody {
    /// `REFUND_FULL|REFUND_PARTIAL|REJECT_COMPLAINT|DELIVERY_FAILED_UPHELD`.
    pub decision: String,
    pub amount: Option<i64>,
    pub return_required: Option<bool>,
    pub note: Option<String>,
    /// Hanya `REJECT_COMPLAINT`: klaim fiktif -> strike pembeli.
    pub false_claim: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DisputeEvidenceRequestBody {
    /// `BUYER` atau `SELLER`.
    pub to: String,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RefundAdminNoteBody {
    pub note: Option<String>,
}

fn query_map(q: Option<&str>) -> std::collections::HashMap<String, String> {
    crate::extract::query_pairs(q.unwrap_or("")).collect()
}

fn note_of(raw: &Option<String>) -> Result<String, AppError> {
    let n = raw.as_deref().map(sanitize_text).unwrap_or_default();
    if n.is_empty() {
        return Err(bad("Catatan keputusan wajib diisi.", "note", "REQUIRED"));
    }
    if n.chars().count() > 1000 {
        return Err(bad("Catatan maksimal 1000 karakter.", "note", "MAX_1000"));
    }
    Ok(n)
}

#[utoipa::path(get, path = "/api/v1/admin/disputes", tag = "disputes-refunds",
    params(("queue" = Option<bool>, Query, description = "true: hanya yang butuh tindakan, urut admin_sla_at"),
           ("status" = Option<String>, Query, description = "filter status"), ("order_id" = Option<Uuid>, Query, description = "filter pesanan"),
           ("limit" = Option<u32>, Query, description = "1-50"), ("cursor" = Option<String>, Query, description = "kursor buram")),
    responses((status = 200, description = "Antrean sengketa dengan penanda sla_overdue dan refund"), (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthAdmin,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewOrders)?;
    let q = query_map(uri.query());
    let queue = q.get("queue").is_some_and(|v| v == "true" || v == "1");
    let cursor = cursor_decode(q.get("cursor").map(String::as_str))?;
    let (rows, next) = super::dispute_common::list(
        &state,
        Who::Any,
        status_of(&q)?.as_deref(),
        order_filter(&q)?,
        queue,
        limit_of(&q)?,
        cursor,
    )
    .await?;
    Ok(ok_page(rows, next))
}

#[utoipa::path(get, path = "/api/v1/admin/disputes/{id}", tag = "disputes-refunds",
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 200, description = "Detail + bukti kedua pihak + log PIN/GPS/waktu"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn get(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewOrders)?;
    let mut out = detail(&state, id, Who::Any, None).await?;
    let order_id: Uuid =
        serde_json::from_value(out["order_id"].clone()).map_err(AppError::internal)?;
    let h = sqlx::query(
        "SELECT verified_at, seller_distance_m, attempts, lockout_flagged_at, override_reason, \
                ST_Y(seller_gps::geometry) AS lat, ST_X(seller_gps::geometry) AS lng \
         FROM order_handovers WHERE order_id = $1",
    )
    .bind(order_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    out["handover"] = match h {
        Some(h) => json!({
            "verified_at": h.get::<Option<DateTime<Utc>>, _>("verified_at"),
            "seller_distance_m": h.get::<Option<i32>, _>("seller_distance_m"),
            "seller_gps": h.get::<Option<f64>, _>("lat").zip(h.get::<Option<f64>, _>("lng")).map(|(la, ln)| json!({"lat": la, "lng": ln})),
            "attempts": h.get::<i32, _>("attempts"),
            "lockout_flagged_at": h.get::<Option<DateTime<Utc>>, _>("lockout_flagged_at"),
            "override_reason": h.get::<Option<String>, _>("override_reason"),
        }),
        None => Value::Null,
    };
    let f = sqlx::query(
        "SELECT distance_m, waited_minutes, note, contact_attempts, failed_at, photo_media_id FROM order_delivery_failures WHERE order_id = $1",
    )
    .bind(order_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    out["delivery_failure"] = match f {
        Some(f) => json!({
            "distance_m": f.get::<i32, _>("distance_m"), "waited_minutes": f.get::<i32, _>("waited_minutes"),
            "note": f.get::<Option<String>, _>("note"), "contact_attempts": f.get::<i32, _>("contact_attempts"),
            "failed_at": f.get::<DateTime<Utc>, _>("failed_at"), "photo_media_id": f.get::<Option<Uuid>, _>("photo_media_id"),
        }),
        None => Value::Null,
    };
    Ok(ok(out))
}

#[utoipa::path(post, path = "/api/v1/admin/disputes/{id}/decision", tag = "disputes-refunds", request_body = DisputeDecisionBody,
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 200, description = "Keputusan tersimpan: T17/T18/T19, ledger, audit"), (status = 400, body = dto::ApiError),
              (status = 401, description = "butuh re-auth", body = dto::ApiError), (status = 403, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, description = "INVALID_STATE_TRANSITION (keputusan ganda)", body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn decision(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::DecideDispute)?;
    state.auth.require_reauth(&auth.0).await?;
    let b: DisputeDecisionBody = parse(&body)?;
    let d = Decision::parse(&b.decision)
        .ok_or_else(|| bad("Keputusan tidak valid.", "decision", "INVALID"))?;
    let note = note_of(&b.note)?;
    let cfg = cfg(&state).await?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let r = dispute_flow::decide(
        &mut tx,
        id,
        auth.0.user_id,
        &DecideInput {
            decision: d,
            amount: b.amount,
            return_required: b.return_required == Some(true) && d.is_refund(),
            note: &note,
            false_claim: b.false_claim == Some(true) && d == Decision::RejectComplaint,
        },
        &cfg,
        clock(&state),
    )
    .await
    .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    publish(&state, &r.published).await;
    Ok(ok(
        json!({"id": id, "status": r.status, "decision": d.as_str(), "amount": r.amount, "refund_id": r.ledger_id}),
    ))
}

#[utoipa::path(post, path = "/api/v1/admin/disputes/{id}/request-evidence", tag = "disputes-refunds", request_body = DisputeEvidenceRequestBody,
    params(("id" = Uuid, Path, description = "id sengketa")),
    responses((status = 201, description = "Permintaan tersimpan; status UNDER_REVIEW"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn request_evidence(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::DecideDispute)?;
    let b: DisputeEvidenceRequestBody = parse(&body)?;
    if !matches!(b.to.as_str(), "BUYER" | "SELLER") {
        return Err(bad("Tujuan tidak valid.", "to", "INVALID"));
    }
    let msg = b.message.as_deref().map(sanitize_text).unwrap_or_default();
    if msg.is_empty() || msg.chars().count() > 1000 {
        return Err(bad(
            "Pesan 1 sampai 1000 karakter.",
            "message",
            "LENGTH_1_1000",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let mid = dispute_flow::request_evidence(&mut tx, id, auth.0.user_id, &b.to, &msg)
        .await
        .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok((
        StatusCode::CREATED,
        ok(json!({"id": mid, "status": "UNDER_REVIEW"})),
    ))
}

#[utoipa::path(post, path = "/api/v1/admin/refunds/{id}/mark-defaulted", tag = "disputes-refunds", request_body = RefundAdminNoteBody,
    params(("id" = Uuid, Path, description = "id ledger refund")),
    responses((status = 200, description = "DEFAULTED, toko SUSPENDED, strike SELLER_REFUND_DEFAULT diminta"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn mark_defaulted(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::DecideDispute)?;
    let b: RefundAdminNoteBody = parse(&body)?;
    let note = note_of(&b.note)?;
    let cfg = cfg(&state).await?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let l = dispute_flow::mark_defaulted(&mut tx, id, auth.0.user_id, &note, &cfg, clock(&state))
        .await
        .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"id": l.id, "status": l.status.as_str()})))
}

#[utoipa::path(post, path = "/api/v1/admin/refunds/{id}/force", tag = "disputes-refunds", request_body = RefundAdminNoteBody,
    params(("id" = Uuid, Path, description = "id ledger refund")),
    responses((status = 200, description = "FORCED_BY_ADMIN, settled_at terisi, audit"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn force(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::DecideDispute)?;
    let b: RefundAdminNoteBody = parse(&body)?;
    let note = note_of(&b.note)?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let l = dispute_flow::force(&mut tx, id, auth.0.user_id, &note, clock(&state))
        .await
        .map_err(dispute_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"id": l.id, "status": l.status.as_str()})))
}

#[utoipa::path(get, path = "/api/v1/admin/disputes/{id}/evidence/{media_id}/url", tag = "disputes-refunds",
    params(("id" = Uuid, Path, description = "id sengketa"), ("media_id" = Uuid, Path, description = "id media bukti")),
    responses((status = 200, description = "URL baca berumur pendek"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn evidence_url(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path((id, media)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewOrders)?;
    evidence_visible(&state, id, media, Who::Any).await?;
    Ok(ok(review_url(&state, media).await?))
}

#[allow(dead_code)]
fn _q() -> Option<Uuid> {
    order_filter(&Default::default()).ok().flatten()
}
