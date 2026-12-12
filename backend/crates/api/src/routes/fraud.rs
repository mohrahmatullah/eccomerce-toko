//! fraud-reputation: strike penjual, reset strike (SUPER_ADMIN), blacklist (admin), banding akun dan antrean flag.
//! Pembeli/penjual hanya melihat data sendiri (parameter pemilik diabaikan); peran salah = `403 FORBIDDEN_ROLE`.

use super::buyer_cart::{bad, parse};
use super::dispute_common::forbid;
use super::order_common::now;
use super::seller_store::{db_err, owner_id};
use super::{ok, ok_page};
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthAdmin, AuthSeller, Authenticated};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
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
pub struct StrikeResetBody {
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BlacklistBody {
    /// `PHONE|DEVICE|KTP_HASH|IP`.
    pub kind: String,
    /// Nilai mentah (di-hash di server). `PHONE`/`DEVICE` boleh kosong: memakai nomor dan semua perangkat pengguna.
    pub value: Option<String>,
    pub reason: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AppealBody {
    pub reason: Option<String>,
}

fn reason_of(raw: &Option<String>, msg: &'static str) -> Result<String, AppError> {
    let r = raw.as_deref().map(sanitize_text).unwrap_or_default();
    if r.is_empty() || r.chars().count() > 1000 {
        return Err(AppError::validation("reason", "REQUIRED").with_message(msg));
    }
    Ok(r)
}

async fn int_setting(state: &AppState, key: &str) -> Result<i64, AppError> {
    super::order_common::int_setting(state, key).await
}

#[utoipa::path(get, path = "/api/v1/seller/strikes", tag = "fraud-reputation",
    responses((status = 200, description = "Strike toko sendiri (parameter pemilik diabaikan), jumlah dalam jendela dan peringatan"),
              (status = 403, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn seller_strikes(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let me = owner_id(&a);
    let n = now(&state);
    let rows = sqlx::query(
        "SELECT id, code, note, points, order_id, created_at, expires_at, \
                (cancelled_at IS NULL AND expires_at > $2) AS active \
         FROM strikes WHERE user_id = $1 AND target = 'SELLER' ORDER BY created_at DESC, id DESC LIMIT 100",
    )
    .bind(me)
    .bind(n)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let window = int_setting(&state, "strike_window_days").await?;
    let in_window: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM strikes WHERE user_id = $1 AND target = 'SELLER' AND cancelled_at IS NULL \
         AND expires_at > $2 AND created_at >= $2 - make_interval(days => $3::int)",
    )
    .bind(me)
    .bind(n)
    .bind(window as i32)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    let warn = int_setting(&state, "seller_strike_warn_threshold").await?;
    let suspend = int_setting(&state, "seller_strike_suspend_threshold").await?;
    let items: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "code": r.get::<String, _>("code"),
                "reason": r.get::<Option<String>, _>("note"),
                "points": r.get::<i16, _>("points"),
                "order_id": r.get::<Option<Uuid>, _>("order_id"),
                "created_at": r.get::<DateTime<Utc>, _>("created_at"),
                "expires_at": r.get::<DateTime<Utc>, _>("expires_at"),
                "active": r.get::<bool, _>("active"),
            })
        })
        .collect();
    Ok(ok(json!({
        "items": items,
        "active_in_window": in_window,
        "warn_threshold": warn,
        "suspend_threshold": suspend,
        "warning": in_window >= warn && in_window < suspend,
    })))
}

async fn user_exists(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND role IN ('BUYER','SELLER'))",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    if ok {
        Ok(())
    } else {
        Err(AppError::not_found())
    }
}

async fn audit(
    conn: &mut sqlx::PgConnection,
    admin: Uuid,
    action: &str,
    target: Uuid,
    after: Value,
    reason: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason) \
         VALUES ($1, $2, 'USER', $3, '{}'::jsonb, $4, $5)",
    )
    .bind(admin)
    .bind(action)
    .bind(target.to_string())
    .bind(after)
    .bind(reason)
    .execute(conn)
    .await
    .map_err(db_err)?;
    Ok(())
}

#[utoipa::path(post, path = "/api/v1/admin/users/{id}/strikes/reset", tag = "fraud-reputation", request_body = StrikeResetBody,
    params(("id" = Uuid, Path, description = "id pengguna")),
    responses((status = 200, description = "Strike aktif dibatalkan, efek dihitung ulang, audit"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn reset_strikes(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ResetStrikes)?;
    let b: StrikeResetBody = parse(&body)?;
    let reason = reason_of(&b.reason, "Alasan wajib diisi.")?;
    user_exists(&state, id).await?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let n = db::fraud::reset_strikes(&mut tx, id, auth.0.user_id, &reason, now(&state))
        .await
        .map_err(db_err)?;
    audit(
        &mut tx,
        auth.0.user_id,
        "STRIKES_RESET",
        id,
        json!({"cancelled": n}),
        &reason,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"user_id": id, "cancelled": n})))
}

fn kind_of(k: &str) -> Result<&'static str, AppError> {
    match k {
        "PHONE" => Ok("PHONE"),
        "DEVICE" => Ok("DEVICE"),
        "KTP_HASH" => Ok("KTP_HASH"),
        "IP" => Ok("IP"),
        _ => Err(bad("Jenis blacklist tidak valid.", "kind", "INVALID")),
    }
}

/// Nilai (mentah) yang dicakup permintaan: PHONE/DEVICE kosong -> data pengguna.
async fn values_for(
    state: &AppState,
    user: Uuid,
    kind: &str,
    value: &Option<String>,
) -> Result<Vec<String>, AppError> {
    if let Some(v) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        return Ok(vec![v.to_owned()]);
    }
    let rows: Vec<String> = match kind {
        "PHONE" => sqlx::query_scalar("SELECT phone_e164 FROM users WHERE id = $1")
            .bind(user)
            .fetch_all(&state.pool)
            .await
            .map_err(db_err)?,
        "DEVICE" => {
            sqlx::query_scalar("SELECT DISTINCT device_fingerprint FROM devices WHERE user_id = $1")
                .bind(user)
                .fetch_all(&state.pool)
                .await
                .map_err(db_err)?
        }
        _ => vec![],
    };
    if rows.is_empty() {
        return Err(bad("Nilai wajib diisi.", "value", "REQUIRED"));
    }
    Ok(rows)
}

async fn blacklist_change(
    state: AppState,
    auth: AuthAdmin,
    id: Uuid,
    body: Bytes,
    add: bool,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageUsers)?;
    let b: BlacklistBody = parse(&body)?;
    let kind = kind_of(&b.kind)?;
    let reason = reason_of(&b.reason, "Alasan wajib diisi.")?;
    user_exists(&state, id).await?;
    let values = values_for(&state, id, kind, &b.value).await?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let mut changed = 0;
    for v in &values {
        let h = state.auth.hash_blacklist(kind, v);
        let did = if add {
            db::fraud::blacklist_add(
                &mut tx,
                kind,
                &h,
                &reason,
                Some(auth.0.user_id),
                b.expires_at,
            )
            .await
        } else {
            db::fraud::blacklist_remove(&mut tx, kind, &h).await
        }
        .map_err(db_err)?;
        changed += i32::from(did);
    }
    audit(
        &mut tx,
        auth.0.user_id,
        if add {
            "BLACKLIST_ADD"
        } else {
            "BLACKLIST_REVOKE"
        },
        id,
        json!({"kind": kind, "count": values.len()}),
        &reason,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    if kind == "DEVICE" {
        for v in &values {
            state.auth.invalidate_device_cache(v).await;
        }
    }
    Ok((
        StatusCode::OK,
        ok(json!({"kind": kind, "changed": changed})),
    ))
}

#[utoipa::path(post, path = "/api/v1/admin/users/{id}/blacklist", tag = "fraud-reputation", request_body = BlacklistBody,
    params(("id" = Uuid, Path, description = "id pengguna")),
    responses((status = 200, description = "Blacklist ditambahkan, cache perangkat dihapus, audit"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn blacklist_add(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    blacklist_change(state, auth, id, body, true).await
}

#[utoipa::path(post, path = "/api/v1/admin/users/{id}/blacklist/revoke", tag = "fraud-reputation", request_body = BlacklistBody,
    params(("id" = Uuid, Path, description = "id pengguna")),
    responses((status = 200, description = "Blacklist dicabut, cache perangkat dihapus, audit"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn blacklist_revoke(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    blacklist_change(state, auth, id, body, false).await
}

#[utoipa::path(post, path = "/api/v1/me/appeals", tag = "fraud-reputation", request_body = AppealBody,
    responses((status = 201, description = "Banding tersimpan (OPEN)"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 409, description = "akun tidak sedang terkena sanksi", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn appeal(
    State(state): State<AppState>,
    auth: Authenticated,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    if !matches!(auth.0.role.as_str(), "BUYER" | "SELLER") {
        return Err(AppError::new(ErrorKind::FORBIDDEN_ROLE));
    }
    let me = Uuid::parse_str(&auth.0.sub).map_err(|_| AppError::unauthenticated())?;
    let b: AppealBody = parse(&body)?;
    let reason = reason_of(&b.reason, "Alasan banding wajib diisi.")?;
    let sanctioned: bool = sqlx::query_scalar(
        "SELECT (u.status IN ('SUSPENDED','BLACKLISTED')) \
             OR COALESCE((SELECT bp.cod_blocked_until > $2 FROM buyer_profiles bp WHERE bp.user_id = u.id), false) \
             OR EXISTS (SELECT 1 FROM stores s WHERE s.owner_id = u.id AND s.status = 'SUSPENDED') \
         FROM users u WHERE u.id = $1",
    )
    .bind(me)
    .bind(now(&state))
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    if !sanctioned {
        return Err(AppError::new(ErrorKind::INVALID_STATE_TRANSITION)
            .with_message("Akun Anda tidak sedang terkena sanksi."));
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO account_appeals (id, user_id, reason) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(me)
        .bind(&reason)
        .execute(&state.pool)
        .await
        .map_err(db_err)?;
    Ok((StatusCode::CREATED, ok(json!({"id": id, "status": "OPEN"}))))
}

#[utoipa::path(get, path = "/api/v1/admin/fraud-flags", tag = "fraud-reputation",
    params(("status" = Option<String>, Query, description = "OPEN (default) atau REVIEWED"),
           ("kind" = Option<String>, Query, description = "filter jenis")),
    responses((status = 200, description = "Antrean flag, terbaru dulu"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn fraud_flags(
    State(state): State<AppState>,
    auth: AuthAdmin,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewOrders)?;
    let q: std::collections::HashMap<String, String> =
        crate::extract::query_pairs(uri.query().unwrap_or("")).collect();
    let status = match q.get("status").map(String::as_str) {
        None | Some("OPEN") => "OPEN",
        Some("REVIEWED") => "REVIEWED",
        _ => return Err(bad("Status tidak valid.", "status", "INVALID")),
    };
    let rows = sqlx::query(
        "SELECT id, kind, subject_type, subject_id, detail, status, created_at FROM fraud_flags \
         WHERE status = $1 AND ($2::text IS NULL OR kind = $2) ORDER BY created_at DESC, id DESC LIMIT 100",
    )
    .bind(status)
    .bind(q.get("kind"))
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let items: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "kind": r.get::<String, _>("kind"),
                "subject_type": r.get::<String, _>("subject_type"),
                "subject_id": r.get::<String, _>("subject_id"),
                "detail": r.get::<Value, _>("detail"),
                "status": r.get::<String, _>("status"),
                "created_at": r.get::<DateTime<Utc>, _>("created_at"),
            })
        })
        .collect();
    Ok(ok_page(items, None))
}
