//! cart-checkout-cod: keranjang server-side satu toko dan alamat antar tersimpan (BUY-CART-01, BUY-CHK-01).
//! Harga selalu hasil server; body ketat (`deny_unknown_fields`); semua objek disaring `buyer_id` (IDOR -> 404).

use super::buyer_discover::buyer;
use super::ok;
use super::seller_store::db_err;
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthBuyer};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use domain::pricing::{line_total, parse_qty_milli};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

/// Qty maksimum per baris bila produk tidak menetapkan `max_qty_per_order` (spec: 1–99).
const QTY_CAP_MILLI: i64 = 99_000;
const MAX_ADDRESSES: i64 = 10;
const BODY_LIMIT: usize = 8 * 1024;

pub(super) fn bad(msg: &'static str, field: &str, issue: &str) -> AppError {
    AppError::validation(field, issue).with_message(msg)
}

/// Parse body JSON ketat: field tidak dikenal -> 400 "Field tidak dikenal.".
pub(super) fn parse<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, AppError> {
    if bytes.len() > BODY_LIMIT {
        return Err(AppError::validation("body", "BODY_TOO_LARGE"));
    }
    serde_json::from_slice(bytes).map_err(|e| {
        let text = e.to_string();
        match text
            .split("unknown field `")
            .nth(1)
            .and_then(|r| r.split('`').next())
        {
            Some(field) => bad("Field tidak dikenal.", field, "UNKNOWN_FIELD"),
            None => bad("Isi permintaan tidak valid.", "body", "INVALID_BODY"),
        }
    })
}

pub(super) fn uid(a: &AuthBuyer) -> Uuid {
    Uuid::parse_str(&a.0.sub).unwrap_or_default()
}

pub(super) fn milli_text(m: i64) -> f64 {
    m as f64 / 1000.0
}

// ---------------------------------------------------------------- keranjang

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CartItemBody {
    pub qty: f64,
    pub note: Option<String>,
    pub replace_cart: Option<bool>,
}

pub struct CartLine {
    pub product_id: Uuid,
    pub name: String,
    pub unit: String,
    pub unit_price: i64,
    pub qty_milli: i64,
    pub note: Option<String>,
    pub available: bool,
    pub store_id: Uuid,
}

/// Isi keranjang pembeli: `(store_id, store_name, baris)`; kosong -> `None`.
pub(super) async fn load_cart(
    state: &AppState,
    buyer_id: Uuid,
) -> Result<Option<(Uuid, String, Vec<CartLine>)>, AppError> {
    let rows = sqlx::query(
        "SELECT p.id, p.name, p.unit::text AS unit, p.price, ci.qty::text AS qty, ci.note, \
                (p.status = 'ACTIVE' AND p.deleted_at IS NULL) AS available, p.store_id, s.name AS store_name \
         FROM carts c JOIN cart_items ci ON ci.cart_id = c.id \
         JOIN products p ON p.id = ci.product_id JOIN stores s ON s.id = p.store_id \
         WHERE c.buyer_id = $1 ORDER BY p.name, p.id",
    )
    .bind(buyer_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    let (store, name): (Uuid, String) = (first.get("store_id"), first.get("store_name"));
    let lines = rows
        .iter()
        .map(|r| CartLine {
            product_id: r.get("id"),
            name: r.get("name"),
            unit: r.get("unit"),
            unit_price: r.get("price"),
            qty_milli: parse_qty_milli(&r.get::<String, _>("qty")).unwrap_or(0),
            note: r.get("note"),
            available: r.get("available"),
            store_id: r.get("store_id"),
        })
        .collect();
    Ok(Some((store, name, lines)))
}

pub(super) fn cart_json(c: Option<(Uuid, String, Vec<CartLine>)>) -> Value {
    let Some((store, name, lines)) = c else {
        return json!({ "store": null, "items": [], "subtotal": 0, "all_available": true });
    };
    let items: Vec<Value> = lines
        .iter()
        .map(|l| {
            json!({
                "product_id": l.product_id, "name": l.name, "unit": l.unit, "unit_price": l.unit_price,
                "qty": milli_text(l.qty_milli), "note": l.note,
                "line_total": line_total(l.unit_price, l.qty_milli), "available": l.available,
            })
        })
        .collect();
    let subtotal: i64 = lines
        .iter()
        .map(|l| line_total(l.unit_price, l.qty_milli))
        .sum();
    json!({
        "store": { "id": store, "name": name }, "items": items, "subtotal": subtotal,
        "all_available": lines.iter().all(|l| l.available),
    })
}

#[utoipa::path(get, path = "/api/v1/buyer/cart", tag = "cart-checkout-cod",
    responses((status = 200, description = "Keranjang (harga hasil server)"),
              (status = 403, description = "FORBIDDEN_ROLE", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn get_cart(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    Ok(ok(cart_json(load_cart(&state, uid(&a)).await?)))
}

#[utoipa::path(put, path = "/api/v1/buyer/cart/items/{product_id}", tag = "cart-checkout-cod", request_body = CartItemBody,
    params(("product_id" = Uuid, Path, description = "ID produk")),
    responses((status = 200, description = "Keranjang setelah perubahan"),
              (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
              (status = 409, description = "CART_STORE_MISMATCH, ITEM_UNAVAILABLE", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn put_item(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(product_id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    let user = uid(&a);
    let b: CartItemBody = parse(&body)?;
    let note = b
        .note
        .as_deref()
        .map(sanitize_text)
        .filter(|n| !n.is_empty());
    if note.as_ref().is_some_and(|n| n.chars().count() > 100) {
        return Err(bad("Catatan maksimal 100 karakter.", "note", "MAX_100"));
    }
    let invalid_qty = || bad("Jumlah tidak valid.", "qty", "INVALID");
    if !b.qty.is_finite() || b.qty < 0.0 {
        return Err(invalid_qty());
    }
    let milli = (b.qty * 1000.0).round() as i64;
    if ((b.qty * 1000.0) - milli as f64).abs() > 1e-6 {
        return Err(invalid_qty());
    }

    let mut tx = state.pool.begin().await.map_err(db_err)?;
    // kunci per pembeli: perubahan keranjang serentak berurutan
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 7))")
        .bind(user)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    let cart_id: Uuid = match sqlx::query_scalar("SELECT id FROM carts WHERE buyer_id = $1")
        .bind(user)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?
    {
        Some(id) => id,
        None => {
            let id = Uuid::new_v4();
            sqlx::query("INSERT INTO carts (id, buyer_id) VALUES ($1, $2)")
                .bind(id)
                .bind(user)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            id
        }
    };

    if milli == 0 {
        sqlx::query("DELETE FROM cart_items WHERE cart_id = $1 AND product_id = $2")
            .bind(cart_id)
            .bind(product_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
    } else {
        let p = sqlx::query(
            "SELECT p.store_id, p.qty_step::text AS step, p.min_qty::text AS minq, p.max_qty_per_order::text AS maxq, \
                    (p.status = 'ACTIVE' AND p.deleted_at IS NULL AND s.status = 'ACTIVE') AS available \
             FROM products p JOIN stores s ON s.id = p.store_id WHERE p.id = $1",
        )
        .bind(product_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?
        .ok_or_else(AppError::not_found)?;
        if !p.get::<bool, _>("available") {
            return Err(AppError::new(ErrorKind::ITEM_UNAVAILABLE));
        }
        let step = parse_qty_milli(&p.get::<String, _>("step")).unwrap_or(1000);
        let minq = parse_qty_milli(&p.get::<String, _>("minq")).unwrap_or(1000);
        let maxq = p
            .get::<Option<String>, _>("maxq")
            .and_then(|m| parse_qty_milli(&m))
            .map_or(QTY_CAP_MILLI, |m| m.min(QTY_CAP_MILLI));
        if milli < minq || milli > maxq || milli % step != 0 {
            return Err(invalid_qty());
        }
        let store: Uuid = p.get("store_id");
        let current: Option<Uuid> = sqlx::query_scalar("SELECT store_id FROM carts WHERE id = $1")
            .bind(cart_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
        let has_items: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM cart_items WHERE cart_id = $1)")
                .bind(cart_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?;
        if has_items && current.is_some_and(|c| c != store) {
            if b.replace_cart != Some(true) {
                return Err(AppError::new(ErrorKind::CART_STORE_MISMATCH));
            }
            sqlx::query("DELETE FROM cart_items WHERE cart_id = $1")
                .bind(cart_id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        sqlx::query("UPDATE carts SET store_id = $2, updated_at = now() WHERE id = $1")
            .bind(cart_id)
            .bind(store)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        sqlx::query(
            "INSERT INTO cart_items (cart_id, product_id, qty, note) VALUES ($1, $2, $3::numeric, $4) \
             ON CONFLICT (cart_id, product_id) DO UPDATE SET qty = EXCLUDED.qty, note = EXCLUDED.note",
        )
        .bind(cart_id)
        .bind(product_id)
        .bind(format!("{}.{:03}", milli / 1000, milli % 1000))
        .bind(&note)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    }
    sqlx::query(
        "UPDATE carts SET store_id = CASE WHEN EXISTS (SELECT 1 FROM cart_items WHERE cart_id = $1) THEN store_id END, \
                updated_at = now() WHERE id = $1",
    )
    .bind(cart_id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(cart_json(load_cart(&state, user).await?)))
}

#[utoipa::path(delete, path = "/api/v1/buyer/cart", tag = "cart-checkout-cod",
    responses((status = 204, description = "Keranjang dikosongkan")), security(("bearer" = [])))]
pub async fn clear_cart(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
) -> Result<Response, AppError> {
    let a = buyer(auth)?;
    sqlx::query(
        "DELETE FROM cart_items WHERE cart_id IN (SELECT id FROM carts WHERE buyer_id = $1)",
    )
    .bind(uid(&a))
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    sqlx::query("UPDATE carts SET store_id = NULL, updated_at = now() WHERE buyer_id = $1")
        .bind(uid(&a))
        .execute(&state.pool)
        .await
        .map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

// ------------------------------------------------------------------- alamat

#[derive(Debug, Deserialize, Serialize, ToSchema, Clone)]
#[serde(deny_unknown_fields)]
pub struct AddressBody {
    pub label: String,
    pub recipient_name: String,
    pub recipient_phone: String,
    pub address_text: String,
    pub landmark: Option<String>,
    pub lat: f64,
    pub lng: f64,
    pub is_default: Option<bool>,
}

pub(super) fn valid_phone(p: &str) -> bool {
    p.strip_prefix("+62")
        .is_some_and(|r| (8..=12).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_digit()))
}

/// Validasi + sanitasi; dipakai alamat tersimpan dan `address_input` pada quote.
pub(super) fn check_address(b: &mut AddressBody) -> Result<(), AppError> {
    b.label = sanitize_text(&b.label);
    b.recipient_name = sanitize_text(&b.recipient_name);
    b.address_text = sanitize_text(&b.address_text);
    b.landmark = b
        .landmark
        .as_deref()
        .map(sanitize_text)
        .filter(|l| !l.is_empty());
    let n = |s: &str| s.chars().count();
    if !(1..=30).contains(&n(&b.label)) {
        return Err(bad("Label 1–30 karakter.", "label", "LENGTH"));
    }
    if !(1..=60).contains(&n(&b.recipient_name)) {
        return Err(bad(
            "Nama penerima 1–60 karakter.",
            "recipient_name",
            "LENGTH",
        ));
    }
    if !valid_phone(&b.recipient_phone) {
        return Err(bad(
            "Nomor telepon tidak valid.",
            "recipient_phone",
            "INVALID_E164",
        ));
    }
    if !(5..=300).contains(&n(&b.address_text)) {
        return Err(bad("Alamat 5–300 karakter.", "address_text", "LENGTH"));
    }
    if b.landmark.as_deref().is_some_and(|l| n(l) > 100) {
        return Err(bad("Patokan maksimal 100 karakter.", "landmark", "MAX_100"));
    }
    if !b.lat.is_finite()
        || !b.lng.is_finite()
        || !(-90.0..=90.0).contains(&b.lat)
        || !(-180.0..=180.0).contains(&b.lng)
    {
        return Err(bad("Titik alamat tidak valid.", "lat", "OUT_OF_RANGE"));
    }
    Ok(())
}

macro_rules! addr_cols {
    () => {
        "id, label, recipient_name, recipient_phone, address_text, landmark, \
         ST_Y(location::geometry) AS lat, ST_X(location::geometry) AS lng, is_default"
    };
}

fn addr_json(r: &sqlx::postgres::PgRow) -> Value {
    json!({
        "id": r.get::<Uuid, _>("id"), "label": r.get::<String, _>("label"),
        "recipient_name": r.get::<String, _>("recipient_name"),
        "recipient_phone": r.get::<String, _>("recipient_phone"),
        "address_text": r.get::<String, _>("address_text"),
        "landmark": r.get::<Option<String>, _>("landmark"),
        "lat": r.get::<f64, _>("lat"), "lng": r.get::<f64, _>("lng"),
        "is_default": r.get::<bool, _>("is_default"),
    })
}

#[utoipa::path(get, path = "/api/v1/buyer/addresses", tag = "cart-checkout-cod",
    responses((status = 200, description = "Alamat tersimpan (maks 10)")), security(("bearer" = [])))]
pub async fn list_addresses(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    let rows = sqlx::query(concat!(
        "SELECT ",
        addr_cols!(),
        " FROM buyer_addresses WHERE user_id = $1 AND deleted_at IS NULL ORDER BY is_default DESC, created_at, id"
    ))
    .bind(uid(&a))
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(ok(rows.iter().map(addr_json).collect::<Vec<_>>()))
}

#[utoipa::path(post, path = "/api/v1/buyer/addresses", tag = "cart-checkout-cod", request_body = AddressBody,
    responses((status = 201, description = "Alamat dibuat"),
              (status = 409, description = "ALREADY_EXISTS: Maksimal 10 alamat.", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn create_address(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    body: Bytes,
) -> Result<Response, AppError> {
    let a = buyer(auth)?;
    let user = uid(&a);
    let mut b: AddressBody = parse(&body)?;
    check_address(&mut b)?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 8))")
        .bind(user)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM buyer_addresses WHERE user_id = $1 AND deleted_at IS NULL",
    )
    .bind(user)
    .fetch_one(&mut *tx)
    .await
    .map_err(db_err)?;
    if count >= MAX_ADDRESSES {
        return Err(AppError::new(ErrorKind::ALREADY_EXISTS).with_message("Maksimal 10 alamat."));
    }
    let make_default = b.is_default == Some(true) || count == 0;
    if make_default {
        sqlx::query("UPDATE buyer_addresses SET is_default = false WHERE user_id = $1")
            .bind(user)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
    }
    let row = sqlx::query(concat!(
        "INSERT INTO buyer_addresses (id, user_id, label, recipient_name, recipient_phone, address_text, landmark, location, is_default) \
         VALUES ($1,$2,$3,$4,$5,$6,$7, ST_SetSRID(ST_MakePoint($8,$9),4326)::geography, $10) RETURNING ",
        addr_cols!()
    ))
    .bind(Uuid::new_v4())
    .bind(user)
    .bind(&b.label)
    .bind(&b.recipient_name)
    .bind(&b.recipient_phone)
    .bind(&b.address_text)
    .bind(&b.landmark)
    .bind(b.lng)
    .bind(b.lat)
    .bind(make_default)
    .fetch_one(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok((StatusCode::CREATED, ok(addr_json(&row))).into_response())
}

#[utoipa::path(put, path = "/api/v1/buyer/addresses/{id}", tag = "cart-checkout-cod", request_body = AddressBody,
    params(("id" = Uuid, Path, description = "ID alamat")),
    responses((status = 200, description = "Alamat diperbarui"), (status = 404, description = "NOT_FOUND", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn update_address(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    let user = uid(&a);
    let mut b: AddressBody = parse(&body)?;
    check_address(&mut b)?;
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    if b.is_default == Some(true) {
        sqlx::query("UPDATE buyer_addresses SET is_default = false WHERE user_id = $1")
            .bind(user)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
    }
    let row = sqlx::query(concat!(
        "UPDATE buyer_addresses SET label=$3, recipient_name=$4, recipient_phone=$5, address_text=$6, landmark=$7, \
                location=ST_SetSRID(ST_MakePoint($8,$9),4326)::geography, is_default = COALESCE($10, is_default) \
         WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL RETURNING ",
        addr_cols!()
    ))
    .bind(id)
    .bind(user)
    .bind(&b.label)
    .bind(&b.recipient_name)
    .bind(&b.recipient_phone)
    .bind(&b.address_text)
    .bind(&b.landmark)
    .bind(b.lng)
    .bind(b.lat)
    .bind(b.is_default)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    tx.commit().await.map_err(db_err)?;
    Ok(ok(addr_json(&row)))
}

#[utoipa::path(delete, path = "/api/v1/buyer/addresses/{id}", tag = "cart-checkout-cod",
    params(("id" = Uuid, Path, description = "ID alamat")),
    responses((status = 204, description = "Alamat dihapus (soft delete)"), (status = 404, description = "NOT_FOUND", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn delete_address(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    let a = buyer(auth)?;
    let n = sqlx::query(
        "UPDATE buyer_addresses SET deleted_at = now(), is_default = false WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(uid(&a))
    .execute(&state.pool)
    .await
    .map_err(db_err)?
    .rows_affected();
    if n == 0 {
        return Err(AppError::not_found());
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}
