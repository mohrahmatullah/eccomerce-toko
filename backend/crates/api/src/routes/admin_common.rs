//! Bantu bersama rute admin-console: audit, alasan wajib, parameter query, respons CSV.

use super::seller_store::db_err;
use crate::error::AppError;
use crate::extract::{sanitize_text, AuthAdmin, ClientMeta};
use axum::http::{header, HeaderValue};
use axum::response::{IntoResponse, Response};
use db::admin_audit::{self, Entry};
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::HashMap;

/// Alasan wajib 1-1000 karakter (setelah dibersihkan); kosong/terlalu panjang -> `400 VALIDATION_ERROR`.
pub fn required_reason(raw: Option<&str>) -> Result<String, AppError> {
    let r = raw.map(sanitize_text).unwrap_or_default();
    if r.is_empty() || r.chars().count() > 1000 {
        return Err(AppError::validation("reason", "REQUIRED"));
    }
    Ok(r)
}

/// Tulis satu baris `admin_audit_logs` dalam transaksi aksi.
#[allow(clippy::too_many_arguments)]
pub async fn audit(
    conn: &mut PgConnection,
    auth: &AuthAdmin,
    meta: &ClientMeta,
    action: &str,
    target_type: &str,
    target_id: &str,
    before: Option<Value>,
    after: Option<Value>,
    reason: Option<&str>,
) -> Result<(), AppError> {
    admin_audit::insert(
        conn,
        Entry {
            admin_id: auth.0.user_id,
            action,
            target_type,
            target_id,
            before,
            after,
            reason,
            ip: Some(&meta.ip),
        },
    )
    .await
    .map_err(db_err)
}

pub type Params = HashMap<String, String>;

/// `limit` 1-100 (default 25).
pub fn limit_of(q: &Params) -> Result<i64, AppError> {
    match q.get("limit") {
        None => Ok(25),
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| (1..=100).contains(n))
            .ok_or_else(|| AppError::validation("limit", "INVALID")),
    }
}

/// RFC 3339 opsional pada parameter `name`.
pub fn time_param(
    q: &Params,
    name: &str,
) -> Result<Option<chrono::DateTime<chrono::Utc>>, AppError> {
    match q.get(name).map(String::as_str) {
        None | Some("") => Ok(None),
        Some(s) => chrono::DateTime::parse_from_rfc3339(s)
            .map(|d| Some(d.with_timezone(&chrono::Utc)))
            .map_err(|_| AppError::validation(name, "INVALID")),
    }
}

/// Pola `ILIKE` literal dari teks bebas (karakter khusus LIKE di-escape).
pub fn like_pattern(raw: &str) -> Option<String> {
    let t = sanitize_text(raw);
    (!t.is_empty()).then(|| {
        format!(
            "%{}%",
            t.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        )
    })
}

pub fn csv_response(body: String, filename: &str) -> Response {
    let mut res = body.into_response();
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}
