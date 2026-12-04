//! `/auth/admin/*` dan rute admin pertama (FRD §6.3, §6.7): login dua langkah, sesi cookie, CSRF, re-auth.

use super::ok;
use crate::error::AppError;
use crate::extract::{
    AuthAdmin, ClientMeta, Validate, ValidatedJson, ADMIN_COOKIE_NAME, CSRF_COOKIE,
};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use domain::permissions::Permission;
use dto::{AdminLoginResult, AdminSessionData, AdminUserData, Envelope, SettingValue};
use serde::Deserialize;
use services::auth::AdminUser;
use services::tokens::Audience;
use utoipa::ToSchema;

fn user_data(u: AdminUser) -> AdminUserData {
    AdminUserData {
        id: u.id,
        email: u.email,
        full_name: u.full_name,
        admin_role: u.admin_role.into(),
    }
}

fn set_cookie(res: &mut Response, name: &str, value: &str, http_only: bool, max_age: i64) {
    let flags = if http_only { "HttpOnly; " } else { "" };
    let c = format!("{name}={value}; {flags}Secure; SameSite=Strict; Path=/; Max-Age={max_age}");
    if let Ok(v) = HeaderValue::from_str(&c) {
        res.headers_mut().append(header::SET_COOKIE, v);
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminLoginBody {
    pub email: String,
    pub password: String,
}

impl Validate for AdminLoginBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut p = vec![];
        self.email = self.email.trim().to_owned();
        if self.email.is_empty() || self.email.len() > 254 || !self.email.contains('@') {
            p.push(("email", "INVALID_EMAIL"));
        }
        if self.password.is_empty() || self.password.len() > 512 {
            p.push(("password", "INVALID_LENGTH"));
        }
        p
    }
}

#[utoipa::path(
    post, path = "/api/v1/auth/admin/login", tag = "auth-admin",
    request_body = AdminLoginBody,
    responses(
        (status = 200, description = "mfa_token; rahasia TOTP pada login pertama", body = Envelope<AdminLoginResult>),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError),
        (status = 423, description = "ACCOUNT_LOCKED", body = dto::ApiError)
    )
)]
pub async fn login(
    State(state): State<AppState>,
    meta: ClientMeta,
    ValidatedJson(body): ValidatedJson<AdminLoginBody>,
) -> Result<impl IntoResponse, AppError> {
    let ctx = meta.into_ctx(Audience::AdminWeb)?;
    let out = state
        .auth
        .admin_login(&body.email, body.password, &ctx)
        .await?;
    Ok(ok(AdminLoginResult {
        mfa_token: out.mfa_token,
        totp_enrollment_required: out.enrollment.is_some(),
        totp_secret: out.enrollment.as_ref().map(|e| e.secret_base32.clone()),
        otpauth_uri: out.enrollment.map(|e| e.otpauth_uri),
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MfaVerifyBody {
    pub mfa_token: String,
    /// 6 digit TOTP.
    pub code: Option<String>,
    /// Kode pemulihan sekali pakai (alternatif `code`).
    pub recovery_code: Option<String>,
}

impl Validate for MfaVerifyBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut p = vec![];
        if self.mfa_token.is_empty() || self.mfa_token.len() > 512 {
            p.push(("mfa_token", "INVALID_LENGTH"));
        }
        match (&self.code, &self.recovery_code) {
            (Some(c), None) if c.len() == 6 && c.bytes().all(|b| b.is_ascii_digit()) => {}
            (None, Some(r)) if !r.is_empty() && r.len() <= 32 => {}
            (Some(_), None) => p.push(("code", "INVALID_CODE")),
            (None, Some(_)) => p.push(("recovery_code", "INVALID_CODE")),
            _ => p.push(("code", "EXACTLY_ONE_OF_CODE_OR_RECOVERY_CODE")),
        }
        p
    }
}

#[utoipa::path(
    post, path = "/api/v1/auth/admin/mfa/verify", tag = "auth-admin",
    request_body = MfaVerifyBody,
    responses(
        (status = 200, description = "Sesi admin; cookie HttpOnly terpasang", body = Envelope<AdminSessionData>),
        (status = 401, description = "UNAUTHENTICATED: Kode verifikasi salah.", body = dto::ApiError),
        (status = 423, description = "ACCOUNT_LOCKED", body = dto::ApiError)
    )
)]
pub async fn mfa_verify(
    State(state): State<AppState>,
    meta: ClientMeta,
    ValidatedJson(body): ValidatedJson<MfaVerifyBody>,
) -> Result<Response, AppError> {
    let ctx = meta.into_ctx(Audience::AdminWeb)?;
    let s = state
        .auth
        .admin_mfa_verify(
            &body.mfa_token,
            body.code.as_deref(),
            body.recovery_code.as_deref(),
            &ctx,
        )
        .await?;
    let max_age = s.max_age_secs;
    let mut res = ok(AdminSessionData {
        csrf_token: s.csrf_token.clone(),
        expires_at: s.expires_at,
        user: user_data(s.user),
        recovery_codes: s.recovery_codes,
    })
    .into_response();
    set_cookie(&mut res, ADMIN_COOKIE_NAME, &s.session_token, true, max_age);
    set_cookie(&mut res, CSRF_COOKIE, &s.csrf_token, false, max_age);
    Ok(res)
}

#[utoipa::path(
    post, path = "/api/v1/auth/admin/logout", tag = "auth-admin",
    responses(
        (status = 204, description = "Sesi dicabut; cookie dihapus"),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError),
        (status = 403, description = "CSRF_INVALID", body = dto::ApiError)
    )
)]
pub async fn logout(State(state): State<AppState>, auth: AuthAdmin) -> Result<Response, AppError> {
    state.auth.admin_logout(&auth.0).await?;
    let mut res = StatusCode::NO_CONTENT.into_response();
    set_cookie(&mut res, ADMIN_COOKIE_NAME, "", true, 0);
    set_cookie(&mut res, CSRF_COOKIE, "", false, 0);
    Ok(res)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReauthBody {
    pub password: String,
}

impl Validate for ReauthBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        if self.password.is_empty() || self.password.len() > 512 {
            vec![("password", "INVALID_LENGTH")]
        } else {
            vec![]
        }
    }
}

#[utoipa::path(
    post, path = "/api/v1/auth/admin/reauth", tag = "auth-admin",
    request_body = ReauthBody,
    responses(
        (status = 204, description = "Jendela aksi sensitif dibuka"),
        (status = 401, description = "UNAUTHENTICATED", body = dto::ApiError),
        (status = 403, description = "CSRF_INVALID", body = dto::ApiError)
    )
)]
pub async fn reauth(
    State(state): State<AppState>,
    auth: AuthAdmin,
    ValidatedJson(body): ValidatedJson<ReauthBody>,
) -> Result<impl IntoResponse, AppError> {
    state.auth.admin_reauth(&auth.0, body.password).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SettingBody {
    /// Nilai JSON sesuai skema key (angka, boolean, enum, daftar).
    pub value: serde_json::Value,
}

impl Validate for SettingBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        vec![]
    }
}

#[utoipa::path(
    put, path = "/api/v1/admin/settings/{key}", tag = "admin",
    params(("key" = String, Path, description = "Key setting")),
    request_body = SettingBody,
    responses(
        (status = 200, description = "Setting diubah", body = Envelope<SettingValue>),
        (status = 400, description = "VALIDATION_ERROR (di luar rentang)", body = dto::ApiError),
        (status = 401, description = "UNAUTHENTICATED (termasuk butuh re-auth)", body = dto::ApiError),
        (status = 403, description = "FORBIDDEN_ROLE atau CSRF_INVALID", body = dto::ApiError),
        (status = 404, description = "NOT_FOUND (key tidak dikenal)", body = dto::ApiError)
    )
)]
pub async fn put_setting(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(key): Path<String>,
    ValidatedJson(body): ValidatedJson<SettingBody>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::SettingsWrite)?;
    state.auth.require_reauth(&auth.0).await?;
    state
        .settings
        .update(&key, body.value.clone(), auth.0.user_id)
        .await
        .map_err(|e| match e {
            db::settings::SettingsError::Validation(
                domain::settings_schema::SettingError::UnknownKey,
            ) => AppError::not_found(),
            db::settings::SettingsError::NotFound => AppError::not_found(),
            db::settings::SettingsError::Validation(v) => {
                let issue = match v {
                    domain::settings_schema::SettingError::OutOfRange => "OUT_OF_RANGE",
                    _ => "WRONG_TYPE",
                };
                AppError::validation("value", issue)
            }
            db::settings::SettingsError::Internal(e) => AppError::internal(e),
        })?;
    Ok(ok(SettingValue {
        key,
        value: body.value,
    }))
}
