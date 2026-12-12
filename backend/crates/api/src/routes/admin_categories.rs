//! catalog-products: manajemen kategori admin (maks 2 level, flag `is_prohibited`); izin `ManageCatalogMeta`.
//! Setiap perubahan menghapus cache `cat:tree` dan menulis `admin_audit_logs`.

use super::ok;
use super::seller_store::{db_err, invalid};
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthAdmin, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use domain::permissions::Permission;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CategoryBody {
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub icon: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default = "yes")]
    pub is_active: bool,
    #[serde(default)]
    pub is_prohibited: bool,
}
fn yes() -> bool {
    true
}
impl Validate for CategoryBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        self.name = sanitize_text(&self.name);
        self.icon = self
            .icon
            .take()
            .map(|i| sanitize_text(&i))
            .filter(|i| !i.is_empty());
        let n = self.name.chars().count();
        if !(2..=60).contains(&n) {
            return vec![("name", "LENGTH_2_60")];
        }
        if self.icon.as_ref().is_some_and(|i| i.chars().count() > 60) {
            return vec![("icon", "MAX_60")];
        }
        vec![]
    }
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_owned()
}

async fn invalidate(state: &AppState) {
    if let Some(r) = &state.redis {
        let _ = r.del(&cache::keys::cat_tree()).await;
    }
}

async fn audit(
    state: &AppState,
    auth: &AuthAdmin,
    action: &str,
    id: Uuid,
    after: Value,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason) \
         VALUES ($1, $2, 'CATEGORY', $3, NULL, $4, NULL)",
    )
    .bind(auth.0.user_id)
    .bind(action)
    .bind(id.to_string())
    .bind(after)
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(())
}

/// Induk harus ada dan berada di level 1 (bukan subkategori).
async fn check_parent(
    state: &AppState,
    parent: Option<Uuid>,
    me: Option<Uuid>,
) -> Result<(), AppError> {
    let Some(p) = parent else { return Ok(()) };
    if Some(p) == me {
        return Err(invalid(
            "Kategori maksimal 2 level.",
            "parent_id",
            "MAX_2_LEVELS",
        ));
    }
    let row: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT parent_id FROM categories WHERE id = $1")
            .bind(p)
            .fetch_optional(&state.pool)
            .await
            .map_err(db_err)?;
    match row {
        None => Err(AppError::validation("parent_id", "NOT_FOUND")
            .with_message("Kategori induk tidak ditemukan.")),
        Some(Some(_)) => Err(invalid(
            "Kategori maksimal 2 level.",
            "parent_id",
            "MAX_2_LEVELS",
        )),
        Some(None) => Ok(()),
    }
}

#[utoipa::path(
    get, path = "/api/v1/admin/categories", tag = "catalog",
    responses((status = 200, description = "Semua kategori (datar, termasuk nonaktif)"), (status = 403, body = dto::ApiError)),
    security(("cookie" = []))
)]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthAdmin,
) -> Result<impl IntoResponse, AppError> {
    // Baca terbuka untuk semua admin (tampilan hanya-lihat); mutasi butuh ManageCatalogMeta.
    let _ = &auth;
    let rows = sqlx::query(
        "SELECT c.id, c.parent_id, c.name, c.slug, c.icon, c.sort_order, c.is_active, c.is_prohibited, \
                (SELECT count(*) FROM products p WHERE p.category_id = c.id AND p.deleted_at IS NULL) AS products \
         FROM categories c ORDER BY COALESCE(c.parent_id, c.id), (c.parent_id IS NOT NULL), c.sort_order, c.name",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let items: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"), "parent_id": r.get::<Option<Uuid>, _>("parent_id"),
                "name": r.get::<String, _>("name"), "slug": r.get::<String, _>("slug"),
                "icon": r.get::<Option<String>, _>("icon"), "sort_order": r.get::<i32, _>("sort_order"),
                "is_active": r.get::<bool, _>("is_active"), "is_prohibited": r.get::<bool, _>("is_prohibited"),
                "product_count": r.get::<i64, _>("products"),
            })
        })
        .collect();
    Ok(ok(items))
}

#[utoipa::path(
    post, path = "/api/v1/admin/categories", tag = "catalog", request_body = CategoryBody,
    responses((status = 201, description = "Kategori dibuat"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = []))
)]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthAdmin,
    ValidatedJson(b): ValidatedJson<CategoryBody>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageCatalogMeta)?;
    check_parent(&state, b.parent_id, None).await?;
    let id = Uuid::new_v4();
    let slug = format!("{}-{}", slugify(&b.name), &id.simple().to_string()[..6]);
    sqlx::query(
        "INSERT INTO categories (id, parent_id, name, slug, icon, sort_order, is_active, is_prohibited) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(id)
    .bind(b.parent_id)
    .bind(&b.name)
    .bind(&slug)
    .bind(&b.icon)
    .bind(b.sort_order)
    .bind(b.is_active)
    .bind(b.is_prohibited)
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    audit(
        &state,
        &auth,
        "CATEGORY_CREATE",
        id,
        json!({ "name": b.name, "parent_id": b.parent_id }),
    )
    .await?;
    invalidate(&state).await;
    Ok((StatusCode::CREATED, ok(json!({ "id": id, "slug": slug }))))
}

#[utoipa::path(
    put, path = "/api/v1/admin/categories/{id}", tag = "catalog", request_body = CategoryBody,
    params(("id" = Uuid, Path, description = "ID kategori")),
    responses((status = 200, description = "Kategori diubah"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("cookie" = []))
)]
pub async fn update(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
    ValidatedJson(b): ValidatedJson<CategoryBody>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageCatalogMeta)?;
    check_parent(&state, b.parent_id, Some(id)).await?;
    // Kategori yang punya anak tidak boleh menjadi subkategori (akan membentuk level 3).
    if b.parent_id.is_some() {
        let kids: i64 = sqlx::query_scalar("SELECT count(*) FROM categories WHERE parent_id = $1")
            .bind(id)
            .fetch_one(&state.pool)
            .await
            .map_err(db_err)?;
        if kids > 0 {
            return Err(invalid(
                "Kategori maksimal 2 level.",
                "parent_id",
                "MAX_2_LEVELS",
            ));
        }
    }
    let r = sqlx::query(
        "UPDATE categories SET parent_id=$2, name=$3, icon=$4, sort_order=$5, is_active=$6, is_prohibited=$7 WHERE id=$1",
    )
    .bind(id)
    .bind(b.parent_id)
    .bind(&b.name)
    .bind(&b.icon)
    .bind(b.sort_order)
    .bind(b.is_active)
    .bind(b.is_prohibited)
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    if r.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    audit(
        &state,
        &auth,
        "CATEGORY_UPDATE",
        id,
        json!({ "name": b.name, "is_active": b.is_active, "is_prohibited": b.is_prohibited }),
    )
    .await?;
    invalidate(&state).await;
    Ok(ok(json!({ "id": id })))
}

#[utoipa::path(
    delete, path = "/api/v1/admin/categories/{id}", tag = "catalog",
    params(("id" = Uuid, Path, description = "ID kategori")),
    responses((status = 204, description = "Kategori dihapus"), (status = 403, body = dto::ApiError), (status = 404, body = dto::ApiError),
              (status = 409, description = "CATEGORY_NOT_EMPTY", body = dto::ApiError)),
    security(("cookie" = []))
)]
pub async fn remove(
    State(state): State<AppState>,
    auth: AuthAdmin,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ManageCatalogMeta)?;
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM products WHERE category_id = $1) OR EXISTS (SELECT 1 FROM categories WHERE parent_id = $1)",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    if used {
        return Err(AppError::new(ErrorKind::CATEGORY_NOT_EMPTY));
    }
    let r = sqlx::query("DELETE FROM categories WHERE id = $1")
        .bind(id)
        .execute(&state.pool)
        .await
        .map_err(db_err)?;
    if r.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    audit(&state, &auth, "CATEGORY_DELETE", id, json!({})).await?;
    invalidate(&state).await;
    Ok(StatusCode::NO_CONTENT)
}
