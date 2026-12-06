//! media-upload-pipeline: presign, penyelesaian, dan signed URL baca untuk pembeli dan penjual (SEC-36).

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::extract::{AuthBuyer, AuthSeller, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use cache::rate_limit::{policies, Decision};
use domain::media_policy::Role;
use dto::Envelope;
use serde::{Deserialize, Serialize};
use services::media::{MediaError, PresignRequest};
use std::collections::BTreeMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PresignBody {
    /// KTP, SELFIE, STORE, PRODUCT, DISPUTE_PHOTO, DISPUTE_VIDEO, HANDOVER, DELIVERY_FAIL, AVATAR.
    pub purpose: String,
    pub mime_type: String,
    pub size_bytes: i64,
    /// SHA-256 isi berkas (hex, 64 karakter).
    pub sha256: String,
}

impl Validate for PresignBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut bad = vec![];
        if self.purpose.is_empty() || self.purpose.len() > 32 {
            bad.push(("purpose", "INVALID"));
        }
        if self.mime_type.is_empty() || self.mime_type.len() > 64 {
            bad.push(("mime_type", "INVALID"));
        }
        if self.size_bytes <= 0 {
            bad.push(("size_bytes", "INVALID"));
        }
        bad
    }
}

#[derive(Serialize, ToSchema)]
pub struct PresignResponse {
    pub media_id: Uuid,
    pub upload_url: String,
    /// Field form yang dikirim sebelum field `file` pada POST multipart ke `upload_url`.
    pub headers: BTreeMap<String, String>,
    pub expires_in: i64,
}

#[derive(Serialize, ToSchema)]
pub struct MediaCompleted {
    pub media_id: Uuid,
    pub verified: bool,
    pub purpose: String,
    pub mime_type: String,
    pub size_bytes: i64,
}

#[derive(Serialize, ToSchema)]
pub struct MediaUrl {
    pub url: String,
    pub expires_in: i64,
}

fn map(e: MediaError) -> AppError {
    match e {
        MediaError::Forbidden => {
            AppError::new(ErrorKind::FORBIDDEN_ROLE).with_message("Anda tidak memiliki akses.")
        }
        MediaError::NotFound => AppError::not_found(),
        MediaError::Invalid { field, issue } => {
            AppError::validation(field, issue).with_message("Berkas tidak valid.")
        }
        MediaError::Internal(m) => AppError::internal(m),
    }
}

pub(super) fn svc(state: &AppState) -> Result<&services::media::MediaService, AppError> {
    state
        .media
        .as_ref()
        .ok_or_else(|| AppError::new(ErrorKind::SERVICE_UNAVAILABLE))
}

fn subject(claims: &services::tokens::Claims) -> Result<Uuid, AppError> {
    Uuid::parse_str(&claims.sub).map_err(AppError::internal)
}

async fn do_presign(
    state: &AppState,
    role: Role,
    claims: &services::tokens::Claims,
    body: Result<ValidatedJson<PresignBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let user = subject(claims)?;
    // Urutan: autentikasi (extractor), batas laju, lalu isi permintaan.
    let outcome = state
        .limiter
        .check(&policies::UPLOAD_PRESIGN, &user.to_string())
        .await;
    if let Decision::Limited { retry_after_secs } = outcome.decision {
        state
            .metrics
            .rate_limited
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return Err(AppError::new(ErrorKind::RATE_LIMITED).retry_after(retry_after_secs));
    }
    let ValidatedJson(b) = body.map_err(|e| {
        if e.kind == ErrorKind::VALIDATION_ERROR {
            e.with_message("Berkas tidak valid.")
        } else {
            e
        }
    })?;
    let p = svc(state)?
        .presign(
            role,
            user,
            PresignRequest {
                purpose: &b.purpose,
                mime_type: &b.mime_type,
                size_bytes: b.size_bytes,
                sha256_hex: &b.sha256,
            },
        )
        .await
        .map_err(map)?;
    Ok(ok(PresignResponse {
        media_id: p.media_id,
        upload_url: p.upload_url,
        headers: p.headers,
        expires_in: p.expires_in,
    }))
}

async fn do_complete(
    state: &AppState,
    claims: &services::tokens::Claims,
    id: Uuid,
) -> Result<impl IntoResponse, AppError> {
    let row = svc(state)?
        .complete(subject(claims)?, id)
        .await
        .map_err(map)?;
    Ok(ok(MediaCompleted {
        media_id: row.id,
        verified: row.verified_at.is_some(),
        purpose: row.purpose,
        mime_type: row.mime_type,
        size_bytes: row.size_bytes,
    }))
}

async fn do_url(
    state: &AppState,
    claims: &services::tokens::Claims,
    id: Uuid,
) -> Result<impl IntoResponse, AppError> {
    let (url, expires_in) = svc(state)?
        .signed_url(subject(claims)?, id)
        .await
        .map_err(map)?;
    Ok(ok(MediaUrl { url, expires_in }))
}

const PRESIGN_DOC: &str = "Presign berhasil";

#[utoipa::path(
    post, path = "/api/v1/buyer/media/presign", tag = "media", request_body = PresignBody,
    responses((status = 200, description = PRESIGN_DOC, body = Envelope<PresignResponse>),
        (status = 400, description = "VALIDATION_ERROR: Berkas tidak valid. (MIME_NOT_ALLOWED, SIZE_EXCEEDED)", body = dto::ApiError),
        (status = 403, description = "FORBIDDEN_ROLE: purpose di luar izin role", body = dto::ApiError),
        (status = 429, description = "RATE_LIMITED", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn buyer_presign(
    State(state): State<AppState>,
    auth: AuthBuyer,
    body: Result<ValidatedJson<PresignBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    do_presign(&state, Role::Buyer, &auth.0, body).await
}

#[utoipa::path(
    post, path = "/api/v1/seller/media/presign", tag = "media", request_body = PresignBody,
    responses((status = 200, description = PRESIGN_DOC, body = Envelope<PresignResponse>),
        (status = 400, description = "VALIDATION_ERROR: Berkas tidak valid.", body = dto::ApiError),
        (status = 403, description = "FORBIDDEN_ROLE: purpose di luar izin role", body = dto::ApiError),
        (status = 429, description = "RATE_LIMITED", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn seller_presign(
    State(state): State<AppState>,
    auth: AuthSeller,
    body: Result<ValidatedJson<PresignBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    do_presign(&state, Role::Seller, &auth.0, body).await
}

#[utoipa::path(
    post, path = "/api/v1/buyer/media/{id}/complete", tag = "media",
    params(("id" = Uuid, Path, description = "media_id")),
    responses((status = 200, description = "Terverifikasi (idempoten)", body = Envelope<MediaCompleted>),
        (status = 400, description = "VALIDATION_ERROR: MIME_MISMATCH, HASH_MISMATCH, SIZE_EXCEEDED, DURATION_EXCEEDED, OBJECT_MISSING", body = dto::ApiError),
        (status = 404, description = "NOT_FOUND", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn buyer_complete(
    State(state): State<AppState>,
    auth: AuthBuyer,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    do_complete(&state, &auth.0, id).await
}

#[utoipa::path(
    post, path = "/api/v1/seller/media/{id}/complete", tag = "media",
    params(("id" = Uuid, Path, description = "media_id")),
    responses((status = 200, description = "Terverifikasi (idempoten)", body = Envelope<MediaCompleted>),
        (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
        (status = 404, description = "NOT_FOUND", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn seller_complete(
    State(state): State<AppState>,
    auth: AuthSeller,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    do_complete(&state, &auth.0, id).await
}

#[utoipa::path(
    get, path = "/api/v1/buyer/media/{id}/url", tag = "media",
    params(("id" = Uuid, Path, description = "media_id")),
    responses((status = 200, description = "URL baca berumur pendek (<= 60 detik)", body = Envelope<MediaUrl>),
        (status = 404, description = "NOT_FOUND", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn buyer_url(
    State(state): State<AppState>,
    auth: AuthBuyer,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    do_url(&state, &auth.0, id).await
}

#[utoipa::path(
    get, path = "/api/v1/seller/media/{id}/url", tag = "media",
    params(("id" = Uuid, Path, description = "media_id")),
    responses((status = 200, description = "URL baca berumur pendek (<= 60 detik)", body = Envelope<MediaUrl>),
        (status = 404, description = "NOT_FOUND", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn seller_url(
    State(state): State<AppState>,
    auth: AuthSeller,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    do_url(&state, &auth.0, id).await
}
