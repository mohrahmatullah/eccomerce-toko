//! admin-console ADM-ANN-01 [DERIVED]: CRUD pengumuman banner (SUPER dan OPS) dan `GET /public/announcements`
//! yang hanya memuat pengumuman aktif pada waktu sekarang. Tidak ada konsumen di aplikasi pada v1.

use super::admin_common::audit;
use super::buyer_cart::parse;
use super::order_common::now;
use super::seller_store::db_err;
use super::{ok, ok_page};
use crate::error::AppError;
use crate::extract::{sanitize_text, AuthAdmin, ClientMeta};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use domain::permissions::Permission;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{postgres::PgRow, Row};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AnnouncementBody {
    /// 3-80 karakter.
    pub title: String,
    /// Maks 300 karakter.
    pub body: String,
    /// `INFO|WARNING`.
    pub severity: String,
    /// `BUYER|SELLER|ALL`.
    pub audience: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub is_active: Option<bool>,
}

/// Perubahan parsial; hanya field yang dikirim yang diubah.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AnnouncementPatch {
    pub title: Option<String>,
    pub body: Option<String>,
    pub severity: Option<String>,
    pub audience: Option<String>,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub is_active: Option<bool>,
}

struct Fields {
    title: String,
    body: String,
    severity: String,
    audience: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    is_active: bool,
}

impl Fields {
    fn validate(&mut self) -> Result<(), AppError> {
        self.title = sanitize_text(&self.title);
        self.body = self
            .body
            .chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .collect::<String>()
            .trim()
            .to_owned();
        if !(3..=80).contains(&self.title.chars().count()) {
            return Err(AppError::validation("title", "INVALID_LENGTH"));
        }
        if self.body.chars().count() > 300 {
            return Err(AppError::validation("body", "TOO_LONG"));
        }
        if !matches!(self.severity.as_str(), "INFO" | "WARNING") {
            return Err(AppError::validation("severity", "INVALID"));
        }
        if !matches!(self.audience.as_str(), "BUYER" | "SELLER" | "ALL") {
            return Err(AppError::validation("audience", "INVALID"));
        }
        if self.ends_at <= self.starts_at {
            return Err(AppError::validation("ends_at", "BEFORE_STARTS_AT"));
        }
        Ok(())
    }
    fn json(&self, id: Uuid) -> Value {
        json!({"id": id, "title": self.title, "body": self.body, "severity": self.severity, "audience": self.audience,
               "starts_at": self.starts_at, "ends_at": self.ends_at, "is_active": self.is_active})
    }
}

fn from_row(r: &PgRow) -> Fields {
    Fields {
        title: r.get("title"),
        body: r.get("body"),
        severity: r.get("severity"),
        audience: r.get("audience"),
        starts_at: r.get("starts_at"),
        ends_at: r.get("ends_at"),
        is_active: r.get("is_active"),
    }
}

macro_rules! cols {
    () => {
        "id, title, body, severity, audience, starts_at, ends_at, is_active"
    };
}

#[utoipa::path(get, path = "/api/v1/admin/announcements", tag = "admin-console",
    responses((status = 200, description = "Semua pengumuman, terbaru dulu"), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthAdmin,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageAnnouncements)?;
    let rows = sqlx::query(concat!(
        "SELECT ",
        cols!(),
        ", created_at FROM announcements ORDER BY created_at DESC, id DESC LIMIT 200"
    ))
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let items: Vec<Value> = rows.iter().map(|r| from_row(r).json(r.get("id"))).collect();
    Ok(ok_page(items, None))
}

#[utoipa::path(post, path = "/api/v1/admin/announcements", tag = "admin-console", request_body = AnnouncementBody,
    responses((status = 201, description = "Pengumuman dibuat"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageAnnouncements)?;
    let b: AnnouncementBody = parse(&body)?;
    let mut f = Fields {
        title: b.title,
        body: b.body,
        severity: b.severity,
        audience: b.audience,
        starts_at: b.starts_at,
        ends_at: b.ends_at,
        is_active: b.is_active.unwrap_or(true),
    };
    f.validate()?;
    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    sqlx::query(
        "INSERT INTO announcements (id, title, body, severity, audience, starts_at, ends_at, is_active, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id).bind(&f.title).bind(&f.body).bind(&f.severity).bind(&f.audience)
    .bind(f.starts_at).bind(f.ends_at).bind(f.is_active).bind(auth.0.user_id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    audit(
        &mut tx,
        &auth,
        &meta,
        "ANNOUNCEMENT_CREATE",
        "ANNOUNCEMENT",
        &id.to_string(),
        None,
        Some(f.json(id)),
        None,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok((StatusCode::CREATED, ok(f.json(id))))
}

#[utoipa::path(put, path = "/api/v1/admin/announcements/{id}", tag = "admin-console", request_body = AnnouncementPatch,
    params(("id" = Uuid, Path, description = "id pengumuman")),
    responses((status = 200, description = "Pengumuman diubah"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn update(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageAnnouncements)?;
    let p: AnnouncementPatch = parse(&body)?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let row = sqlx::query(concat!(
        "SELECT ",
        cols!(),
        " FROM announcements WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    let old = from_row(&row);
    let before = old.json(id);
    let mut f = Fields {
        title: p.title.unwrap_or(old.title),
        body: p.body.unwrap_or(old.body),
        severity: p.severity.unwrap_or(old.severity),
        audience: p.audience.unwrap_or(old.audience),
        starts_at: p.starts_at.unwrap_or(old.starts_at),
        ends_at: p.ends_at.unwrap_or(old.ends_at),
        is_active: p.is_active.unwrap_or(old.is_active),
    };
    f.validate()?;
    sqlx::query(
        "UPDATE announcements SET title = $2, body = $3, severity = $4, audience = $5, starts_at = $6, ends_at = $7, is_active = $8 WHERE id = $1",
    )
    .bind(id).bind(&f.title).bind(&f.body).bind(&f.severity).bind(&f.audience)
    .bind(f.starts_at).bind(f.ends_at).bind(f.is_active)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    audit(
        &mut tx,
        &auth,
        &meta,
        "ANNOUNCEMENT_UPDATE",
        "ANNOUNCEMENT",
        &id.to_string(),
        Some(before),
        Some(f.json(id)),
        None,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(f.json(id)))
}

#[utoipa::path(delete, path = "/api/v1/admin/announcements/{id}", tag = "admin-console",
    params(("id" = Uuid, Path, description = "id pengumuman")),
    responses((status = 200, description = "Pengumuman dihapus"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn remove(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageAnnouncements)?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let row = sqlx::query(concat!(
        "DELETE FROM announcements WHERE id = $1 RETURNING ",
        cols!()
    ))
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    audit(
        &mut tx,
        &auth,
        &meta,
        "ANNOUNCEMENT_DELETE",
        "ANNOUNCEMENT",
        &id.to_string(),
        Some(from_row(&row).json(id)),
        None,
        None,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(json!({"id": id})))
}

#[utoipa::path(get, path = "/api/v1/public/announcements", tag = "public",
    params(("audience" = Option<String>, Query, description = "BUYER atau SELLER; pengumuman ALL selalu ikut")),
    responses((status = 200, description = "Pengumuman aktif sekarang"), (status = 400, body = dto::ApiError)))]
pub async fn public_list(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<impl IntoResponse, AppError> {
    let aud = match q.get("audience").map(String::as_str) {
        None | Some("") => None,
        Some(a @ ("BUYER" | "SELLER")) => Some(a.to_owned()),
        Some(_) => return Err(AppError::validation("audience", "INVALID")),
    };
    let rows = sqlx::query(
        "SELECT id, title, body, severity, audience, starts_at, ends_at FROM announcements \
         WHERE is_active AND starts_at <= $1 AND ends_at > $1 AND ($2::text IS NULL OR audience IN ($2, 'ALL')) \
         ORDER BY starts_at DESC, id DESC LIMIT 20",
    )
    .bind(now(&state))
    .bind(aud)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let items: Vec<Value> = rows
        .iter()
        .map(|r| json!({"id": r.get::<Uuid, _>("id"), "title": r.get::<String, _>("title"), "body": r.get::<String, _>("body"),
                        "severity": r.get::<String, _>("severity"), "audience": r.get::<String, _>("audience"),
                        "starts_at": r.get::<DateTime<Utc>, _>("starts_at"), "ends_at": r.get::<DateTime<Utc>, _>("ends_at")}))
        .collect();
    Ok(ok(items))
}
