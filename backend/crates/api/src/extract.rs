//! Extractor: `ValidatedJson` (JSON ketat), `Page` (paginasi), `IdempotencyKey`.

use crate::error::{AppError, ErrorKind};
use crate::state::AppState;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::request::Parts;
use serde::de::DeserializeOwned;
use services::auth::ClientCtx;
use services::tokens::{app_pkg_audience, Audience};

/// Pemeriksaan semantik setelah deserialisasi (panjang, rentang). Mengembalikan daftar `(field, issue)`.
pub trait Validate {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)>;
}

/// JSON ketat: tipe harus memakai `deny_unknown_fields`. Galat -> `400 VALIDATION_ERROR` dengan `details`.
pub struct ValidatedJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let mut value = match axum::Json::<T>::from_request(req, state).await {
            Ok(axum::Json(v)) => v,
            Err(rej) => return Err(map_rejection(rej)),
        };
        let problems = value.validate();
        if problems.is_empty() {
            return Ok(Self(value));
        }
        let mut err = AppError::new(ErrorKind::VALIDATION_ERROR);
        for (field, issue) in problems {
            err = err.with_detail(field, issue);
        }
        Err(err)
    }
}

fn map_rejection(rej: JsonRejection) -> AppError {
    let text = rej.body_text();
    // Batas ukuran dari lapisan body-limit muncul sebagai kegagalan membaca body.
    if rej.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE || text.contains("length limit") {
        return AppError::validation("body", "BODY_TOO_LARGE");
    }
    if let Some(field) = unknown_field(&text) {
        return AppError::validation(&field, "UNKNOWN_FIELD");
    }
    let issue = match rej {
        JsonRejection::MissingJsonContentType(_) => "CONTENT_TYPE_JSON_REQUIRED",
        JsonRejection::JsonSyntaxError(_) => "INVALID_JSON",
        _ => "INVALID_BODY",
    };
    AppError::validation("body", issue)
}

/// serde: "unknown field `is_admin`, expected ..."
fn unknown_field(text: &str) -> Option<String> {
    let rest = text.split("unknown field `").nth(1)?;
    Some(rest.split('`').next()?.to_owned())
}

pub const DEFAULT_LIMIT: u32 = 20;
pub const MAX_LIMIT: u32 = 50;

/// Paginasi keyset: `?limit=20&cursor=<buram>`; `limit` > 50 ditolak `MAX_50`.
#[derive(Debug, Clone)]
pub struct Page {
    pub limit: u32,
    pub cursor: Option<String>,
}

impl<S: Send + Sync> FromRequestParts<S> for Page {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        let mut limit = DEFAULT_LIMIT;
        let mut cursor = None;
        for (k, v) in query_pairs(parts.uri.query().unwrap_or("")) {
            match k.as_str() {
                "limit" => {
                    let n: u32 = v
                        .parse()
                        .map_err(|_| AppError::validation("limit", "INVALID_INTEGER"))?;
                    if n < 1 {
                        return Err(AppError::validation("limit", "MIN_1"));
                    }
                    if n > MAX_LIMIT {
                        return Err(AppError::validation("limit", "MAX_50"));
                    }
                    limit = n;
                }
                "cursor" if !v.is_empty() => cursor = Some(v),
                _ => {}
            }
        }
        Ok(Self { limit, cursor })
    }
}

pub fn query_pairs(q: &str) -> impl Iterator<Item = (String, String)> + '_ {
    q.split('&').filter(|p| !p.is_empty()).map(|p| {
        let (k, v) = p.split_once('=').unwrap_or((p, ""));
        (k.to_owned(), v.to_owned())
    })
}

/// Header `Idempotency-Key`: wajib, UUID.
#[derive(Debug, Clone, Copy)]
pub struct IdempotencyKey(pub uuid::Uuid);

impl<S: Send + Sync> FromRequestParts<S> for IdempotencyKey {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        let raw = parts
            .headers
            .get("idempotency-key")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::validation("Idempotency-Key", "REQUIRED"))?;
        uuid::Uuid::parse_str(raw)
            .map(Self)
            .map_err(|_| AppError::validation("Idempotency-Key", "INVALID_UUID"))
    }
}

/// Buang karakter kontrol (kecuali spasi biasa) dan pangkas; FRD SEC-30.
pub fn sanitize_text(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Header klien (`X-App-Id`, `X-Device-Id`, `X-App-Version`) dan IP, belum diperiksa audience-nya.
#[derive(Debug, Clone)]
pub struct ClientMeta {
    pub ip: String,
    app_pkg: Option<String>,
    device_id: Option<String>,
    app_version: Option<String>,
}

impl FromRequestParts<AppState> for ClientMeta {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = |name: &str| {
            parts
                .headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        };
        Ok(Self {
            ip: crate::middleware::misc::ip_from(state, &parts.headers, &parts.extensions),
            app_pkg: header("x-app-id"),
            device_id: header("x-device-id"),
            app_version: header("x-app-version"),
        })
    }
}

impl ClientMeta {
    pub fn device_id(&self) -> Option<&str> {
        self.device_id.as_deref()
    }

    /// Seperti `into_ctx` untuk grup yang menerima beberapa audience (penjual: APK atau web); mengembalikan audience terpilih.
    pub fn into_ctx_for(self, allowed: &[Audience]) -> Result<(ClientCtx, Audience), AppError> {
        let aud = self
            .app_pkg
            .as_deref()
            .and_then(app_pkg_audience)
            .filter(|a| allowed.contains(a))
            .or_else(|| allowed.first().copied().filter(|_| self.app_pkg.is_none()))
            .ok_or_else(|| AppError::new(ErrorKind::AUDIENCE_MISMATCH))?;
        let ctx = self.into_ctx(aud)?;
        Ok((ctx, aud))
    }

    /// Konteks untuk grup `/auth/<role>/*`: `X-App-Id` harus berpasangan dengan audience grup itu.
    pub fn into_ctx(self, expected: Audience) -> Result<ClientCtx, AppError> {
        let app_pkg = self
            .app_pkg
            .ok_or_else(|| AppError::validation("X-App-Id", "REQUIRED"))?;
        let device_id = self
            .device_id
            .ok_or_else(|| AppError::validation("X-Device-Id", "REQUIRED"))?;
        if device_id.len() > 128 {
            return Err(AppError::validation("X-Device-Id", "MAX_128"));
        }
        if app_pkg_audience(&app_pkg) != Some(expected) {
            return Err(AppError::new(ErrorKind::AUDIENCE_MISMATCH));
        }
        Ok(ClientCtx {
            ip: self.ip,
            device_id,
            app_pkg,
            app_version: self.app_version,
        })
    }
}

/// Pemanggil terautentikasi (access token sah, `app_pkg` = `X-App-Id`, belum dicabut). Role/audience
/// diperiksa pemanggil lewat `require_audience`; extractor per role (`AuthBuyer`, ...) dibangun di atasnya.
#[derive(Debug, Clone)]
pub struct Authenticated(pub services::tokens::Claims);

impl FromRequestParts<AppState> for Authenticated {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let text = |name: &str| {
            parts
                .headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
        };
        let token = text("authorization")
            .and_then(|v| v.strip_prefix("Bearer "))
            .filter(|t| !t.is_empty())
            .ok_or_else(AppError::unauthenticated)?;
        let app_pkg = text("x-app-id")
            .filter(|v| !v.is_empty())
            .ok_or_else(AppError::unauthenticated)?;
        let claims = state.auth.authenticate(token, app_pkg).await?;
        Ok(Self(claims))
    }
}

impl Authenticated {
    /// Token dari aplikasi lain (`aud` berbeda) -> `403 AUDIENCE_MISMATCH`.
    pub fn require_audience(&self, expected: Audience) -> Result<(), AppError> {
        if self.0.aud == expected.as_str() {
            Ok(())
        } else {
            Err(AppError::new(ErrorKind::AUDIENCE_MISMATCH))
        }
    }

    /// Salah satu audience yang diizinkan, selain itu `403 AUDIENCE_MISMATCH`.
    pub fn require_one_of(&self, allowed: &[Audience]) -> Result<(), AppError> {
        if allowed.iter().any(|a| a.as_str() == self.0.aud) {
            Ok(())
        } else {
            Err(AppError::new(ErrorKind::AUDIENCE_MISMATCH))
        }
    }

    pub fn user_id(&self) -> uuid::Uuid {
        uuid::Uuid::parse_str(&self.0.sub).unwrap_or_default()
    }
}

/// Pembeli/penjual terautentikasi dengan nomor WhatsApp terverifikasi (guard pembuatan order, SEC-20).
#[derive(Debug, Clone)]
pub struct VerifiedPhone(pub Authenticated);

impl FromRequestParts<AppState> for VerifiedPhone {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth = Authenticated::from_request_parts(parts, state).await?;
        state.auth.require_verified_phone(auth.user_id()).await?;
        Ok(Self(auth))
    }
}

const ADMIN_COOKIE: &str = "ddk_admin";
pub const CSRF_COOKIE: &str = "ddk_csrf";
pub const ADMIN_COOKIE_NAME: &str = ADMIN_COOKIE;

fn cookie_value<'a>(parts: &'a Parts, name: &str) -> Option<&'a str> {
    parts
        .headers
        .get_all(axum::http::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
        .filter(|v| !v.is_empty())
}

/// Admin terautentikasi lewat cookie sesi `HttpOnly`. Metode yang mengubah state wajib membawa
/// `X-CSRF-Token` yang cocok (`403 CSRF_INVALID`). Izin diperiksa pemanggil lewat `require`.
#[derive(Debug, Clone)]
pub struct AuthAdmin(pub services::auth::AdminCtx);

impl FromRequestParts<AppState> for AuthAdmin {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Some(token) = cookie_value(parts, ADMIN_COOKIE) else {
            // Token Bearer yang sah milik aplikasi lain -> 403; tanpa kredensial atau token rusak -> 401.
            if parts
                .headers
                .contains_key(axum::http::header::AUTHORIZATION)
            {
                Authenticated::from_request_parts(parts, state).await?;
                return Err(AppError::new(ErrorKind::AUDIENCE_MISMATCH));
            }
            return Err(AppError::unauthenticated());
        };
        // Defense in depth (L4): header klien harus identitas web admin.
        let app = parts.headers.get("x-app-id").and_then(|v| v.to_str().ok());
        if app != Some("web-admin") {
            return Err(AppError::unauthenticated());
        }
        let ctx = state.auth.admin_authenticate(token).await?;
        let safe = matches!(
            parts.method,
            axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS
        );
        if !safe {
            use subtle::ConstantTimeEq;
            let sent = parts
                .headers
                .get("x-csrf-token")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if !bool::from(sent.as_bytes().ct_eq(ctx.csrf_token.as_bytes())) {
                return Err(AppError::new(ErrorKind::CSRF_INVALID));
            }
        }
        Ok(Self(ctx))
    }
}

impl AuthAdmin {
    /// Izin menurut matriks FRD §2.2; peran tidak cukup -> `403 FORBIDDEN_ROLE`.
    pub fn require(&self, perm: domain::permissions::Permission) -> Result<(), AppError> {
        if self.0.can(perm) {
            Ok(())
        } else {
            Err(AppError::new(ErrorKind::FORBIDDEN_ROLE).with_message("Anda tidak memiliki akses."))
        }
    }
}

/// Pemanggil `GET /me`: token Bearer (pembeli/penjual) atau cookie sesi admin.
#[derive(Debug, Clone)]
pub enum AnyAuth {
    Token(Authenticated),
    Admin(AuthAdmin),
}

impl FromRequestParts<AppState> for AnyAuth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if parts
            .headers
            .contains_key(axum::http::header::AUTHORIZATION)
        {
            Ok(Self::Token(
                Authenticated::from_request_parts(parts, state).await?,
            ))
        } else {
            Ok(Self::Admin(
                AuthAdmin::from_request_parts(parts, state).await?,
            ))
        }
    }
}

/// Pembeli terautentikasi: token `aud=daridanke-buyer`, `role=BUYER` (L3, L4, L6). Token aplikasi lain -> `403 AUDIENCE_MISMATCH`.
#[derive(Debug, Clone)]
pub struct AuthBuyer(pub services::tokens::Claims);

impl FromRequestParts<AppState> for AuthBuyer {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let a = Authenticated::from_request_parts(parts, state).await?;
        a.require_one_of(&[Audience::Buyer])?;
        if a.0.role != "BUYER" {
            return Err(AppError::new(ErrorKind::AUDIENCE_MISMATCH));
        }
        // PRV-01: versi ToS/Privasi yang disetujui harus yang terkini.
        if consent_status(state, a.user_id()).await?.required() {
            return Err(AppError::new(ErrorKind::CONSENT_REQUIRED));
        }
        Ok(Self(a.0))
    }
}

impl AuthBuyer {
    pub fn user_id(&self) -> uuid::Uuid {
        uuid::Uuid::parse_str(&self.0.sub).unwrap_or_default()
    }
}

/// Penjual terautentikasi: `aud` APK atau web penjual, `role=SELLER`.
#[derive(Debug, Clone)]
pub struct AuthSeller(pub services::tokens::Claims);

impl FromRequestParts<AppState> for AuthSeller {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let a = Authenticated::from_request_parts(parts, state).await?;
        a.require_one_of(&[Audience::Seller, Audience::SellerWeb])?;
        if a.0.role != "SELLER" {
            return Err(AppError::new(ErrorKind::AUDIENCE_MISMATCH));
        }
        Ok(Self(a.0))
    }
}

impl AuthSeller {
    pub fn user_id(&self) -> uuid::Uuid {
        uuid::Uuid::parse_str(&self.0.sub).unwrap_or_default()
    }
}

/// Versi terkini dan yang disetujui pengguna (PRV-01).
#[derive(Debug, Clone)]
pub struct ConsentStatus {
    pub tos_current: String,
    pub tos_accepted: String,
    pub privacy_current: String,
    pub privacy_accepted: String,
}

impl ConsentStatus {
    pub fn required(&self) -> bool {
        self.tos_current != self.tos_accepted || self.privacy_current != self.privacy_accepted
    }
}

pub async fn consent_status(
    state: &AppState,
    user_id: uuid::Uuid,
) -> Result<ConsentStatus, AppError> {
    let current = |key: &'static str| async move {
        state
            .settings
            .get(key)
            .await
            .map_err(AppError::internal)
            .map(|v| {
                v.as_str()
                    .unwrap_or(db::privacy::BASELINE_VERSION)
                    .to_owned()
            })
    };
    let (tos_current, privacy_current) = (
        current("tos_version").await?,
        current("privacy_version").await?,
    );
    let mut conn = state.pool.acquire().await.map_err(AppError::internal)?;
    let (tos_accepted, privacy_accepted) = db::privacy::accepted_versions(&mut conn, user_id)
        .await
        .map_err(AppError::internal)?;
    Ok(ConsentStatus {
        tos_current,
        tos_accepted,
        privacy_current,
        privacy_accepted,
    })
}
