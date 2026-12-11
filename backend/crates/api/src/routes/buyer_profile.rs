//! buyer-profile-reviews-privacy: profil pembeli (BUY-PRF) dan ulasan terverifikasi (BUY-RVW-01).
//! Preferensi WA dan token FCM memakai endpoint notifikasi yang sudah ada.

use super::dispute_common::forbid;
use super::ok;
use super::seller_store::{db_err, invalidate};
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthBuyer, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use db::reviews::{self, ReviewError, ReviewErrorOrDb};
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProfileBody {
    /// 2-60 karakter, tanpa karakter kontrol.
    pub full_name: String,
}

impl Validate for ProfileBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let name = self.full_name.trim().to_owned();
        let n = name.chars().count();
        if name.chars().any(char::is_control) {
            return vec![("full_name", "INVALID_CHARACTERS")];
        }
        if n < 2 {
            return vec![("full_name", "MIN_2")];
        }
        if n > 60 {
            return vec![("full_name", "MAX_60")];
        }
        self.full_name = name;
        vec![]
    }
}

#[utoipa::path(get, path = "/api/v1/buyer/profile", tag = "buyer-profile-reviews-privacy",
    responses((status = 200, description = "Profil milik sendiri: full_name, phone, wa_notify"), (status = 403, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn get_profile(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let r = sqlx::query(
        "SELECT u.full_name, u.phone_e164, COALESCE(bp.wa_notify, false) AS wa_notify \
         FROM users u LEFT JOIN buyer_profiles bp ON bp.user_id = u.id WHERE u.id = $1",
    )
    .bind(a.user_id())
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    Ok(ok(json!({
        "full_name": r.get::<String, _>("full_name"),
        "phone": r.get::<String, _>("phone_e164"),
        "wa_notify": r.get::<bool, _>("wa_notify"),
    })))
}

#[utoipa::path(put, path = "/api/v1/buyer/profile", tag = "buyer-profile-reviews-privacy", request_body = ProfileBody,
    responses((status = 200, description = "Nama tersimpan"), (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn put_profile(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    body: Result<ValidatedJson<ProfileBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let ValidatedJson(b) = body?;
    sqlx::query("UPDATE users SET full_name = $2 WHERE id = $1")
        .bind(a.user_id())
        .bind(&b.full_name)
        .execute(&state.pool)
        .await
        .map_err(db_err)?;
    Ok(ok(json!({ "full_name": b.full_name })))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewBody {
    /// 1-5.
    pub rating: i64,
    /// Opsional, maksimal 500 karakter; tag HTML dan karakter kontrol dibuang.
    pub comment: Option<String>,
}

/// Buang tag HTML (`<...>`), sisa `<`/`>` dan karakter kontrol, lalu pangkas.
fn clean_comment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for c in raw.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            '>' => {}
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    sanitize_text(&out)
}

impl Validate for ReviewBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut problems = vec![];
        if !(1..=5).contains(&self.rating) {
            problems.push(("rating", "OUT_OF_RANGE"));
        }
        if let Some(c) = &self.comment {
            if c.chars().count() > 500 {
                problems.push(("comment", "MAX_500"));
            } else {
                self.comment = Some(clean_comment(c));
            }
        }
        problems
    }
}

#[utoipa::path(post, path = "/api/v1/buyer/orders/{id}/review", tag = "buyer-profile-reviews-privacy", request_body = ReviewBody,
    params(("id" = Uuid, Path, description = "ID pesanan milik pembeli")),
    responses((status = 201, description = "Ulasan tersimpan; rating toko dihitung ulang"),
              (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError),
              (status = 409, description = "INVALID_STATE_TRANSITION atau ALREADY_EXISTS", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn post_review(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(order_id): Path<Uuid>,
    body: Result<ValidatedJson<ReviewBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let ValidatedJson(b) = body?;
    let comment = b.comment.as_deref().filter(|c| !c.is_empty());
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let res = reviews::create(&mut tx, a.user_id(), order_id, b.rating as i16, comment).await;
    let (id, store_id) = match res {
        Ok(v) => v,
        Err(ReviewErrorOrDb::Review(ReviewError::NotFound)) => return Err(AppError::not_found()),
        Err(ReviewErrorOrDb::Review(ReviewError::NotReviewable)) => {
            return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION)
                .with_message("Pesanan belum dapat diulas."))
        }
        Err(ReviewErrorOrDb::Review(ReviewError::AlreadyExists)) => {
            return Err(AppError::new(ErrorKind::ALREADY_EXISTS))
        }
        Err(ReviewErrorOrDb::Db(e)) => return Err(db_err(e)),
    };
    tx.commit().await.map_err(db_err)?;
    invalidate(&state, store_id).await;
    Ok((
        StatusCode::CREATED,
        ok(json!({ "id": id, "order_id": order_id, "rating": b.rating, "comment": comment })),
    ))
}

#[cfg(test)]
mod tests {
    use super::clean_comment;

    #[test]
    fn strips_tags_stray_brackets_and_control_chars() {
        assert_eq!(
            clean_comment("<script>alert(1)</script>Mantap\u{7}!"),
            "alert(1)Mantap!"
        );
        assert_eq!(clean_comment("a > b <i"), "a  b");
        assert_eq!(clean_comment("  halo  "), "halo");
    }
}
