//! `/auth/buyer/*` (FRD §6.3). Tugas 2.1: permintaan OTP dan registrasi pembeli.

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, ClientMeta, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use dto::{AuthSession, AuthUser, Envelope, OtpRequested};
use serde::Deserialize;
use services::auth::{normalize_phone, AuthError, RegisterBuyer, Session};
use services::otp::OtpError;
use services::password::{check_policy, PolicyError};
use services::tokens::Audience;
use utoipa::ToSchema;

/// Tujuan OTP yang tersedia di grup ini (tujuan lain ditambah oleh tugas 2.2, 2.4).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OtpPurposeBody {
    Register,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OtpRequestBody {
    /// `08…`, `62…`, atau `+62…`; dinormalisasi ke E.164.
    pub phone: String,
    pub purpose: OtpPurposeBody,
}

impl Validate for OtpRequestBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        match normalize_phone(&self.phone) {
            Some(p) => {
                self.phone = p;
                vec![]
            }
            None => vec![("phone", "INVALID_PHONE")],
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RegisterBuyerBody {
    pub phone: String,
    /// 6 digit dari WhatsApp.
    pub otp_code: String,
    /// 2–60 karakter.
    pub full_name: String,
    /// 8–128 karakter, bukan password umum.
    pub password: String,
    /// Harus `true` (ToS dan Kebijakan Privasi).
    pub accept_tos: bool,
}

impl Validate for RegisterBuyerBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut problems = vec![];
        match normalize_phone(&self.phone) {
            Some(p) => self.phone = p,
            None => problems.push(("phone", "INVALID_PHONE")),
        }
        if self.otp_code.len() != 6 || !self.otp_code.bytes().all(|b| b.is_ascii_digit()) {
            problems.push(("otp_code", "INVALID_CODE"));
        }
        self.full_name = sanitize_text(&self.full_name);
        let n = self.full_name.chars().count();
        if n < 2 {
            problems.push(("full_name", "MIN_2"));
        } else if n > 60 {
            problems.push(("full_name", "MAX_60"));
        }
        match check_policy(&self.password) {
            Ok(()) => {}
            Err(PolicyError::TooShort) => problems.push(("password", "MIN_8")),
            Err(PolicyError::TooLong) => problems.push(("password", "MAX_128")),
            Err(PolicyError::Common) => problems.push(("password", "TOO_COMMON")),
        }
        if !self.accept_tos {
            problems.push(("accept_tos", "REQUIRED"));
        }
        problems
    }
}

impl From<OtpError> for AppError {
    fn from(e: OtpError) -> Self {
        match e {
            OtpError::Invalid { attempts_left } => AppError::new(ErrorKind::OTP_INVALID)
                .with_message("Kode OTP salah.")
                .with_detail("attempts_left", &attempts_left.to_string()),
            OtpError::Expired => {
                AppError::new(ErrorKind::OTP_INVALID).with_message("Kode OTP kedaluwarsa.")
            }
            OtpError::Locked => AppError::new(ErrorKind::OTP_LOCKED)
                .with_message("Terlalu banyak percobaan. Minta kode baru."),
            OtpError::RateLimited { retry_after_secs } => {
                AppError::new(ErrorKind::RATE_LIMITED).retry_after(retry_after_secs)
            }
            OtpError::Internal(m) => AppError::internal(m),
        }
    }
}

impl From<AuthError> for AppError {
    fn from(e: AuthError) -> Self {
        match e {
            AuthError::Blacklisted => {
                AppError::new(ErrorKind::ACCOUNT_BLACKLISTED).with_message("Akun diblokir.")
            }
            AuthError::AlreadyExists => AppError::new(ErrorKind::ALREADY_EXISTS),
            AuthError::Otp(o) => o.into(),
            AuthError::Internal(m) => AppError::internal(m),
        }
    }
}

fn session_dto(s: Session) -> AuthSession {
    AuthSession {
        access_token: s.access_token,
        access_expires_in: s.access_expires_in,
        refresh_token: s.refresh_token,
        user: AuthUser {
            id: s.user.id,
            role: s.user.role.into(),
            full_name: s.user.full_name,
            phone_e164: s.user.phone_e164,
            status: s.user.status.into(),
        },
    }
}

#[utoipa::path(
    post, path = "/api/v1/auth/buyer/otp/request", tag = "auth-buyer",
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
    let ctx = meta.into_ctx(Audience::Buyer)?;
    let issued = state.auth.request_register_otp(&body.phone, &ctx).await?;
    Ok(ok(OtpRequested {
        expires_in_sec: issued.expires_in_secs,
        resend_after_sec: issued.resend_after_secs,
    }))
}

#[utoipa::path(
    post, path = "/api/v1/auth/buyer/register", tag = "auth-buyer",
    request_body = RegisterBuyerBody,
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
    ValidatedJson(body): ValidatedJson<RegisterBuyerBody>,
) -> Result<impl IntoResponse, AppError> {
    let ctx = meta.into_ctx(Audience::Buyer)?;
    let session = state
        .auth
        .register_buyer(
            RegisterBuyer {
                phone: body.phone,
                full_name: body.full_name,
                password: body.password,
                otp_code: body.otp_code,
            },
            &ctx,
        )
        .await?;
    Ok((StatusCode::CREATED, ok(session_dto(session))))
}
