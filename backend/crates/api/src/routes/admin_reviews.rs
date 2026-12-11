//! buyer-profile-reviews-privacy: moderasi ulasan oleh admin (`ModerateReviews`: SUPER_ADMIN, OPS_ADMIN).
//! Setiap perubahan menulis `admin_audit_logs` dalam transaksi yang sama dengan agregat rating toko.

use super::order_common::{cursor_decode, cursor_encode};
use super::seller_store::{db_err, invalidate};
use super::{ok, ok_page};
use crate::error::AppError;
use crate::extract::{sanitize_text, AuthAdmin, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use domain::permissions::Permission;
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewHideBody {
    /// Alasan opsional, maksimal 300 karakter.
    pub reason: Option<String>,
}

impl Validate for ReviewHideBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        if let Some(r) = &self.reason {
            let r = sanitize_text(r);
            if r.chars().count() > 300 {
                return vec![("reason", "MAX_300")];
            }
            self.reason = Some(r).filter(|r| !r.is_empty());
        }
        vec![]
    }
}

#[utoipa::path(get, path = "/api/v1/admin/reviews", tag = "buyer-profile-reviews-privacy",
    params(("store_id" = Option<Uuid>, Query, description = "filter toko"), ("hidden" = Option<bool>, Query, description = "filter tersembunyi"),
           ("limit" = Option<u32>, Query, description = "1-50"), ("cursor" = Option<String>, Query, description = "kursor buram")),
    responses((status = 200, description = "Daftar ulasan, terbaru dulu"), (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthAdmin,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ModerateReviews)?;
    let q: std::collections::HashMap<String, String> =
        crate::extract::query_pairs(uri.query().unwrap_or("")).collect();
    let store_id = match q.get("store_id").filter(|s| !s.is_empty()) {
        None => None,
        Some(s) => {
            Some(Uuid::parse_str(s).map_err(|_| AppError::validation("store_id", "INVALID"))?)
        }
    };
    let hidden = match q.get("hidden").map(String::as_str) {
        None | Some("") => None,
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => return Err(AppError::validation("hidden", "INVALID")),
    };
    let limit: i64 = match q.get("limit") {
        None => 20,
        Some(v) => v
            .parse()
            .ok()
            .filter(|n| (1..=50).contains(n))
            .ok_or_else(|| AppError::validation("limit", "INVALID"))?,
    };
    let after = cursor_decode(q.get("cursor").map(String::as_str))?;
    let rows = sqlx::query(
        "SELECT r.id, r.store_id, s.name AS store_name, r.order_id, u.full_name AS buyer_name, r.rating, r.comment, \
                r.is_hidden, r.hidden_reason, r.created_at \
         FROM reviews r JOIN stores s ON s.id = r.store_id JOIN users u ON u.id = r.buyer_id \
         WHERE ($1::uuid IS NULL OR r.store_id = $1) AND ($2::bool IS NULL OR r.is_hidden = $2) \
           AND ($3::timestamptz IS NULL OR (r.created_at, r.id) < ($3, $4::uuid)) \
         ORDER BY r.created_at DESC, r.id DESC LIMIT $5",
    )
    .bind(store_id)
    .bind(hidden)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let mut next = None;
    let mut items = vec![];
    for r in rows.iter().take(limit as usize) {
        items.push(json!({
            "id": r.get::<Uuid, _>("id"), "store_id": r.get::<Uuid, _>("store_id"),
            "store_name": r.get::<String, _>("store_name"), "order_id": r.get::<Uuid, _>("order_id"),
            "buyer_name": r.get::<String, _>("buyer_name"), "rating": r.get::<i16, _>("rating"),
            "comment": r.get::<Option<String>, _>("comment"), "is_hidden": r.get::<bool, _>("is_hidden"),
            "hidden_reason": r.get::<Option<String>, _>("hidden_reason"),
            "created_at": r.get::<DateTime<Utc>, _>("created_at"),
        }));
    }
    if rows.len() as i64 > limit {
        if let Some(last) = rows.get(limit as usize - 1) {
            next = Some(cursor_encode(last.get("created_at"), last.get("id")));
        }
    }
    Ok(ok_page(items, next))
}

async fn set_hidden(
    state: &AppState,
    auth: &AuthAdmin,
    id: Uuid,
    hidden: bool,
    reason: Option<&str>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ModerateReviews)?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let (store_id, changed) = db::reviews::set_hidden(&mut tx, id, hidden, reason)
        .await
        .map_err(db_err)?
        .ok_or_else(AppError::not_found)?;
    if changed {
        sqlx::query(
            "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason) \
             VALUES ($1, $2, 'REVIEW', $3, $4, $5, $6)",
        )
        .bind(auth.0.user_id)
        .bind(if hidden { "REVIEW_HIDE" } else { "REVIEW_UNHIDE" })
        .bind(id.to_string())
        .bind(json!({ "is_hidden": !hidden }))
        .bind(json!({ "is_hidden": hidden, "store_id": store_id }))
        .bind(reason)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    }
    tx.commit().await.map_err(db_err)?;
    if changed {
        invalidate(state, store_id).await;
    }
    Ok(ok(json!({ "id": id, "is_hidden": hidden })))
}

#[utoipa::path(post, path = "/api/v1/admin/reviews/{id}/hide", tag = "buyer-profile-reviews-privacy", request_body = ReviewHideBody,
    params(("id" = Uuid, Path, description = "ID ulasan")),
    responses((status = 200, description = "Ulasan tersembunyi; agregat toko dihitung ulang (idempoten)"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn hide(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    body: Result<ValidatedJson<ReviewHideBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ModerateReviews)?;
    let ValidatedJson(b) = body?;
    set_hidden(&state, &auth, id, true, b.reason.as_deref()).await
}

#[utoipa::path(post, path = "/api/v1/admin/reviews/{id}/unhide", tag = "buyer-profile-reviews-privacy",
    params(("id" = Uuid, Path, description = "ID ulasan")),
    responses((status = 200, description = "Ulasan tampil kembali; agregat dihitung ulang"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn unhide(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    set_hidden(&state, &auth, id, false, None).await
}
