//! Logika bersama `/auth/buyer/*` dan `/auth/seller/*` (FRD §6.3); pembungkus per grup ada di `auth_buyer`/`auth_seller`.

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, Authenticated, ClientMeta, Validate};
use crate::state::AppState;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use dto::{AuthSession, AuthUser, OtpChallenge, OtpRequested};
use serde::Deserialize;
use services::auth::{
    normalize_phone, AuthError, LoginInput, LoginOutcome, RegisterInput, Role, Session,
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
pub struct RegisterBody {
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

impl Validate for RegisterBody {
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
            AuthError::DeviceAccountLimit { limit } => {
                AppError::new(ErrorKind::DEVICE_ACCOUNT_LIMIT)
                    .with_message(format!("Perangkat ini sudah dipakai oleh {limit} akun."))
            }
            AuthError::PhoneNotVerified => AppError::new(ErrorKind::PHONE_NOT_VERIFIED),
            AuthError::InvalidMfaCode => {
                AppError::new(ErrorKind::UNAUTHENTICATED).with_message("Kode verifikasi salah.")
            }
            AuthError::ReauthRequired => AppError::new(ErrorKind::UNAUTHENTICATED)
                .with_message("Autentikasi ulang diperlukan."),
            AuthError::ForbiddenRole => {
                AppError::new(ErrorKind::FORBIDDEN_ROLE).with_message("Anda tidak memiliki akses.")
            }
            AuthError::CsrfInvalid => AppError::new(ErrorKind::CSRF_INVALID),
            AuthError::NotFound => AppError::not_found(),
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
                let msg = match (&until, &reason) {
                    (Some(u), r) => format!(
                        "Akun Anda ditangguhkan sampai {}.{}",
                        id_date(*u),
                        r.as_deref()
                            .map(|r| format!(" Alasan: {r}."))
                            .unwrap_or_default()
                    ),
                    (None, _) => "Akun ditangguhkan.".to_owned(),
                };
                let mut e = AppError::new(ErrorKind::ACCOUNT_SUSPENDED).with_message(msg);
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

/// Grup endpoint `/auth/<role>/*`: role akun dan audience yang diterima (`X-App-Id`).
#[derive(Clone, Copy)]
pub struct Group {
    pub role: Role,
    pub audiences: &'static [Audience],
}

pub const BUYER: Group = Group {
    role: Role::Buyer,
    audiences: &[Audience::Buyer],
};
pub const SELLER: Group = Group {
    role: Role::Seller,
    audiences: &[Audience::Seller, Audience::SellerWeb],
};

pub fn session_dto(s: Session) -> AuthSession {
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
            admin_role: None,
        },
    }
}

pub async fn otp_request(
    state: &AppState,
    meta: ClientMeta,
    body: OtpRequestBody,
    g: Group,
) -> Result<impl IntoResponse, AppError> {
    let (ctx, _) = meta.into_ctx_for(g.audiences)?;
    let purpose = match body.purpose {
        OtpPurposeBody::Register => OtpPurpose::Register,
        OtpPurposeBody::ResetPassword => OtpPurpose::ResetPassword,
    };
    let issued = state
        .auth
        .request_otp(g.role, purpose, &body.phone, &ctx)
        .await?;
    Ok(ok(OtpRequested {
        expires_in_sec: issued.expires_in_secs,
        resend_after_sec: issued.resend_after_secs,
    }))
}

pub async fn register(
    state: &AppState,
    meta: ClientMeta,
    body: RegisterBody,
    g: Group,
) -> Result<impl IntoResponse, AppError> {
    let (ctx, aud) = meta.into_ctx_for(g.audiences)?;
    let session = state
        .auth
        .register(
            g.role,
            aud,
            RegisterInput {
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

pub async fn login(
    state: &AppState,
    meta: ClientMeta,
    body: LoginBody,
    g: Group,
) -> Result<axum::response::Response, AppError> {
    let (ctx, aud) = meta.into_ctx_for(g.audiences)?;
    let outcome = state
        .auth
        .login(
            g.role,
            aud,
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

pub async fn refresh(
    state: &AppState,
    meta: ClientMeta,
    body: RefreshBody,
    g: Group,
) -> Result<impl IntoResponse, AppError> {
    let (ctx, aud) = meta.into_ctx_for(g.audiences)?;
    let session = state.auth.refresh(aud, &body.refresh_token, &ctx).await?;
    Ok(ok(session_dto(session)))
}

pub async fn logout(
    state: &AppState,
    auth: Authenticated,
    g: Group,
) -> Result<impl IntoResponse, AppError> {
    auth.require_one_of(g.audiences)?;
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

pub async fn reset_password(
    state: &AppState,
    meta: ClientMeta,
    body: ResetPasswordBody,
    g: Group,
) -> Result<impl IntoResponse, AppError> {
    meta.into_ctx_for(g.audiences)?;
    state
        .auth
        .reset_password(g.role, &body.phone, &body.otp_code, body.new_password)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Tanggal gaya Indonesia di zona WIB, mis. `20 Des 2026`.
pub fn id_date(t: chrono::DateTime<chrono::Utc>) -> String {
    use chrono::Datelike;
    const M: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    let d = (t + chrono::Duration::hours(7)).date_naive();
    format!("{:02} {} {}", d.day(), M[d.month0() as usize], d.year())
}
