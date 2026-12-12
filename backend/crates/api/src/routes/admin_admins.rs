//! admin-console ADM-ACC-01: kelola akun admin (SUPER_ADMIN saja). Semua mutasi butuh jendela re-auth,
//! ditulis ke `admin_audit_logs`, dan tidak pernah menjadikan sistem tanpa SUPER_ADMIN aktif.
//! Nonaktif = status `SUSPENDED` (akun tidak dapat login; sesi mati seketika karena `admin_authenticate`
//! mensyaratkan `ACTIVE`).

use super::admin_common::audit;
use super::buyer_cart::parse;
use super::seller_store::db_err;
use super::{ok, ok_page};
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthAdmin, ClientMeta};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use domain::permissions::{AdminRole, Permission};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, Row};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateAdminBody {
    pub email: String,
    pub full_name: String,
    /// `SUPER_ADMIN|OPS_ADMIN|DISPUTE_MEDIATOR|SUPPORT_VIEWER`.
    pub admin_role: String,
    /// Sandi awal (kebijakan sandi platform); diganti pemilik setelah masuk.
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateAdminBody {
    pub admin_role: Option<String>,
    pub full_name: Option<String>,
}

fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    email.len() <= 254
        && !local.is_empty()
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn role_of(s: &str) -> Result<&'static str, AppError> {
    match AdminRole::parse(s) {
        Some(AdminRole::SuperAdmin) => Ok("SUPER_ADMIN"),
        Some(AdminRole::OpsAdmin) => Ok("OPS_ADMIN"),
        Some(AdminRole::DisputeMediator) => Ok("DISPUTE_MEDIATOR"),
        Some(AdminRole::SupportViewer) => Ok("SUPPORT_VIEWER"),
        None => Err(AppError::validation("admin_role", "INVALID")),
    }
}

fn name_of(s: &str) -> Result<String, AppError> {
    let n = sanitize_text(s);
    if (2..=60).contains(&n.chars().count()) {
        Ok(n)
    } else {
        Err(AppError::validation("full_name", "INVALID_LENGTH"))
    }
}

#[utoipa::path(get, path = "/api/v1/admin/admins", tag = "admin-console",
    responses((status = 200, description = "Akun admin (tanpa rahasia)"), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthAdmin,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageAdmins)?;
    let rows = sqlx::query(
        "SELECT id, email::text AS email, full_name, admin_role::text AS admin_role, status::text AS status, totp_enabled, last_login_at, created_at \
         FROM users WHERE role = 'ADMIN' AND deleted_at IS NULL ORDER BY created_at, id",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let items: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"), "email": r.get::<Option<String>, _>("email"),
                "full_name": r.get::<String, _>("full_name"), "admin_role": r.get::<Option<String>, _>("admin_role"),
                "status": r.get::<String, _>("status"), "totp_enabled": r.get::<bool, _>("totp_enabled"),
                "last_login_at": r.get::<Option<DateTime<Utc>>, _>("last_login_at"),
                "created_at": r.get::<DateTime<Utc>, _>("created_at"),
            })
        })
        .collect();
    Ok(ok_page(items, None))
}

#[utoipa::path(post, path = "/api/v1/admin/admins", tag = "admin-console", request_body = CreateAdminBody,
    responses((status = 201, description = "Admin dibuat (TOTP didaftarkan saat login pertama)"), (status = 400, body = dto::ApiError),
              (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 409, description = "ALREADY_EXISTS", body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageAdmins)?;
    state.auth.require_reauth(&auth.0).await?;
    let b: CreateAdminBody = parse(&body)?;
    let email = b.email.trim().to_owned();
    if !valid_email(&email) {
        return Err(AppError::validation("email", "INVALID_EMAIL"));
    }
    let role = role_of(&b.admin_role)?;
    let name = name_of(&b.full_name)?;
    services::password::check_policy(&b.password)
        .map_err(|_| AppError::validation("password", "WEAK_PASSWORD"))?;
    let pepper = state.config.password_pepper.clone();
    let pw = b.password;
    let hash = tokio::task::spawn_blocking(move || {
        services::password::hash_password(pepper.as_bytes(), &pw)
    })
    .await
    .map_err(AppError::internal)?
    .map_err(AppError::internal)?;
    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let res = sqlx::query(
        "INSERT INTO users (id, role, admin_role, email, password_hash, full_name, status) \
         VALUES ($1, 'ADMIN', $2::admin_role, $3::citext, $4, $5, 'ACTIVE')",
    )
    .bind(id)
    .bind(role)
    .bind(&email)
    .bind(hash)
    .bind(&name)
    .execute(&mut *tx)
    .await;
    match res {
        Ok(_) => {}
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("23505") => {
            return Err(AppError::new(ErrorKind::ALREADY_EXISTS));
        }
        Err(e) => return Err(db_err(e)),
    }
    audit(
        &mut tx,
        &auth,
        &meta,
        "ADMIN_CREATE",
        "ADMIN",
        &id.to_string(),
        None,
        Some(json!({"email": email, "admin_role": role})),
        None,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok((
        StatusCode::CREATED,
        ok(
            json!({"id": id, "email": email, "full_name": name, "admin_role": role, "status": "ACTIVE", "totp_enabled": false}),
        ),
    ))
}

/// Kunci target admin; kembalikan (peran, status). 404 bila bukan admin.
async fn lock_admin(tx: &mut PgConnection, id: Uuid) -> Result<(String, String), AppError> {
    sqlx::query_as(
        "SELECT admin_role::text, status::text FROM users WHERE id = $1 AND role = 'ADMIN' AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(tx)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)
}

/// Menolak bila target adalah SUPER_ADMIN aktif dan tidak ada SUPER_ADMIN aktif lain.
async fn guard_last_super(
    tx: &mut PgConnection,
    id: Uuid,
    role: &str,
    status: &str,
) -> Result<(), AppError> {
    if role != "SUPER_ADMIN" || status != "ACTIVE" {
        return Ok(());
    }
    // Kunci semua SUPER aktif agar dua penonaktifan serentak tidak lolos bersama.
    let others: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM (SELECT id FROM users WHERE role = 'ADMIN' AND admin_role = 'SUPER_ADMIN' AND status = 'ACTIVE' AND id <> $1 FOR UPDATE) s",
    )
    .bind(id)
    .fetch_one(tx)
    .await
    .map_err(db_err)?;
    if others == 0 {
        return Err(AppError::new(ErrorKind::LAST_SUPER_ADMIN));
    }
    Ok(())
}

#[utoipa::path(put, path = "/api/v1/admin/admins/{id}", tag = "admin-console", request_body = UpdateAdminBody,
    params(("id" = Uuid, Path, description = "id admin")),
    responses((status = 200, description = "Peran/nama diubah, sesi target dicabut bila peran berubah"), (status = 400, body = dto::ApiError),
              (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, description = "LAST_SUPER_ADMIN", body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn update(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageAdmins)?;
    state.auth.require_reauth(&auth.0).await?;
    let b: UpdateAdminBody = parse(&body)?;
    let new_role = b.admin_role.as_deref().map(role_of).transpose()?;
    let new_name = b.full_name.as_deref().map(name_of).transpose()?;
    if new_role.is_none() && new_name.is_none() {
        return Err(AppError::validation("body", "EMPTY"));
    }
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let (role, status) = lock_admin(&mut tx, id).await?;
    let role_changes = new_role.is_some_and(|r| r != role);
    if role_changes {
        guard_last_super(&mut tx, id, &role, &status).await?;
    }
    sqlx::query(
        "UPDATE users SET admin_role = COALESCE($2::admin_role, admin_role), full_name = COALESCE($3, full_name) WHERE id = $1",
    )
    .bind(id)
    .bind(new_role)
    .bind(&new_name)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    if role_changes {
        // Peran baru berlaku pada sesi berikutnya.
        sqlx::query("UPDATE refresh_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
    }
    audit(
        &mut tx,
        &auth,
        &meta,
        "ADMIN_UPDATE",
        "ADMIN",
        &id.to_string(),
        Some(json!({"admin_role": role})),
        Some(json!({"admin_role": new_role.unwrap_or(&role), "full_name": new_name})),
        None,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(
        json!({"id": id, "admin_role": new_role.unwrap_or(&role)}),
    ))
}

#[utoipa::path(post, path = "/api/v1/admin/admins/{id}/deactivate", tag = "admin-console",
    params(("id" = Uuid, Path, description = "id admin")),
    responses((status = 200, description = "Admin nonaktif, sesi dicabut"), (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, description = "LAST_SUPER_ADMIN", body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn deactivate(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageAdmins)?;
    state.auth.require_reauth(&auth.0).await?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let (role, status) = lock_admin(&mut tx, id).await?;
    guard_last_super(&mut tx, id, &role, &status).await?;
    sqlx::query(
        "UPDATE users SET status = 'SUSPENDED', status_reason = 'ADMIN_DEACTIVATED' WHERE id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    audit(
        &mut tx,
        &auth,
        &meta,
        "ADMIN_DEACTIVATE",
        "ADMIN",
        &id.to_string(),
        Some(json!({"status": status})),
        Some(json!({"status": "SUSPENDED"})),
        None,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"id": id, "status": "SUSPENDED"})))
}

#[utoipa::path(post, path = "/api/v1/admin/admins/{id}/reset-2fa", tag = "admin-console",
    params(("id" = Uuid, Path, description = "id admin")),
    responses((status = 200, description = "TOTP dan kode pemulihan dihapus; didaftarkan ulang pada login berikutnya"),
              (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn reset_2fa(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageAdmins)?;
    state.auth.require_reauth(&auth.0).await?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    lock_admin(&mut tx, id).await?;
    sqlx::query("UPDATE users SET totp_enabled = false, totp_secret_enc = NULL, totp_last_step = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    sqlx::query("DELETE FROM admin_recovery_codes WHERE user_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    audit(
        &mut tx,
        &auth,
        &meta,
        "ADMIN_RESET_2FA",
        "ADMIN",
        &id.to_string(),
        None,
        None,
        None,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"id": id, "totp_enabled": false})))
}
