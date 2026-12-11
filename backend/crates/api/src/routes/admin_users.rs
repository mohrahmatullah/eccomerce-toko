//! admin-console ADM-USR-01: daftar/cari pembeli, detail, suspend, aktifkan, dan blokir perangkat.
//! Baca untuk semua sub-peran admin; ubah butuh `ManageUsers` (SUPER, OPS, MEDIATOR), alasan wajib, dan
//! menulis `admin_audit_logs` dalam transaksi yang sama. Blacklist dan reset strike tetap di `fraud.rs`.

use super::admin_common::{audit, like_pattern, limit_of, required_reason, Params};
use super::buyer_cart::parse;
use super::order_common::{cursor_decode, cursor_encode, now};
use super::seller_store::db_err;
use super::{ok, ok_page};
use crate::error::{AppError, ErrorKind};
use crate::extract::{AuthAdmin, ClientMeta};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use domain::permissions::Permission;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UserActionBody {
    /// Wajib untuk suspend dan blokir perangkat; opsional untuk aktifkan.
    pub reason: Option<String>,
    /// Hanya suspend: batas penangguhan (harus di masa depan).
    pub until: Option<DateTime<Utc>>,
}

#[utoipa::path(get, path = "/api/v1/admin/buyers", tag = "admin-console",
    params(("q" = Option<String>, Query, description = "nama atau nomor telepon"), ("limit" = Option<u32>, Query, description = "1-100"),
           ("cursor" = Option<String>, Query, description = "kursor buram")),
    responses((status = 200, description = "Pembeli, terbaru dulu"), (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Query(q): Query<Params>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewOrders)?;
    let limit = limit_of(&q)?;
    let after = cursor_decode(q.get("cursor").map(String::as_str))?;
    let pat = q.get("q").and_then(|s| like_pattern(s));
    let rows = sqlx::query(
        "SELECT u.id, u.full_name, u.phone_e164, u.status::text AS status, u.created_at, \
                bp.trust::text AS trust, bp.completed_orders, \
                (SELECT count(*) FROM strikes s WHERE s.user_id = u.id AND s.target = 'BUYER' \
                   AND s.cancelled_at IS NULL AND s.expires_at > $1) AS active_strikes \
         FROM users u LEFT JOIN buyer_profiles bp ON bp.user_id = u.id \
         WHERE u.role = 'BUYER' AND u.deleted_at IS NULL \
           AND ($2::text IS NULL OR u.full_name ILIKE $2 OR u.phone_e164 ILIKE $2) \
           AND ($3::timestamptz IS NULL OR (u.created_at, u.id) < ($3, $4)) \
         ORDER BY u.created_at DESC, u.id DESC LIMIT $5",
    )
    .bind(now(&state))
    .bind(pat)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let more = rows.len() as i64 > limit;
    let mut next = None;
    let mut items = vec![];
    for r in rows.iter().take(limit as usize) {
        items.push(json!({
            "id": r.get::<Uuid, _>("id"),
            "full_name": r.get::<String, _>("full_name"),
            "phone_e164": r.get::<Option<String>, _>("phone_e164"),
            "status": r.get::<String, _>("status"),
            "trust": r.get::<Option<String>, _>("trust"),
            "completed_orders": r.get::<Option<i32>, _>("completed_orders").unwrap_or(0),
            "active_strikes": r.get::<i64, _>("active_strikes"),
            "created_at": r.get::<DateTime<Utc>, _>("created_at"),
        }));
        if more {
            next = Some(cursor_encode(r.get("created_at"), r.get("id")));
        }
    }
    Ok(ok_page(items, next))
}

#[utoipa::path(get, path = "/api/v1/admin/buyers/{id}", tag = "admin-console",
    params(("id" = Uuid, Path, description = "id pembeli")),
    responses((status = 200, description = "Profil, perangkat, order terakhir, strike, sengketa, status blacklist"), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn detail(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewOrders)?;
    let n = now(&state);
    let u = sqlx::query(
        "SELECT u.id, u.full_name, u.phone_e164, u.status::text AS status, u.status_reason, u.status_until, u.created_at, \
                bp.trust::text AS trust, bp.completed_orders, bp.cod_blocked_until \
         FROM users u LEFT JOIN buyer_profiles bp ON bp.user_id = u.id \
         WHERE u.id = $1 AND u.role = 'BUYER' AND u.deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    let devices = sqlx::query(
        "SELECT id, platform, app_pkg, is_blocked, first_seen_at, last_seen_at FROM devices WHERE user_id = $1 ORDER BY last_seen_at DESC LIMIT 20",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let orders = sqlx::query(
        "SELECT id, order_code, status::text AS status, total_amount, created_at FROM orders WHERE buyer_id = $1 ORDER BY created_at DESC, id DESC LIMIT 10",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let strikes = sqlx::query(
        "SELECT id, code, points, created_at, expires_at, (cancelled_at IS NULL AND expires_at > $2) AS active \
         FROM strikes WHERE user_id = $1 AND target = 'BUYER' ORDER BY created_at DESC, id DESC LIMIT 20",
    )
    .bind(id)
    .bind(n)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let disputes = sqlx::query(
        "SELECT id, order_id, status::text AS status, reason::text AS reason, created_at FROM disputes WHERE opened_by = $1 ORDER BY created_at DESC, id DESC LIMIT 10",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    // Hash yang sama dengan jalur login (`services::auth::blacklist_hash` lewat layanan auth).
    let blacklisted = match u.get::<Option<String>, _>("phone_e164") {
        Some(p) => {
            let h = state.auth.hash_blacklist("PHONE", &p);
            sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM blacklists WHERE kind = 'PHONE' AND value_hash = $1 AND (expires_at IS NULL OR expires_at > $2))",
            )
            .bind(h)
            .bind(n)
            .fetch_one(&state.pool)
            .await
            .map_err(db_err)?
        }
        None => false,
    };
    let status: String = u.get("status");
    Ok(ok(json!({
        "id": id,
        "full_name": u.get::<String, _>("full_name"),
        "phone_e164": u.get::<Option<String>, _>("phone_e164"),
        "status": status,
        "status_reason": u.get::<Option<String>, _>("status_reason"),
        "status_until": u.get::<Option<DateTime<Utc>>, _>("status_until"),
        "created_at": u.get::<DateTime<Utc>, _>("created_at"),
        "trust": u.get::<Option<String>, _>("trust"),
        "completed_orders": u.get::<Option<i32>, _>("completed_orders").unwrap_or(0),
        "cod_blocked_until": u.get::<Option<DateTime<Utc>>, _>("cod_blocked_until"),
        "blacklisted": blacklisted,
        "devices": devices.iter().map(|d| json!({
            "id": d.get::<Uuid, _>("id"), "platform": d.get::<String, _>("platform"), "app_pkg": d.get::<String, _>("app_pkg"),
            "is_blocked": d.get::<bool, _>("is_blocked"), "first_seen_at": d.get::<DateTime<Utc>, _>("first_seen_at"),
            "last_seen_at": d.get::<DateTime<Utc>, _>("last_seen_at"),
        })).collect::<Vec<Value>>(),
        "orders": orders.iter().map(|o| json!({
            "id": o.get::<Uuid, _>("id"), "order_code": o.get::<String, _>("order_code"), "status": o.get::<String, _>("status"),
            "total_amount": o.get::<i64, _>("total_amount"), "created_at": o.get::<DateTime<Utc>, _>("created_at"),
        })).collect::<Vec<Value>>(),
        "strikes": strikes.iter().map(|s| json!({
            "id": s.get::<Uuid, _>("id"), "code": s.get::<String, _>("code"), "points": s.get::<i16, _>("points"),
            "created_at": s.get::<DateTime<Utc>, _>("created_at"), "expires_at": s.get::<DateTime<Utc>, _>("expires_at"),
            "active": s.get::<bool, _>("active"),
        })).collect::<Vec<Value>>(),
        "disputes": disputes.iter().map(|d| json!({
            "id": d.get::<Uuid, _>("id"), "order_id": d.get::<Uuid, _>("order_id"), "status": d.get::<String, _>("status"),
            "reason": d.get::<String, _>("reason"), "created_at": d.get::<DateTime<Utc>, _>("created_at"),
        })).collect::<Vec<Value>>(),
    })))
}

/// Kunci baris pembeli (404 bila bukan pembeli) dan kembalikan status saat ini.
async fn lock_buyer(tx: &mut sqlx::PgConnection, id: Uuid) -> Result<String, AppError> {
    sqlx::query_scalar(
        "SELECT status::text FROM users WHERE id = $1 AND role = 'BUYER' AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(tx)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)
}

fn wrong_state(msg: &str) -> AppError {
    AppError::new(ErrorKind::INVALID_STATE_TRANSITION).with_message(msg.to_owned())
}

#[utoipa::path(post, path = "/api/v1/admin/users/{id}/suspend", tag = "admin-console", request_body = UserActionBody,
    params(("id" = Uuid, Path, description = "id pembeli")),
    responses((status = 200, description = "Akun SUSPENDED, sesi dicabut, audit"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn suspend(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageUsers)?;
    let b: UserActionBody = parse(&body)?;
    let reason = required_reason(b.reason.as_deref())?;
    if b.until.is_some_and(|u| u <= now(&state)) {
        return Err(AppError::validation("until", "MUST_BE_FUTURE"));
    }
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let status = lock_buyer(&mut tx, id).await?;
    if status != "ACTIVE" {
        return Err(wrong_state("Hanya akun aktif yang dapat ditangguhkan."));
    }
    sqlx::query("UPDATE users SET status = 'SUSPENDED', status_reason = $2, status_until = $3 WHERE id = $1")
        .bind(id)
        .bind(&reason)
        .bind(b.until)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    audit(
        &mut tx,
        &auth,
        &meta,
        "USER_SUSPEND",
        "USER",
        &id.to_string(),
        Some(json!({"status": status})),
        Some(json!({"status": "SUSPENDED", "until": b.until})),
        Some(&reason),
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    state.auth.revoke_all_sessions(id).await?;
    Ok(ok(json!({"id": id, "status": "SUSPENDED"})))
}

#[utoipa::path(post, path = "/api/v1/admin/users/{id}/activate", tag = "admin-console", request_body = UserActionBody,
    params(("id" = Uuid, Path, description = "id pembeli")),
    responses((status = 200, description = "Akun ACTIVE, audit"), (status = 403, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn activate(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageUsers)?;
    let b: UserActionBody = parse(&body)?;
    let reason = b
        .reason
        .as_deref()
        .map(crate::extract::sanitize_text)
        .filter(|r| !r.is_empty());
    if reason.as_ref().is_some_and(|r| r.chars().count() > 1000) {
        return Err(AppError::validation("reason", "TOO_LONG"));
    }
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let status = lock_buyer(&mut tx, id).await?;
    if status != "SUSPENDED" {
        return Err(wrong_state(
            "Hanya akun yang ditangguhkan yang dapat diaktifkan.",
        ));
    }
    sqlx::query("UPDATE users SET status = 'ACTIVE', status_reason = NULL, status_until = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    audit(
        &mut tx,
        &auth,
        &meta,
        "USER_ACTIVATE",
        "USER",
        &id.to_string(),
        Some(json!({"status": status})),
        Some(json!({"status": "ACTIVE"})),
        reason.as_deref(),
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"id": id, "status": "ACTIVE"})))
}

#[utoipa::path(post, path = "/api/v1/admin/users/{id}/devices/{device_id}/block", tag = "admin-console", request_body = UserActionBody,
    params(("id" = Uuid, Path, description = "id pembeli"), ("device_id" = Uuid, Path, description = "id perangkat")),
    responses((status = 200, description = "Perangkat diblokir (flag + blacklist DEVICE), sesinya dicabut, audit"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn block_device(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path((id, device_id)): Path<(Uuid, Uuid)>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageUsers)?;
    let b: UserActionBody = parse(&body)?;
    let reason = required_reason(b.reason.as_deref())?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    lock_buyer(&mut tx, id).await?;
    let fp: String = sqlx::query_scalar(
        "UPDATE devices SET is_blocked = true, fcm_token = NULL, session_valid_after = $3 WHERE id = $1 AND user_id = $2 RETURNING device_fingerprint",
    )
    .bind(device_id)
    .bind(id)
    .bind(now(&state))
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = $2 WHERE device_id = $1 AND revoked_at IS NULL",
    )
    .bind(device_id)
    .bind(now(&state))
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    let hash = state.auth.hash_blacklist("DEVICE", &fp);
    db::fraud::blacklist_add(
        &mut tx,
        "DEVICE",
        &hash,
        &reason,
        Some(auth.0.user_id),
        None,
    )
    .await
    .map_err(db_err)?;
    audit(
        &mut tx,
        &auth,
        &meta,
        "DEVICE_BLOCK",
        "DEVICE",
        &device_id.to_string(),
        None,
        Some(json!({"user_id": id})),
        Some(&reason),
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    state.auth.invalidate_device_cache(&fp).await;
    Ok(ok(json!({"id": device_id, "is_blocked": true})))
}
