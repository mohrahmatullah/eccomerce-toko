//! Extractor: `ValidatedJson` (JSON ketat), `Page` (paginasi), `IdempotencyKey`.

use crate::error::{AppError, ErrorKind};
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::request::Parts;
use serde::de::DeserializeOwned;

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
