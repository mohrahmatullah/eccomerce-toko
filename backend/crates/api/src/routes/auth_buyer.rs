//! `/auth/buyer/*` (FRD §6.3). Tugas 2.1: permintaan OTP dan registrasi pembeli.

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, Authenticated, ClientMeta, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use dto::{AuthSession, AuthUser, Envelope, OtpChallenge, OtpRequested};
use serde::Deserialize;
use services::auth::{
    normalize_phone, AuthError, LoginInput, LoginOutcome, RegisterBuyer, Role, Session,
};
use services::otp::{OtpError, OtpPurpose};
use services::password::{check_policy, PolicyError};
use services::tokens::Audience;
use utoipa::ToSchema;

/// Tujuan OTP yang tersedia di grup ini (tujuan lain ditambah oleh tugas 2.2, 2.4).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OtpPurposeBody {
    Register,
    ResetPassword,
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
            AuthError::WrongCurrentPassword => {
                AppError::validation("current_password", "INCORRECT")
            }
            AuthError::HasActiveOrders => AppError::new(ErrorKind::INVALID_STATE_TRANSITION)
                .with_message(
                    "Akun tidak dapat dihapus karena masih ada pesanan aktif atau sengketa.",
                ),
            AuthError::SamePhone => AppError::validation("new_phone", "SAME_AS_CURRENT"),
            AuthError::Unauthenticated => AppError::unauthenticated(),
            AuthError::TokenExpired => AppError::new(ErrorKind::TOKEN_EXPIRED),
            AuthError::ReuseDetected => AppError::new(ErrorKind::TOKEN_REUSE_DETECTED)
                .with_message("Sesi tidak valid. Silakan masuk kembali."),
            AuthError::InvalidCredentials => {
                AppError::new(ErrorKind::UNAUTHENTICATED).with_message("Nomor atau password salah.")
            }
            AuthError::Locked { retry_after_secs } => AppError::new(ErrorKind::ACCOUNT_LOCKED)
                .with_message("Akun dikunci sementara. Coba lagi 15 menit.")
                .retry_after(retry_after_secs),
            AuthError::Suspended { reason, until } => {
                let mut e =
                    AppError::new(ErrorKind::ACCOUNT_SUSPENDED).with_message("Akun ditangguhkan.");
                if let Some(r) = reason {
                    e = e.with_detail("status_reason", &r);
                }
                if let Some(u) = until {
                    e = e.with_detail("status_until", &u.to_rfc3339());
                }
                e
            }
            AuthError::RoleMismatch { expected } => AppError::new(ErrorKind::ROLE_MISMATCH)
                .with_message(match expected {
                    Role::Buyer => "Akun ini bukan akun pembeli.",
                    Role::Seller => "Akun ini bukan akun penjual.",
                }),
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
    let purpose = match body.purpose {
        OtpPurposeBody::Register => OtpPurpose::Register,
        OtpPurposeBody::ResetPassword => OtpPurpose::ResetPassword,
    };
    let issued = state
        .auth
        .request_otp(Role::Buyer, purpose, &body.phone, &ctx)
        .await?;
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

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LoginBody {
    pub phone: String,
    pub password: String,
    /// Wajib pada perangkat baru setelah respons 202.
    pub otp_code: Option<String>,
}

impl Validate for LoginBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut problems = vec![];
        match normalize_phone(&self.phone) {
            Some(p) => self.phone = p,
            None => problems.push(("phone", "INVALID_PHONE")),
        }
        if self.password.is_empty() || self.password.len() > 512 {
            problems.push(("password", "INVALID_LENGTH"));
        }
        if let Some(c) = &self.otp_code {
            if c.len() != 6 || !c.bytes().all(|b| b.is_ascii_digit()) {
                problems.push(("otp_code", "INVALID_CODE"));
            }
        }
        problems
    }
}

#[utoipa::path(
    post, path = "/api/v1/auth/buyer/login", tag = "auth-buyer",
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
    let ctx = meta.into_ctx(Audience::Buyer)?;
    let outcome = state
        .auth
        .login(
            Role::Buyer,
            Audience::Buyer,
            LoginInput {
                phone: body.phone,
                password: body.password,
                otp_code: body.otp_code,
            },
            &ctx,
        )
        .await?;
    Ok(match outcome {
        LoginOutcome::Session(s) => ok(session_dto(s)).into_response(),
        LoginOutcome::OtpRequired(i) => (
            StatusCode::ACCEPTED,
            ok(OtpChallenge {
                otp_required: true,
                expires_in_sec: i.expires_in_secs,
                resend_after_sec: i.resend_after_secs,
            }),
        )
            .into_response(),
    })
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RefreshBody {
    pub refresh_token: String,
}

impl Validate for RefreshBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        if self.refresh_token.is_empty() || self.refresh_token.len() > 128 {
            vec![("refresh_token", "INVALID_LENGTH")]
        } else {
            vec![]
        }
    }
}

#[utoipa::path(
    post, path = "/api/v1/auth/buyer/refresh", tag = "auth-buyer",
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
    let ctx = meta.into_ctx(Audience::Buyer)?;
    let session = state
        .auth
        .refresh(Audience::Buyer, &body.refresh_token, &ctx)
        .await?;
    Ok(ok(session_dto(session)))
}

#[utoipa::path(
    post, path = "/api/v1/auth/buyer/logout", tag = "auth-buyer",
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
    auth.require_audience(Audience::Buyer)?;
    state.auth.logout(&auth.0).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetPasswordBody {
    pub phone: String,
    pub otp_code: String,
    pub new_password: String,
}

/// Aturan password baru yang sama dengan registrasi.
pub fn password_problem(p: &str) -> Option<&'static str> {
    match check_policy(p) {
        Ok(()) => None,
        Err(PolicyError::TooShort) => Some("MIN_8"),
        Err(PolicyError::TooLong) => Some("MAX_128"),
        Err(PolicyError::Common) => Some("TOO_COMMON"),
    }
}

impl Validate for ResetPasswordBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut problems = vec![];
        match normalize_phone(&self.phone) {
            Some(p) => self.phone = p,
            None => problems.push(("phone", "INVALID_PHONE")),
        }
        if self.otp_code.len() != 6 || !self.otp_code.bytes().all(|b| b.is_ascii_digit()) {
            problems.push(("otp_code", "INVALID_CODE"));
        }
        if let Some(issue) = password_problem(&self.new_password) {
            problems.push(("new_password", issue));
        }
        problems
    }
}

#[utoipa::path(
    post, path = "/api/v1/auth/buyer/password/reset", tag = "auth-buyer",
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
    meta.into_ctx(Audience::Buyer)?;
    state
        .auth
        .reset_password(Role::Buyer, &body.phone, &body.otp_code, body.new_password)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
