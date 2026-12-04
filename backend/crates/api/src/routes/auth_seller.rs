//! `/auth/seller/*` (FRD §6.3): pembungkus tipis di atas `auth_common`.

use super::auth_common::{
    self as c, LoginBody, OtpRequestBody, RefreshBody, RegisterBody, ResetPasswordBody, SELLER,
};
use crate::error::AppError;
use crate::extract::{Authenticated, ClientMeta, ValidatedJson};
use crate::state::AppState;
use axum::extract::State;
use axum::response::IntoResponse;
use dto::{AuthSession, Envelope, OtpChallenge, OtpRequested};

#[utoipa::path(
    post, path = "/api/v1/auth/seller/otp/request", tag = "auth-seller",
    request_body = OtpRequestBody,
    responses(
        (status = 200, description = "Permintaan diterima (respons seragam)", body = Envelope<OtpRequested>),
        (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
        (status = 429, description = "RATE_LIMITED (cooldown atau batas per nomor/IP)", body = dto::ApiError)
    )
)]
pub async fn otp_request(
    State(state): State<AppState>,
    meta: ClientMeta,
    ValidatedJson(body): ValidatedJson<OtpRequestBody>,
) -> Result<impl IntoResponse, AppError> {
    c::otp_request(&state, meta, body, SELLER).await
}

#[utoipa::path(
    post, path = "/api/v1/auth/seller/register", tag = "auth-seller",
    request_body = RegisterBody,
    responses(
        (status = 201, description = "Akun ACTIVE dibuat", body = Envelope<AuthSession>),
        (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
        (status = 403, description = "ACCOUNT_BLACKLISTED", body = dto::ApiError),
        (status = 409, description = "ALREADY_EXISTS", body = dto::ApiError),
        (status = 422, description = "OTP_INVALID", body = dto::ApiError),
        (status = 423, description = "OTP_LOCKED", body = dto::ApiError)
    )
)]
pub async fn register(
    State(state): State<AppState>,
    meta: ClientMeta,
    ValidatedJson(body): ValidatedJson<RegisterBody>,
) -> Result<impl IntoResponse, AppError> {
    c::register(&state, meta, body, SELLER).await
}

#[utoipa::path(
    post, path = "/api/v1/auth/seller/login", tag = "auth-seller",
    request_body = LoginBody,
    responses(
        (status = 200, description = "Sesi baru", body = Envelope<AuthSession>),
        (status = 202, description = "Perangkat baru: OTP dikirim", body = Envelope<OtpChallenge>),
        (status = 401, description = "UNAUTHENTICATED (nomor/password salah)", body = dto::ApiError),
        (status = 403, description = "ACCOUNT_SUSPENDED, ACCOUNT_BLACKLISTED, ROLE_MISMATCH", body = dto::ApiError),
        (status = 422, description = "OTP_INVALID", body = dto::ApiError),
        (status = 423, description = "ACCOUNT_LOCKED, OTP_LOCKED", body = dto::ApiError)
    )
)]
pub async fn login(
    State(state): State<AppState>,
    meta: ClientMeta,
    ValidatedJson(body): ValidatedJson<LoginBody>,
) -> Result<axum::response::Response, AppError> {
    c::login(&state, meta, body, SELLER).await
}

#[utoipa::path(
    post, path = "/api/v1/auth/seller/refresh", tag = "auth-seller",
    request_body = RefreshBody,
    responses(
        (status = 200, description = "Pasangan token baru", body = Envelope<AuthSession>),
        (status = 401, description = "UNAUTHENTICATED atau TOKEN_REUSE_DETECTED", body = dto::ApiError)
    )
)]
pub async fn refresh(
    State(state): State<AppState>,
    meta: ClientMeta,
    ValidatedJson(body): ValidatedJson<RefreshBody>,
) -> Result<impl IntoResponse, AppError> {
    c::refresh(&state, meta, body, SELLER).await
}

#[utoipa::path(
    post, path = "/api/v1/auth/seller/logout", tag = "auth-seller",
    responses(
        (status = 204, description = "Sesi perangkat ini dicabut"),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError),
        (status = 403, description = "AUDIENCE_MISMATCH", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn logout(
    State(state): State<AppState>,
    auth: Authenticated,
) -> Result<impl IntoResponse, AppError> {
    c::logout(&state, auth, SELLER).await
}

#[utoipa::path(
    post, path = "/api/v1/auth/seller/password/reset", tag = "auth-seller",
    request_body = ResetPasswordBody,
    responses(
        (status = 204, description = "Password diganti; semua sesi dicabut"),
        (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
        (status = 422, description = "OTP_INVALID", body = dto::ApiError),
        (status = 423, description = "OTP_LOCKED", body = dto::ApiError)
    )
)]
pub async fn reset_password(
    State(state): State<AppState>,
    meta: ClientMeta,
    ValidatedJson(body): ValidatedJson<ResetPasswordBody>,
) -> Result<impl IntoResponse, AppError> {
    c::reset_password(&state, meta, body, SELLER).await
}
