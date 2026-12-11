//! buyer-profile-reviews-privacy: persetujuan berversi (PRV-01) dan ekspor data pribadi (PRV-02).
//! Untuk pembeli dan penjual; hanya data milik pemanggil. `/me/consents` selalu dapat diakses agar pengguna
//! dengan versi kedaluwarsa bisa menyetujui.

use super::ok;
use super::order_common::now;
use super::seller_store::db_err;
use crate::error::{AppError, ErrorKind};
use crate::extract::{consent_status, Authenticated, ClientMeta, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::Deserialize;
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

/// Penjual dan pembeli saja; admin memakai jalur lain.
fn person(auth: &Authenticated) -> Result<Uuid, AppError> {
    if !matches!(auth.0.role.as_str(), "BUYER" | "SELLER") {
        return Err(AppError::new(ErrorKind::FORBIDDEN_ROLE));
    }
    Ok(auth.user_id())
}

fn consent_json(s: &crate::extract::ConsentStatus) -> Value {
    json!({
        "required": s.required(),
        "tos": { "current": s.tos_current, "accepted": s.tos_accepted },
        "privacy": { "current": s.privacy_current, "accepted": s.privacy_accepted },
    })
}

#[utoipa::path(get, path = "/api/v1/me/consents", tag = "buyer-profile-reviews-privacy",
    responses((status = 200, description = "Versi terkini dan yang disetujui; required=true bila ada yang kedaluwarsa"), (status = 401, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn get_consents(
    State(state): State<AppState>,
    auth: Authenticated,
) -> Result<impl IntoResponse, AppError> {
    let uid = person(&auth)?;
    Ok(ok(consent_json(&consent_status(&state, uid).await?)))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConsentBody {
    /// `TOS` atau `PRIVACY`.
    pub kind: String,
    /// Harus sama dengan versi terkini.
    pub version: String,
}

impl Validate for ConsentBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        let mut p = vec![];
        if !matches!(self.kind.as_str(), "TOS" | "PRIVACY") {
            p.push(("kind", "INVALID"));
        }
        if self.version.is_empty() || self.version.len() > 20 {
            p.push(("version", "INVALID"));
        }
        p
    }
}

#[utoipa::path(post, path = "/api/v1/me/consents", tag = "buyer-profile-reviews-privacy", request_body = ConsentBody,
    responses((status = 200, description = "Persetujuan tercatat"), (status = 400, description = "VALIDATION_ERROR: versi bukan yang terkini", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn post_consent(
    State(state): State<AppState>,
    auth: Authenticated,
    meta: ClientMeta,
    ValidatedJson(b): ValidatedJson<ConsentBody>,
) -> Result<impl IntoResponse, AppError> {
    let uid = person(&auth)?;
    let current = consent_status(&state, uid).await?;
    let want = if b.kind == "TOS" {
        &current.tos_current
    } else {
        &current.privacy_current
    };
    if &b.version != want {
        return Err(AppError::validation("version", "NOT_CURRENT"));
    }
    // IP tidak dapat ditentukan (tanpa proxy tepercaya) -> NULL, bukan menolak persetujuan.
    let ip = meta
        .ip
        .parse::<std::net::IpAddr>()
        .ok()
        .map(|i| i.to_string());
    db::privacy::record_consent(&state.pool, uid, &b.kind, &b.version, ip.as_deref())
        .await
        .map_err(db_err)?;
    Ok(ok(consent_json(&consent_status(&state, uid).await?)))
}

#[utoipa::path(post, path = "/api/v1/me/export", tag = "buyer-profile-reviews-privacy",
    responses((status = 202, description = "Permintaan ekspor diterima (PENDING)"), (status = 429, description = "RATE_LIMITED: dalam export_cooldown_hours", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn request_export(
    State(state): State<AppState>,
    auth: Authenticated,
) -> Result<impl IntoResponse, AppError> {
    let uid = person(&auth)?;
    let cooldown_h = state
        .settings
        .get("export_cooldown_hours")
        .await
        .map_err(AppError::internal)?
        .as_i64()
        .ok_or_else(|| AppError::internal("export_cooldown_hours bukan angka"))?;
    let at = now(&state);
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    // Serialisasi per pengguna: dua permintaan serentak tidak lolos cooldown bersamaan.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))")
        .bind(uid)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    let last: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT max(created_at) FROM user_exports WHERE user_id = $1")
            .bind(uid)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
    if let Some(last) = last {
        let until = last + chrono::Duration::hours(cooldown_h);
        if until > at {
            return Err(AppError::new(ErrorKind::RATE_LIMITED)
                .retry_after((until - at).num_seconds().max(1) as u64));
        }
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO user_exports (id, user_id, created_at) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(uid)
        .bind(at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    sqlx::query(
        "INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) VALUES (gen_random_uuid(), 'EXPORT_USER_DATA', $1, $2, $3) \
         ON CONFLICT (dedupe_key) DO NOTHING",
    )
    .bind(at)
    .bind(json!({ "export_id": id, "user_id": uid }))
    .bind(format!("EXPORT_USER_DATA:{id}"))
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok((
        StatusCode::ACCEPTED,
        ok(json!({ "id": id, "status": "PENDING" })),
    ))
}

#[utoipa::path(get, path = "/api/v1/me/export/{id}", tag = "buyer-profile-reviews-privacy",
    params(("id" = Uuid, Path, description = "ID ekspor milik sendiri")),
    responses((status = 200, description = "Status; READY menyertakan download_url berumur <= 60 detik"),
              (status = 404, body = dto::ApiError), (status = 410, description = "EXPORT_EXPIRED", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn get_export(
    State(state): State<AppState>,
    auth: Authenticated,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let uid = person(&auth)?;
    let row: Option<(
        String,
        Option<String>,
        Option<chrono::DateTime<chrono::Utc>>,
    )> = sqlx::query_as(
        "SELECT status, object_key, expires_at FROM user_exports WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(uid)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    let (status, key, expires) = row.ok_or_else(AppError::not_found)?;
    if status != "READY" {
        return Ok(ok(json!({ "id": id, "status": status })));
    }
    let (key, expires) = key
        .zip(expires)
        .ok_or_else(|| AppError::internal("ekspor READY tanpa berkas"))?;
    if expires <= now(&state) {
        return Err(AppError::new(ErrorKind::EXPORT_EXPIRED));
    }
    let s3 = &state
        .media
        .as_ref()
        .ok_or_else(|| AppError::new(ErrorKind::SERVICE_UNAVAILABLE))?
        .s3;
    let url = s3.presign_get(&key, 60, chrono::Utc::now());
    Ok(ok(
        json!({ "id": id, "status": "READY", "expires_at": expires, "download_url": url }),
    ))
}
