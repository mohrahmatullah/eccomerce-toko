//! catalog-products: CRUD produk penjual, stok cepat, status massal, moderasi kata terlarang.
//! Setiap query memfilter `store_id` toko milik pemanggil (IDOR: milik toko lain = 404).

use super::seller_store::{db_err, invalid, my_store, owner_id, seller};
use super::{ok, ok_page};
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthSeller, Validate, ValidatedJson};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

const UNITS: [&str; 9] = [
    "pcs", "kg", "gram", "ikat", "porsi", "bungkus", "liter", "pack", "lusin",
];
const PHOTO_MSG: &str = "Foto harus jpg, png, atau webp maksimal 5 MB.";
const STOCK_NEG: &str = "Stok tidak boleh negatif.";

fn default_one() -> f64 {
    1.0
}
fn default_true() -> bool {
    true
}
fn default_active() -> String {
    "ACTIVE".into()
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProductInput {
    pub name: String,
    pub description: Option<String>,
    pub category_id: Uuid,
    /// Rupiah bulat (BIGINT), bukan float.
    pub price: i64,
    pub unit: String,
    #[serde(default = "default_one")]
    pub qty_step: f64,
    #[serde(default = "default_one")]
    pub min_qty: f64,
    pub max_qty_per_order: Option<f64>,
    #[serde(default = "default_true")]
    pub track_stock: bool,
    #[serde(default)]
    pub stock: f64,
    #[serde(default = "default_active")]
    pub status: String,
    pub media_ids: Vec<Uuid>,
}

impl Validate for ProductInput {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        self.name = sanitize_text(&self.name);
        self.description = self
            .description
            .take()
            .map(|d| d.trim().to_owned())
            .filter(|d| !d.is_empty());
        vec![]
    }
}

/// Angka NUMERIC berpresisi 3 desimal.
fn milli(v: f64) -> bool {
    v.is_finite() && ((v * 1000.0).round() - v * 1000.0).abs() < 1e-6
}

impl ProductInput {
    fn check(&self) -> Result<(), AppError> {
        let n = self.name.chars().count();
        if !(3..=100).contains(&n) {
            return Err(invalid(
                "Nama produk harus 3 sampai 100 karakter.",
                "name",
                "LENGTH_3_100",
            ));
        }
        if self
            .description
            .as_ref()
            .is_some_and(|d| d.chars().count() > 2000)
        {
            return Err(invalid(
                "Deskripsi maksimal 2000 karakter.",
                "description",
                "MAX_2000",
            ));
        }
        if !(100..=50_000_000).contains(&self.price) {
            return Err(invalid(
                "Harga harus antara Rp 100 dan Rp 50.000.000.",
                "price",
                "OUT_OF_RANGE",
            ));
        }
        if !UNITS.contains(&self.unit.as_str()) {
            return Err(invalid("Satuan tidak dikenal.", "unit", "INVALID"));
        }
        if !matches!(self.status.as_str(), "ACTIVE" | "INACTIVE") {
            return Err(AppError::validation("status", "INVALID"));
        }
        if self.stock < 0.0 {
            return Err(invalid(STOCK_NEG, "stock", "NEGATIVE"));
        }
        if !milli(self.stock) || self.stock > 100_000.0 {
            return Err(invalid(
                "Stok harus 0 sampai 100.000.",
                "stock",
                "OUT_OF_RANGE",
            ));
        }
        for (f, v) in [("qty_step", self.qty_step), ("min_qty", self.min_qty)] {
            if !milli(v) || v <= 0.0 || v > 99_999.0 {
                return Err(AppError::validation(f, "INVALID"));
            }
        }
        if self
            .max_qty_per_order
            .is_some_and(|m| !milli(m) || m < self.min_qty || m > 99_999.0)
        {
            return Err(AppError::validation("max_qty_per_order", "INVALID"));
        }
        if self.media_ids.is_empty() {
            return Err(invalid("Minimal 1 foto.", "media_ids", "REQUIRED"));
        }
        if self.media_ids.len() > 5 {
            return Err(invalid("Maksimal 5 foto.", "media_ids", "MAX_5"));
        }
        Ok(())
    }
}

/// Kata terlarang (case-insensitive, tanpa aksen) dari setting admin.
async fn flagged(state: &AppState, name: &str, desc: Option<&str>) -> Result<bool, AppError> {
    let words: Vec<String> = state
        .settings
        .get("prohibited_keywords")
        .await
        .map_err(AppError::internal)?
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(|w| w.trim().to_lowercase())
                .filter(|w| !w.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if words.is_empty() {
        return Ok(false);
    }
    let hay = format!("{} {}", name, desc.unwrap_or_default());
    let hit: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM unnest($1::text[]) w WHERE unaccent(lower($2)) LIKE '%' || unaccent(w) || '%')",
    )
    .bind(&words)
    .bind(hay)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(hit)
}

async fn check_category(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let row: Option<(bool, bool)> =
        sqlx::query_as("SELECT is_active, is_prohibited FROM categories WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.pool)
            .await
            .map_err(db_err)?;
    match row {
        None | Some((false, _)) => Err(AppError::validation("category_id", "NOT_FOUND")
            .with_message("Kategori tidak ditemukan.")),
        Some((_, true)) => Err(AppError::new(ErrorKind::PROHIBITED_CATEGORY)),
        Some(_) => Ok(()),
    }
}

async fn check_media(state: &AppState, owner: Uuid, ids: &[Uuid]) -> Result<(), AppError> {
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        let ok: Option<bool> = sqlx::query_scalar(
            "SELECT verified_at IS NOT NULL FROM media_files WHERE id = $1 AND owner_id = $2 AND purpose = 'PRODUCT'",
        )
        .bind(id)
        .bind(owner)
        .fetch_optional(&state.pool)
        .await
        .map_err(db_err)?;
        if ok != Some(true) || !seen.insert(*id) {
            return Err(invalid(PHOTO_MSG, "media_ids", "INVALID"));
        }
    }
    Ok(())
}

fn product_json(r: &sqlx::postgres::PgRow, images: Vec<Value>) -> Value {
    let track: bool = r.get("track_stock");
    let stock: f64 = r.get("stock");
    json!({
        "id": r.get::<Uuid, _>("id"),
        "name": r.get::<String, _>("name"),
        "description": r.get::<Option<String>, _>("description"),
        "category_id": r.get::<Uuid, _>("category_id"),
        "price": r.get::<i64, _>("price"),
        "unit": r.get::<String, _>("unit"),
        "qty_step": r.get::<f64, _>("qty_step"),
        "min_qty": r.get::<f64, _>("min_qty"),
        "max_qty_per_order": r.get::<Option<f64>, _>("max_qty_per_order"),
        "track_stock": track,
        "stock": stock,
        // "Habis" turunan: hanya untuk produk yang stoknya dilacak.
        "sold_out": track && stock <= 0.0,
        "status": r.get::<String, _>("status"),
        "moderation_flag": r.get::<bool, _>("moderation_flag"),
        "images": images,
    })
}

macro_rules! cols {
    () => {
        "id, category_id, name, description, price, unit::text AS unit, qty_step::float8 AS qty_step, \
         min_qty::float8 AS min_qty, max_qty_per_order::float8 AS max_qty_per_order, track_stock, stock::float8 AS stock, \
         status::text AS status, moderation_flag"
    };
}

async fn images_of(state: &AppState, product: Uuid) -> Result<Vec<Value>, AppError> {
    let rows: Vec<(Uuid, i16)> = sqlx::query_as(
        "SELECT media_id, sort_order FROM product_images WHERE product_id = $1 ORDER BY sort_order",
    )
    .bind(product)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(rows
        .into_iter()
        .map(|(m, o)| json!({ "media_id": m, "sort_order": o }))
        .collect())
}

async fn load(state: &AppState, store: Uuid, id: Uuid) -> Result<Value, AppError> {
    let row = sqlx::query(concat!(
        "SELECT ",
        cols!(),
        " FROM products WHERE id = $1 AND store_id = $2 AND deleted_at IS NULL"
    ))
    .bind(id)
    .bind(store)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    Ok(product_json(&row, images_of(state, id).await?))
}

fn store_not_active() -> AppError {
    AppError::new(ErrorKind::STORE_NOT_ACTIVE)
}

async fn write(
    state: &AppState,
    auth: &AuthSeller,
    existing: Option<Uuid>,
    b: ProductInput,
) -> Result<(Uuid, bool, bool), AppError> {
    let owner = owner_id(auth);
    let (store, store_status) = my_store(state, owner).await?;
    // Kepemilikan lebih dulu: produk toko lain selalu 404, apa pun isi body (IDOR).
    if let Some(pid) = existing {
        let own: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM products WHERE id = $1 AND store_id = $2 AND deleted_at IS NULL)",
        )
        .bind(pid)
        .bind(store)
        .fetch_one(&state.pool)
        .await
        .map_err(db_err)?;
        if !own {
            return Err(AppError::not_found());
        }
    }
    b.check()?;
    check_category(state, b.category_id).await?;
    check_media(state, owner, &b.media_ids).await?;
    let flag = flagged(state, &b.name, b.description.as_deref()).await?;
    // Toko belum ACTIVE: produk tersimpan INACTIVE dan publikasi ditolak setelah tersimpan.
    let blocked = b.status == "ACTIVE" && store_status != "ACTIVE";
    let status = if blocked {
        "INACTIVE"
    } else {
        b.status.as_str()
    };
    let id = existing.unwrap_or_else(Uuid::new_v4);
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    if existing.is_some() {
        let r = sqlx::query(
            "UPDATE products SET category_id=$3, name=$4, description=$5, price=$6, unit=$7::unit_type, \
                    qty_step=$8::numeric, min_qty=$9::numeric, max_qty_per_order=$10::numeric, track_stock=$11, \
                    stock=$12::numeric, status=$13::product_status, moderation_flag=$14 \
             WHERE id=$1 AND store_id=$2 AND deleted_at IS NULL",
        )
        .bind(id)
        .bind(store)
        .bind(b.category_id)
        .bind(&b.name)
        .bind(&b.description)
        .bind(b.price)
        .bind(&b.unit)
        .bind(b.qty_step.to_string())
        .bind(b.min_qty.to_string())
        .bind(b.max_qty_per_order.map(|m| m.to_string()))
        .bind(b.track_stock)
        .bind(b.stock.to_string())
        .bind(status)
        .bind(flag)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        if r.rows_affected() == 0 {
            return Err(AppError::not_found());
        }
        sqlx::query("DELETE FROM product_images WHERE product_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
    } else {
        sqlx::query(
            "INSERT INTO products (id, store_id, category_id, name, description, price, unit, qty_step, min_qty, \
                    max_qty_per_order, track_stock, stock, status, moderation_flag) \
             VALUES ($1,$2,$3,$4,$5,$6,$7::unit_type,$8::numeric,$9::numeric,$10::numeric,$11,$12::numeric,$13::product_status,$14)",
        )
        .bind(id)
        .bind(store)
        .bind(b.category_id)
        .bind(&b.name)
        .bind(&b.description)
        .bind(b.price)
        .bind(&b.unit)
        .bind(b.qty_step.to_string())
        .bind(b.min_qty.to_string())
        .bind(b.max_qty_per_order.map(|m| m.to_string()))
        .bind(b.track_stock)
        .bind(b.stock.to_string())
        .bind(status)
        .bind(flag)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    }
    for (i, m) in b.media_ids.iter().enumerate() {
        sqlx::query("INSERT INTO product_images (id, product_id, media_id, sort_order) VALUES (gen_random_uuid(), $1, $2, $3)")
            .bind(id)
            .bind(m)
            .bind(i as i16)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
    }
    tx.commit().await.map_err(db_err)?;
    super::seller_store::invalidate(state, store).await;
    Ok((id, flag, blocked))
}

fn written(state_flag: bool, product: Value) -> Value {
    if state_flag {
        json!({ "product": product, "message": "Produk menunggu moderasi." })
    } else {
        json!({ "product": product })
    }
}

#[utoipa::path(
    post, path = "/api/v1/seller/products", tag = "catalog", request_body = ProductInput,
    responses((status = 201, description = "Produk dibuat; `message` bila menunggu moderasi"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 409, description = "STORE_NOT_ACTIVE", body = dto::ApiError),
              (status = 422, description = "PROHIBITED_CATEGORY", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn create(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    body: Result<ValidatedJson<ProductInput>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    let (id, flag, blocked) = write(&state, &auth, None, b).await?;
    if blocked {
        return Err(store_not_active());
    }
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    Ok((
        StatusCode::CREATED,
        ok(written(flag, load(&state, store, id).await?)),
    ))
}

#[utoipa::path(
    put, path = "/api/v1/seller/products/{id}", tag = "catalog", request_body = ProductInput,
    params(("id" = Uuid, Path, description = "ID produk")),
    responses((status = 200, description = "Produk diubah"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError),
              (status = 404, body = dto::ApiError), (status = 409, description = "STORE_NOT_ACTIVE", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn update(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Result<ValidatedJson<ProductInput>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    let (id, flag, blocked) = write(&state, &auth, Some(id), b).await?;
    if blocked {
        return Err(store_not_active());
    }
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    Ok(ok(written(flag, load(&state, store, id).await?)))
}

#[utoipa::path(
    get, path = "/api/v1/seller/products/{id}", tag = "catalog",
    params(("id" = Uuid, Path, description = "ID produk")),
    responses((status = 200, description = "Detail produk"), (status = 404, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn detail(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    Ok(ok(load(&state, store, id).await?))
}

#[utoipa::path(
    delete, path = "/api/v1/seller/products/{id}", tag = "catalog",
    params(("id" = Uuid, Path, description = "ID produk")),
    responses((status = 204, description = "Dihapus (soft delete)"), (status = 404, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn remove(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    let r = sqlx::query(
        "UPDATE products SET deleted_at = now(), status = 'INACTIVE' WHERE id = $1 AND store_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(store)
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    if r.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    super::seller_store::invalidate(&state, store).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ListQuery {
    q: Option<String>,
    status: Option<String>,
    cursor: Option<String>,
    limit: Option<i64>,
}

#[utoipa::path(
    get, path = "/api/v1/seller/products", tag = "catalog",
    params(("q" = Option<String>, Query, description = "Cari nama"), ("status" = Option<String>, Query, description = "ACTIVE atau INACTIVE"),
           ("cursor" = Option<String>, Query, description = "Kursor halaman"), ("limit" = Option<i64>, Query, description = "1-50")),
    responses((status = 200, description = "Daftar produk toko")),
    security(("bearer" = []))
)]
pub async fn list(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Query(q): Query<ListQuery>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    if q.status
        .as_deref()
        .is_some_and(|s| !matches!(s, "ACTIVE" | "INACTIVE"))
    {
        return Err(AppError::validation("status", "INVALID"));
    }
    let limit = q.limit.unwrap_or(20).clamp(1, 50);
    let after: Option<(chrono::DateTime<chrono::Utc>, Uuid)> = match q.cursor.as_deref() {
        None => None,
        Some(c) => {
            let (ts, id) = c
                .split_once('_')
                .ok_or_else(|| AppError::validation("cursor", "INVALID"))?;
            let micros: i64 = ts
                .parse()
                .map_err(|_| AppError::validation("cursor", "INVALID"))?;
            Some((
                chrono::DateTime::from_timestamp_micros(micros)
                    .ok_or_else(|| AppError::validation("cursor", "INVALID"))?,
                Uuid::parse_str(id).map_err(|_| AppError::validation("cursor", "INVALID"))?,
            ))
        }
    };
    let pattern =
        q.q.as_deref()
            .map(sanitize_text)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", s.replace('%', "\\%").replace('_', "\\_")));
    let rows = sqlx::query(concat!(
        "SELECT ",
        cols!(),
        ", created_at FROM products \
         WHERE store_id = $1 AND deleted_at IS NULL \
           AND ($2::text IS NULL OR name ILIKE $2) \
           AND ($3::text IS NULL OR status = $3::product_status) \
           AND ($4::timestamptz IS NULL OR (created_at, id) < ($4, $5)) \
         ORDER BY created_at DESC, id DESC LIMIT $6"
    ))
    .bind(store)
    .bind(pattern)
    .bind(q.status)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let more = rows.len() as i64 > limit;
    let mut items = vec![];
    let mut next = None;
    for r in rows.iter().take(limit as usize) {
        let id: Uuid = r.get("id");
        items.push(product_json(r, images_of(&state, id).await?));
        if more {
            let ts: chrono::DateTime<chrono::Utc> = r.get("created_at");
            next = Some(format!("{}_{}", ts.timestamp_micros(), id));
        }
    }
    Ok(ok_page(items, next))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockBody {
    pub stock: Option<f64>,
    pub delta: Option<f64>,
}
impl Validate for StockBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        match (self.stock, self.delta) {
            (Some(_), None) | (None, Some(_)) => vec![],
            _ => vec![("stock", "EXACTLY_ONE_OF_STOCK_DELTA")],
        }
    }
}

#[utoipa::path(
    patch, path = "/api/v1/seller/products/{id}/stock", tag = "catalog", request_body = StockBody,
    params(("id" = Uuid, Path, description = "ID produk")),
    responses((status = 200, description = "Stok baru"), (status = 400, body = dto::ApiError), (status = 404, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn patch_stock(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Result<ValidatedJson<StockBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    let (store, _) = my_store(&state, owner_id(&auth)).await?;
    for v in [b.stock, b.delta].into_iter().flatten() {
        if !milli(v) {
            return Err(AppError::validation("stock", "INVALID"));
        }
    }
    if b.stock.is_some_and(|s| s < 0.0) {
        return Err(invalid(STOCK_NEG, "stock", "NEGATIVE"));
    }
    // Hasil harus 0..100.000; baris tidak ikut berubah bila syarat gagal.
    let new: Option<f64> = sqlx::query_scalar(
        "UPDATE products SET stock = CASE WHEN $3::numeric IS NOT NULL THEN $3::numeric ELSE stock + $4::numeric END \
         WHERE id = $1 AND store_id = $2 AND deleted_at IS NULL \
           AND (CASE WHEN $3::numeric IS NOT NULL THEN $3::numeric ELSE stock + $4::numeric END) BETWEEN 0 AND 100000 \
         RETURNING stock::float8",
    )
    .bind(id)
    .bind(store)
    .bind(b.stock.map(|s| s.to_string()))
    .bind(b.delta.map(|d| d.to_string()))
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    match new {
        Some(stock) => {
            super::seller_store::invalidate(&state, store).await;
            Ok(ok(json!({ "id": id, "stock": stock })))
        }
        None => {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM products WHERE id = $1 AND store_id = $2 AND deleted_at IS NULL)",
            )
            .bind(id)
            .bind(store)
            .fetch_one(&state.pool)
            .await
            .map_err(db_err)?;
            if exists {
                Err(invalid(STOCK_NEG, "stock", "NEGATIVE"))
            } else {
                Err(AppError::not_found())
            }
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StatusBody {
    pub status: String,
}
impl Validate for StatusBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        if matches!(self.status.as_str(), "ACTIVE" | "INACTIVE") {
            vec![]
        } else {
            vec![("status", "INVALID")]
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BulkStatusBody {
    pub ids: Vec<Uuid>,
    pub status: String,
}
impl Validate for BulkStatusBody {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        if self.ids.is_empty() || self.ids.len() > 100 {
            return vec![("ids", "OUT_OF_RANGE")];
        }
        if matches!(self.status.as_str(), "ACTIVE" | "INACTIVE") {
            vec![]
        } else {
            vec![("status", "INVALID")]
        }
    }
}

async fn set_status(
    state: &AppState,
    auth: &AuthSeller,
    ids: &[Uuid],
    status: &str,
) -> Result<u64, AppError> {
    let (store, store_status) = my_store(state, owner_id(auth)).await?;
    if status == "ACTIVE" && store_status != "ACTIVE" {
        return Err(store_not_active());
    }
    // Semua id harus milik toko ini; sisanya diperlakukan seperti tidak ada, tanpa perubahan sebagian.
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let r = sqlx::query(
        "UPDATE products SET status = $3::product_status \
         WHERE store_id = $1 AND id = ANY($2) AND deleted_at IS NULL",
    )
    .bind(store)
    .bind(ids)
    .bind(status)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    if r.rows_affected() != ids.len() as u64 {
        return Err(AppError::not_found());
    }
    tx.commit().await.map_err(db_err)?;
    super::seller_store::invalidate(state, store).await;
    Ok(r.rows_affected())
}

#[utoipa::path(
    patch, path = "/api/v1/seller/products/{id}/status", tag = "catalog", request_body = StatusBody,
    params(("id" = Uuid, Path, description = "ID produk")),
    responses((status = 200, description = "Status diubah"), (status = 404, body = dto::ApiError), (status = 409, description = "STORE_NOT_ACTIVE", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn patch_status(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
    body: Result<ValidatedJson<StatusBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(b) = body?;
    set_status(&state, &auth, &[id], &b.status).await?;
    Ok(ok(json!({ "id": id, "status": b.status })))
}

#[utoipa::path(
    patch, path = "/api/v1/seller/products/status", tag = "catalog", request_body = BulkStatusBody,
    responses((status = 200, description = "Status massal diubah"), (status = 404, body = dto::ApiError), (status = 409, description = "STORE_NOT_ACTIVE", body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn patch_status_bulk(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    body: Result<ValidatedJson<BulkStatusBody>, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let auth = seller(auth)?;
    let ValidatedJson(mut b) = body?;
    b.ids.sort_unstable();
    b.ids.dedup();
    let n = set_status(&state, &auth, &b.ids, &b.status).await?;
    Ok(ok(json!({ "updated": n, "status": b.status })))
}
