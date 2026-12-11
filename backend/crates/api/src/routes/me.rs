//! `GET /me` (FRD §6.3): profil sendiri untuk role BUYER/SELLER mana pun.

use super::ok;
use crate::error::AppError;
use crate::error::ErrorKind;
use crate::extract::{AnyAuth, Authenticated, ClientMeta, Validate, ValidatedJson};
use crate::routes::auth_common::password_problem;
use crate::state::AppState;
use axum::extract::Path;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use dto::{AuthUser, Envelope, OtpRequested, SessionItem};
use serde::Deserialize;
use services::auth::normalize_phone;
use services::tokens::Audience;
use utoipa::ToSchema;

#[utoipa::path(
    get, path = "/api/v1/me", tag = "me",
    responses(
        (status = 200, description = "Profil sendiri", body = Envelope<AuthUser>),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn me(
    State(state): State<AppState>,
    auth: AnyAuth,
) -> Result<impl IntoResponse, AppError> {
    match auth {
        AnyAuth::Token(a) => Ok(ok(user_dto(state.auth.me(a.user_id()).await?))),
        AnyAuth::Admin(a) => {
            let u = state.auth.admin_me(&a.0).await?;
            Ok(ok(AuthUser {
                id: u.id,
                role: "ADMIN".into(),
                full_name: u.full_name,
                phone_e164: String::new(),
                status: "ACTIVE".into(),
                admin_role: Some(u.admin_role.into()),
            }))
        }
    }
}

fn user_dto(u: services::auth::UserView) -> AuthUser {
    AuthUser {
        id: u.id,
        role: u.role.into(),
        full_name: u.full_name,
        phone_e164: u.phone_e164,
        status: u.status.into(),
        admin_role: None,
    }
}

/// Ganti nomor/password hanya untuk BUYER dan SELLER; admin memakai alur sendiri.
fn require_buyer_or_seller(auth: &Authenticated) -> Result<Audience, AppError> {
    if !matches!(auth.0.role.as_str(), "BUYER" | "SELLER") {
        return Err(AppError::new(ErrorKind::FORBIDDEN_ROLE));
    }
    Audience::parse(&auth.0.aud).ok_or_else(AppError::unauthenticated)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangePasswordBody {
    pub current_password: String,
    pub new_password: String,
}

impl Validate for ChangePasswordBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut problems = vec![];
        if self.current_password.is_empty() || self.current_password.len() > 512 {
            problems.push(("current_password", "INVALID_LENGTH"));
        }
        if let Some(issue) = password_problem(&self.new_password) {
            problems.push(("new_password", issue));
        }
        problems
    }
}

#[utoipa::path(
    put, path = "/api/v1/me/password", tag = "me",
    request_body = ChangePasswordBody,
    responses(
        (status = 204, description = "Password diganti; sesi perangkat lain dicabut"),
        (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn change_password(
    State(state): State<AppState>,
    auth: Authenticated,
    ValidatedJson(body): ValidatedJson<ChangePasswordBody>,
) -> Result<impl IntoResponse, AppError> {
    require_buyer_or_seller(&auth)?;
    state
        .auth
        .change_password(&auth.0, body.current_password, body.new_password)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PhoneOtpBody {
    pub new_phone: String,
}

impl Validate for PhoneOtpBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        match normalize_phone(&self.new_phone) {
            Some(p) => {
                self.new_phone = p;
                vec![]
            }
            None => vec![("new_phone", "INVALID_PHONE")],
        }
    }
}

#[utoipa::path(
    post, path = "/api/v1/me/phone/otp", tag = "me",
    request_body = PhoneOtpBody,
    responses(
        (status = 200, description = "OTP dikirim ke nomor lama dan baru (respons seragam)", body = Envelope<OtpRequested>),
        (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
        (status = 429, description = "RATE_LIMITED", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn phone_otp(
    State(state): State<AppState>,
    meta: ClientMeta,
    auth: Authenticated,
    ValidatedJson(body): ValidatedJson<PhoneOtpBody>,
) -> Result<impl IntoResponse, AppError> {
    let aud = require_buyer_or_seller(&auth)?;
    let ctx = meta.into_ctx(aud)?;
    let issued = state
        .auth
        .request_change_phone_otp(&auth.0, &body.new_phone, &ctx)
        .await?;
    Ok(ok(OtpRequested {
        expires_in_sec: issued.expires_in_secs,
        resend_after_sec: issued.resend_after_secs,
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangePhoneBody {
    pub new_phone: String,
    /// OTP yang dikirim ke nomor lama.
    pub old_otp_code: String,
    /// OTP yang dikirim ke nomor baru.
    pub new_otp_code: String,
}

impl Validate for ChangePhoneBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut problems = vec![];
        match normalize_phone(&self.new_phone) {
            Some(p) => self.new_phone = p,
            None => problems.push(("new_phone", "INVALID_PHONE")),
        }
        for (field, code) in [
            ("old_otp_code", &self.old_otp_code),
            ("new_otp_code", &self.new_otp_code),
        ] {
            if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
                problems.push((field, "INVALID_CODE"));
            }
        }
        problems
    }
}

#[utoipa::path(
    put, path = "/api/v1/me/phone", tag = "me",
    request_body = ChangePhoneBody,
    responses(
        (status = 200, description = "Nomor diganti; sesi lain dicabut", body = Envelope<AuthUser>),
        (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
        (status = 403, description = "ACCOUNT_BLACKLISTED", body = dto::ApiError),
        (status = 409, description = "ALREADY_EXISTS", body = dto::ApiError),
        (status = 422, description = "OTP_INVALID", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn change_phone(
    State(state): State<AppState>,
    auth: Authenticated,
    ValidatedJson(body): ValidatedJson<ChangePhoneBody>,
) -> Result<impl IntoResponse, AppError> {
    require_buyer_or_seller(&auth)?;
    let u = state
        .auth
        .change_phone(
            &auth.0,
            &body.new_phone,
            &body.old_otp_code,
            &body.new_otp_code,
        )
        .await?;
    Ok(ok(user_dto(u)))
}

#[utoipa::path(
    delete, path = "/api/v1/me", tag = "me",
    responses(
        (status = 204, description = "Akun dianonimkan"),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError),
        (status = 409, description = "INVALID_STATE_TRANSITION: masih ada order aktif atau sengketa", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn delete_me(
    State(state): State<AppState>,
    auth: Authenticated,
) -> Result<impl IntoResponse, AppError> {
    require_buyer_or_seller(&auth)?;
    state.auth.delete_account(&auth.0).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get, path = "/api/v1/me/sessions", tag = "me",
    responses(
        (status = 200, description = "Sesi aktif milik sendiri", body = Envelope<Vec<SessionItem>>),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn sessions(
    State(state): State<AppState>,
    auth: Authenticated,
) -> Result<impl IntoResponse, AppError> {
    require_buyer_or_seller(&auth)?;
    let rows = state.auth.sessions(&auth.0).await?;
    Ok(ok(rows
        .into_iter()
        .map(|r| SessionItem {
            id: r.id,
            platform: r.platform,
            app_pkg: r.app_pkg,
            app_version: r.app_version,
            first_seen_at: r.first_seen_at,
            last_seen_at: r.last_seen_at,
            current: r.current,
        })
        .collect::<Vec<_>>()))
}

#[utoipa::path(
    delete, path = "/api/v1/me/sessions/{id}", tag = "me",
    params(("id" = uuid::Uuid, Path, description = "Id sesi dari GET /me/sessions")),
    responses(
        (status = 204, description = "Sesi dicabut"),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError),
        (status = 404, description = "NOT_FOUND (bukan sesi milik sendiri)", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn revoke_session(
    State(state): State<AppState>,
    auth: Authenticated,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    require_buyer_or_seller(&auth)?;
    let id = uuid::Uuid::parse_str(&id).map_err(|_| AppError::not_found())?;
    state.auth.revoke_session(&auth.0, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
