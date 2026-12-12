//! discovery-radius: toko dan produk di sekitar pembeli (BUY-DISC-01..04, FRD §3.6).
//! Aturan `eligible` dua arah dihitung di PostGIS pada setiap permintaan; hasil tidak pernah diambil dari cache
//! (jarak dan kelayakan selalu dihitung ulang dari DB).

use super::seller_store::db_err;
use super::{ok, ok_page};
use crate::error::{AppError, ErrorKind};
use crate::extract::AuthBuyer;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use cache::rate_limit::{policies, Decision};
use chrono::{DateTime, Utc};
use domain::fee::{compute_delivery_fee, Tier};
use domain::geo::{in_indonesia, round_up_10m};
use domain::store_hours::{effective_open, is_offline};
use domain::store_rules::HourSlot;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::HashMap;
use uuid::Uuid;

type Params = HashMap<String, String>;

const PAGE_DEFAULT: i64 = 20;
const PAGE_MAX: i64 = 50;

fn bad(msg: &'static str, field: &str, issue: &str) -> AppError {
    AppError::validation(field, issue).with_message(msg)
}

pub(super) fn buyer(r: Result<AuthBuyer, AppError>) -> Result<AuthBuyer, AppError> {
    r.map_err(|e| {
        if e.kind == ErrorKind::AUDIENCE_MISMATCH {
            AppError::new(ErrorKind::FORBIDDEN_ROLE).with_message("Anda tidak memiliki akses.")
        } else {
            e
        }
    })
}

/// Titik pembeli, filter radius, dan batas global yang sudah divalidasi.
struct Ctx {
    lat: f64,
    lng: f64,
    filter_m: i64,
    gmin: i64,
    gmax: i64,
}

pub(super) async fn setting(state: &AppState, key: &str) -> Result<Value, AppError> {
    state.settings.get(key).await.map_err(AppError::internal)
}

fn num<T: std::str::FromStr>(p: &Params, k: &str) -> Result<Option<T>, AppError> {
    match p.get(k) {
        None => Ok(None),
        Some(v) if v.is_empty() => Ok(None),
        Some(v) => v
            .parse::<T>()
            .map(Some)
            .map_err(|_| bad("Parameter tidak valid.", k, "INVALID")),
    }
}

fn flag(p: &Params, k: &str) -> bool {
    p.get(k).is_some_and(|v| v == "true" || v == "1")
}

async fn rate_limit(state: &AppState, auth: &AuthBuyer) -> Result<(), AppError> {
    let out = state.limiter.check(&policies::DISCOVERY, &auth.0.sub).await;
    if let Decision::Limited { retry_after_secs } = out.decision {
        state
            .metrics
            .rate_limited
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return Err(AppError::new(ErrorKind::RATE_LIMITED).retry_after(retry_after_secs));
    }
    Ok(())
}

/// Validasi titik + radius; `is_mock` ditegakkan menurut `mock_gps_policy` (deteksi ada di gps-integrity).
async fn context(state: &AppState, auth: &AuthBuyer, p: &Params) -> Result<Ctx, AppError> {
    let lat: f64 = num(p, "lat")?.ok_or_else(|| bad("Lokasi wajib diisi.", "lat", "REQUIRED"))?;
    let lng: f64 = num(p, "lng")?.ok_or_else(|| bad("Lokasi wajib diisi.", "lng", "REQUIRED"))?;
    if !lat.is_finite()
        || !lng.is_finite()
        || !(-90.0..=90.0).contains(&lat)
        || !(-180.0..=180.0).contains(&lng)
    {
        return Err(bad("Lokasi tidak valid.", "lat", "OUT_OF_RANGE"));
    }
    let allow_non_id = setting(state, "allow_non_id")
        .await?
        .as_bool()
        .unwrap_or(false);
    if !allow_non_id && !in_indonesia(lat, lng) {
        return Err(bad(
            "Lokasi di luar wilayah Indonesia.",
            "lat",
            "OUT_OF_REGION",
        ));
    }
    if flag(p, "is_mock") {
        let policy = setting(state, "mock_gps_policy").await?;
        let uid = Uuid::parse_str(&auth.0.sub).unwrap_or_default();
        let _ = db::gps_events::insert_event(
            &state.pool,
            uid,
            None,
            "MOCK_FLAG",
            Some((lat, lng)),
            None,
            &json!({ "source": "discovery" }),
        )
        .await;
        if policy.as_str() == Some("BLOCK") {
            return Err(AppError::new(ErrorKind::MOCK_LOCATION_DETECTED));
        }
    }
    let gmin = setting(state, "radius_global_min_m")
        .await?
        .as_i64()
        .unwrap_or(200);
    let gmax = setting(state, "radius_global_max_m")
        .await?
        .as_i64()
        .unwrap_or(10_000);
    let options: Vec<i64> = setting(state, "buyer_radius_options_m")
        .await?
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default();
    let filter_m = match num::<i64>(p, "radius_m")? {
        Some(r) if options.contains(&r) && r <= gmax => r,
        Some(_) => return Err(bad("Radius tidak tersedia.", "radius_m", "NOT_AN_OPTION")),
        None => options
            .iter()
            .copied()
            .filter(|r| *r <= gmax)
            .max()
            .unwrap_or(gmax),
    };
    Ok(Ctx {
        lat,
        lng,
        filter_m,
        gmin,
        gmax,
    })
}

struct Filters {
    q: Option<String>,
    categories: Option<Vec<Uuid>>,
    min_rating: Option<f64>,
    open_only: bool,
    min_price: Option<i64>,
    max_price: Option<i64>,
    sort: String,
    cursor: Option<(i64, Uuid)>,
    limit: i64,
}

fn filters(p: &Params, product_sort: bool) -> Result<Filters, AppError> {
    let q = p
        .get("q")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    if q.as_ref().is_some_and(|s| s.chars().count() < 2) {
        return Err(bad("Kata kunci minimal 2 karakter.", "q", "TOO_SHORT"));
    }
    let categories = match p.get("category_id").filter(|s| !s.is_empty()) {
        None => None,
        Some(s) => Some(
            s.split(',')
                .map(|c| {
                    Uuid::parse_str(c.trim())
                        .map_err(|_| bad("Kategori tidak valid.", "category_id", "INVALID"))
                })
                .collect::<Result<Vec<_>, _>>()?,
        ),
    };
    let min_price: Option<i64> = num(p, "min_price")?;
    let max_price: Option<i64> = num(p, "max_price")?;
    if min_price.is_some_and(|v| v < 0) || max_price.is_some_and(|v| v < 0) {
        return Err(bad("Harga tidak boleh negatif.", "min_price", "NEGATIVE"));
    }
    if let (Some(a), Some(b)) = (min_price, max_price) {
        if a > b {
            return Err(bad(
                "Harga minimum tidak boleh lebih besar dari maksimum.",
                "min_price",
                "GT_MAX",
            ));
        }
    }
    let limit = num::<i64>(p, "limit")?.unwrap_or(PAGE_DEFAULT);
    if limit > PAGE_MAX {
        return Err(bad("Limit maksimal 50.", "limit", "TOO_LARGE"));
    }
    if limit < 1 {
        return Err(bad("Limit minimal 1.", "limit", "TOO_SMALL"));
    }
    let sort = p.get("sort").cloned().unwrap_or_else(|| "distance".into());
    let allowed: &[&str] = if product_sort {
        &["distance", "price_asc", "price_desc", "newest"]
    } else {
        &["distance", "rating"]
    };
    if !allowed.contains(&sort.as_str()) {
        return Err(bad("Urutan tidak valid.", "sort", "INVALID"));
    }
    let cursor = match p.get("cursor").filter(|s| !s.is_empty()) {
        None => None,
        Some(c) => {
            let (k, id) = c.split_once('_').ok_or_else(invalid_cursor)?;
            Some((
                k.parse::<i64>().map_err(|_| invalid_cursor())?,
                Uuid::parse_str(id).map_err(|_| invalid_cursor())?,
            ))
        }
    };
    Ok(Filters {
        q,
        categories,
        min_rating: num(p, "min_rating")?,
        open_only: flag(p, "open_only"),
        min_price,
        max_price,
        sort,
        cursor,
        limit,
    })
}

fn invalid_cursor() -> AppError {
    bad("Cursor tidak valid.", "cursor", "INVALID")
}

fn like(q: &Option<String>) -> Option<String> {
    q.as_ref().map(|s| {
        format!(
            "%{}%",
            s.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        )
    })
}

/// Data toko untuk status buka dan ongkir.
struct StoreMeta {
    open: bool,
    offline: bool,
    fee: i64,
}

pub(super) async fn slots_of(state: &AppState, store: Uuid) -> Result<Vec<HourSlot>, AppError> {
    use chrono::Timelike;
    let rows: Vec<(i16, chrono::NaiveTime, chrono::NaiveTime)> = sqlx::query_as(
        "SELECT weekday, open_time, close_time FROM store_hours WHERE store_id = $1 ORDER BY weekday, open_time",
    )
    .bind(store)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(rows
        .iter()
        .map(|(d, o, c)| HourSlot {
            weekday: *d as u8,
            open: (o.hour() * 60 + o.minute()) as u16,
            close: (c.hour() * 60 + c.minute()) as u16,
        })
        .collect())
}

pub(super) fn tiers_of(v: Option<Value>) -> Vec<Tier> {
    v.and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|t| {
            Some(Tier {
                up_to_m: t.get("up_to_m")?.as_i64()?,
                fee: t.get("fee")?.as_i64()?,
            })
        })
        .collect()
}

async fn meta_of(
    state: &AppState,
    r: &sqlx::postgres::PgRow,
    offline_after: i64,
    distance_m: i64,
) -> Result<StoreMeta, AppError> {
    let id: Uuid = r.get("store_id");
    let slots = slots_of(state, id).await?;
    let now = Utc::now();
    let open = effective_open(
        r.get("is_open_manual"),
        r.get::<Option<DateTime<Utc>>, _>("closed_until"),
        &slots,
        &r.get::<String, _>("timezone"),
        now,
    );
    let offline = is_offline(r.get("last_seen_at"), offline_after, now);
    let fee = compute_delivery_fee(
        &r.get::<String, _>("fee_mode"),
        r.get("fee_flat"),
        &tiers_of(r.get("fee_tiers")),
        distance_m,
    );
    Ok(StoreMeta { open, offline, fee })
}

macro_rules! store_cols {
    () => {
        "s.id AS store_id, s.name AS store_name, s.timezone, s.is_open_manual, s.closed_until, \
         s.fee_mode::text AS fee_mode, s.fee_flat, s.fee_tiers, s.min_order_amount, s.rating_avg::float8 AS rating_avg, \
         s.rating_count, s.last_seen_at, s.delivery_radius_m, s.est_prep_minutes, \
         ST_Y(s.location::geometry) AS store_lat, ST_X(s.location::geometry) AS store_lng"
    };
}

/// Kelayakan dua arah (SQL); `$1 lng, $2 lat, $3 filter, $4 gmax, $5 gmin`.
macro_rules! eligible {
    () => {
        "s.status = 'ACTIVE' AND s.delivery_radius_m >= $5::int \
         AND ST_DWithin(s.location, me.p, LEAST($3::int, $4::int)::float8) \
         AND ST_DWithin(s.location, me.p, LEAST(s.delivery_radius_m, $4::int)::float8)"
    };
}

macro_rules! me {
    () => {
        "(SELECT ST_SetSRID(ST_MakePoint($1::float8, $2::float8), 4326)::geography AS p) me"
    };
}

macro_rules! stores_sql {
    ($key:literal) => {
        concat!(
            "SELECT * FROM (SELECT ", store_cols!(), ", ", $key, " AS k, ST_Distance(s.location, me.p) AS dist \
             FROM stores s, ", me!(), " WHERE ", eligible!(), " \
               AND ($6::text IS NULL OR unaccent(s.name) ILIKE unaccent($6) \
                    OR word_similarity(unaccent($7), unaccent(s.name)) > 0.4 \
                    OR EXISTS (SELECT 1 FROM products p WHERE p.store_id = s.id AND p.deleted_at IS NULL AND p.status = 'ACTIVE' \
                               AND p.moderation_flag = false AND (unaccent(p.name) ILIKE unaccent($6) \
                               OR word_similarity(unaccent($7), unaccent(p.name)) > 0.4))) \
               AND ($13::uuid[] IS NULL OR s.id = ANY($13::uuid[])) \
               AND ($8::float8 IS NULL OR s.rating_avg >= $8::float8) \
               AND ($9::uuid[] IS NULL OR EXISTS (SELECT 1 FROM products p WHERE p.store_id = s.id AND p.deleted_at IS NULL \
                    AND p.status = 'ACTIVE' AND p.category_id = ANY($9::uuid[]))) \
             ) c WHERE ($10::bigint IS NULL OR (c.k, c.store_id) > ($10::bigint, $11::uuid)) \
             ORDER BY c.k, c.store_id LIMIT $12::bigint"
        )
    };
}

macro_rules! product_sql {
    ($key:literal, $qcond:literal) => {
        concat!(
            "SELECT * FROM (SELECT p.id AS product_id, p.name, p.price, p.unit::text AS unit, p.stock::float8 AS stock, \
               p.track_stock, p.category_id, ", store_cols!(), ", ", $key, " AS k, ST_Distance(s.location, me.p) AS dist, \
               (SELECT media_id FROM product_images i WHERE i.product_id = p.id ORDER BY sort_order LIMIT 1) AS photo \
             FROM products p JOIN stores s ON s.id = p.store_id, ", me!(), " \
             WHERE ", eligible!(), " AND p.status = 'ACTIVE' AND p.deleted_at IS NULL AND p.moderation_flag = false \
               AND (NOT p.track_stock OR p.stock > 0) AND (", $qcond, ") \
               AND ($8::bigint IS NULL OR p.price >= $8::bigint) AND ($9::bigint IS NULL OR p.price <= $9::bigint) \
               AND ($13::uuid[] IS NULL OR p.category_id = ANY($13::uuid[])) \
               AND ($14::uuid IS NULL OR s.id = $14::uuid) \
               AND ($15::float8 IS NULL OR s.rating_avg >= $15::float8) \
               AND ($16::uuid[] IS NULL OR s.id = ANY($16::uuid[])) \
             ) c WHERE ($10::bigint IS NULL OR (c.k, c.product_id) > ($10::bigint, $11::uuid)) \
             ORDER BY c.k, c.product_id LIMIT $12::bigint"
        )
    };
}

/// Kandidat toko (cache `disc:{geohash7}:{radius}:{filterhash}`, TTL 30 dtk, hanya ID). Kandidat dihitung dengan
/// margin 300 m (lebih lebar dari satu sel geohash7) sehingga titik lain di sel yang sama tidak kehilangan toko;
/// kelayakan dan jarak TETAP dihitung ulang dari DB pada setiap permintaan. Redis mati atau hasil terpotong -> None.
async fn candidates(state: &AppState, c: &Ctx) -> Option<Vec<Uuid>> {
    const SQL: &str = concat!(
        "SELECT s.id FROM stores s, ", me!(), " WHERE s.status = 'ACTIVE' AND s.delivery_radius_m >= $5::int \
         AND ST_DWithin(s.location, me.p, (LEAST($3::int, $4::int) + 300)::float8) \
         AND ST_DWithin(s.location, me.p, (LEAST(s.delivery_radius_m, $4::int) + 300)::float8) LIMIT 5000"
    );
    use std::sync::atomic::Ordering::Relaxed;
    let redis = state.redis.as_ref()?;
    let digest = cache::keys::Digest::of(&format!("spatial:{}:{}", c.gmin, c.gmax));
    let key = cache::keys::disc(
        &domain::geo::geohash(c.lat, c.lng, 7),
        c.filter_m as i32,
        &digest,
    );
    if let Ok(Some(raw)) = redis.get(&key).await {
        if let Ok(ids) = serde_json::from_str::<Vec<Uuid>>(&raw) {
            state.metrics.disc_cache_hit.fetch_add(1, Relaxed);
            return Some(ids);
        }
    }
    state.metrics.disc_cache_miss.fetch_add(1, Relaxed);
    let ids: Vec<Uuid> = sqlx::query_scalar(SQL)
        .bind(c.lng)
        .bind(c.lat)
        .bind(c.filter_m as i32)
        .bind(c.gmax as i32)
        .bind(c.gmin as i32)
        .fetch_all(&state.pool)
        .await
        .ok()?;
    if ids.len() >= 5000 {
        return None;
    }
    if let Ok(raw) = serde_json::to_string(&ids) {
        let _ = redis.set(&key, &raw).await;
    }
    Some(ids)
}

/// Titik toko untuk peta: dibulatkan ke kisi `store_map_precision_m`; koordinat persis tidak pernah dikirim.
async fn map_cell(state: &AppState) -> Result<f64, AppError> {
    Ok(setting(state, "store_map_precision_m")
        .await?
        .as_f64()
        .unwrap_or(100.0))
}

fn map_point(r: &sqlx::postgres::PgRow, cell_m: f64) -> Value {
    let (lat, lng) = domain::geo::snap_to_grid(r.get("store_lat"), r.get("store_lng"), cell_m);
    json!({ "lat": lat, "lng": lng })
}

fn store_card(r: &sqlx::postgres::PgRow, m: &StoreMeta, distance_m: i64, cell_m: f64) -> Value {
    json!({
        "map_point": map_point(r, cell_m),
        "id": r.get::<Uuid, _>("store_id"),
        "name": r.get::<String, _>("store_name"),
        "distance_m": distance_m,
        "rating_avg": r.get::<Option<f64>, _>("rating_avg"),
        "rating_count": r.get::<i32, _>("rating_count"),
        "is_open": m.open,
        "offline": m.offline,
        "estimated_fee": m.fee,
        "min_order_amount": r.get::<i64, _>("min_order_amount"),
        "est_prep_minutes": r.get::<i32, _>("est_prep_minutes"),
    })
}

#[utoipa::path(
    get, path = "/api/v1/buyer/discover/stores", tag = "discovery",
    params(("lat" = f64, Query, description = "Lintang"), ("lng" = f64, Query, description = "Bujur"),
           ("radius_m" = Option<i64>, Query, description = "Salah satu buyer_radius_options_m"),
           ("q" = Option<String>, Query, description = "Cari nama toko/produk (min 2 huruf)"),
           ("sort" = Option<String>, Query, description = "distance atau rating")),
    responses((status = 200, description = "StoreCard[] terurut, keyset"), (status = 400, body = dto::ApiError),
              (status = 403, description = "FORBIDDEN_ROLE / MOCK_LOCATION_DETECTED", body = dto::ApiError),
              (status = 429, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn discover_stores(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Query(p): Query<Params>,
) -> Result<impl IntoResponse, AppError> {
    let auth = buyer(auth)?;
    rate_limit(&state, &auth).await?;
    let c = context(&state, &auth, &p).await?;
    let f = filters(&p, false)?;
    let offline_after = setting(&state, "seller_offline_after_min")
        .await?
        .as_i64()
        .unwrap_or(5);
    // Kunci: jarak (dibulatkan 10 m ke atas) atau rating menurun (dikali 100).
    let sql: &'static str = if f.sort == "rating" {
        stores_sql!("(-COALESCE(s.rating_avg, 0) * 100)::bigint + CASE WHEN s.demoted THEN 1000000000000 ELSE 0 END")
    } else {
        stores_sql!("(ceil(ST_Distance(s.location, me.p) / 10) * 10)::bigint + CASE WHEN s.demoted THEN 1000000000000 ELSE 0 END")
    };
    let cell = map_cell(&state).await?;
    let cands = candidates(&state, &c).await;
    let mut items = vec![];
    let mut cursor = f.cursor;
    let mut next = None;
    'fill: for _ in 0..6 {
        let rows = sqlx::query(sql)
            .bind(c.lng)
            .bind(c.lat)
            .bind(c.filter_m as i32)
            .bind(c.gmax as i32)
            .bind(c.gmin as i32)
            .bind(like(&f.q))
            .bind(f.q.clone())
            .bind(f.min_rating)
            .bind(f.categories.clone())
            .bind(cursor.map(|x| x.0))
            .bind(cursor.map(|x| x.1))
            .bind(f.limit * 3 + 1)
            .bind(cands.clone())
            .fetch_all(&state.pool)
            .await
            .map_err(db_err)?;
        let exhausted = (rows.len() as i64) <= f.limit * 3;
        for r in rows.iter().take((f.limit * 3) as usize) {
            let k: i64 = r.get("k");
            let id: Uuid = r.get("store_id");
            cursor = Some((k, id));
            let dist = round_up_10m(r.get::<f64, _>("dist"));
            let m = meta_of(&state, r, offline_after, dist).await?;
            if f.open_only && !m.open {
                continue;
            }
            if items.len() as i64 == f.limit {
                // masih ada baris berikutnya: kursor = baris terakhir yang dikirim
                next = items
                    .last()
                    .map(|(k, id, _): &(i64, Uuid, Value)| format!("{k}_{id}"));
                break 'fill;
            }
            items.push((k, id, store_card(r, &m, dist, cell)));
        }
        if exhausted {
            break;
        }
    }
    let data: Vec<Value> = items.into_iter().map(|(_, _, v)| v).collect();
    Ok(ok_page(data, next))
}

#[utoipa::path(
    get, path = "/api/v1/buyer/discover/products", tag = "discovery",
    params(("lat" = f64, Query, description = "Lintang"), ("lng" = f64, Query, description = "Bujur"),
           ("radius_m" = Option<i64>, Query, description = "Opsi radius"), ("q" = Option<String>, Query, description = "Cari"),
           ("sort" = Option<String>, Query, description = "distance, price_asc, price_desc, newest")),
    responses((status = 200, description = "ProductCard[]"), (status = 400, body = dto::ApiError),
              (status = 403, body = dto::ApiError), (status = 429, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn discover_products(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Query(p): Query<Params>,
) -> Result<impl IntoResponse, AppError> {
    let auth = buyer(auth)?;
    rate_limit(&state, &auth).await?;
    let c = context(&state, &auth, &p).await?;
    let f = filters(&p, true)?;
    let offline_after = setting(&state, "seller_offline_after_min")
        .await?
        .as_i64()
        .unwrap_or(5);
    let sql: &'static str = match f.sort.as_str() {
        "price_asc" => product_sql!("p.price", "$6::text IS NULL OR unaccent(p.name) ILIKE unaccent($6) OR word_similarity(unaccent($7), unaccent(p.name)) > 0.4 OR unaccent(s.name) ILIKE unaccent($6)"),
        "price_desc" => product_sql!("(-p.price)", "$6::text IS NULL OR unaccent(p.name) ILIKE unaccent($6) OR word_similarity(unaccent($7), unaccent(p.name)) > 0.4 OR unaccent(s.name) ILIKE unaccent($6)"),
        "newest" => product_sql!("(-(extract(epoch from p.created_at) * 1000000))::bigint", "$6::text IS NULL OR unaccent(p.name) ILIKE unaccent($6) OR word_similarity(unaccent($7), unaccent(p.name)) > 0.4 OR unaccent(s.name) ILIKE unaccent($6)"),
        _ => product_sql!("(ceil(ST_Distance(s.location, me.p) / 10) * 10)::bigint + CASE WHEN s.demoted THEN 1000000000000 ELSE 0 END", "$6::text IS NULL OR unaccent(p.name) ILIKE unaccent($6) OR word_similarity(unaccent($7), unaccent(p.name)) > 0.4 OR unaccent(s.name) ILIKE unaccent($6)"),
    };
    page_products(&state, &c, &f, sql, None, offline_after).await
}

async fn page_products(
    state: &AppState,
    c: &Ctx,
    f: &Filters,
    sql: &'static str,
    only_store: Option<Uuid>,
    offline_after: i64,
) -> Result<axum::Json<dto::Envelope<Vec<Value>>>, AppError> {
    let cell = map_cell(state).await?;
    let cands = candidates(state, c).await;
    let mut items: Vec<(i64, Uuid, Value)> = vec![];
    let mut cursor = f.cursor;
    let mut next = None;
    'fill: for _ in 0..6 {
        let rows = sqlx::query(sql)
            .bind(c.lng)
            .bind(c.lat)
            .bind(c.filter_m as i32)
            .bind(c.gmax as i32)
            .bind(c.gmin as i32)
            .bind(like(&f.q))
            .bind(f.q.clone())
            .bind(f.min_price)
            .bind(f.max_price)
            .bind(cursor.map(|x| x.0))
            .bind(cursor.map(|x| x.1))
            .bind(f.limit * 3 + 1)
            .bind(f.categories.clone())
            .bind(only_store)
            .bind(f.min_rating)
            .bind(cands.clone())
            .fetch_all(&state.pool)
            .await
            .map_err(db_err)?;
        let exhausted = (rows.len() as i64) <= f.limit * 3;
        for r in rows.iter().take((f.limit * 3) as usize) {
            let k: i64 = r.get("k");
            let id: Uuid = r.get("product_id");
            cursor = Some((k, id));
            let dist = round_up_10m(r.get::<f64, _>("dist"));
            let m = meta_of(state, r, offline_after, dist).await?;
            if f.open_only && !m.open {
                continue;
            }
            if items.len() as i64 == f.limit {
                next = items.last().map(|(k, id, _)| format!("{k}_{id}"));
                break 'fill;
            }
            let track: bool = r.get("track_stock");
            let stock: f64 = r.get("stock");
            items.push((
                k,
                id,
                json!({
                    "id": id,
                    "name": r.get::<String, _>("name"),
                    "price": r.get::<i64, _>("price"),
                    "unit": r.get::<String, _>("unit"),
                    "photo_media_id": r.get::<Option<Uuid>, _>("photo"),
                    "stock_hint": stock_hint(track, stock),
                    "store": { "id": r.get::<Uuid, _>("store_id"), "name": r.get::<String, _>("store_name"),
                               "is_open": m.open, "estimated_fee": m.fee,
                               "map_point": map_point(r, cell) },
                    "distance_m": dist,
                }),
            ));
        }
        if exhausted {
            break;
        }
    }
    Ok(ok_page(
        items.into_iter().map(|(_, _, v)| v).collect(),
        next,
    ))
}

/// "Tersisa N" bila stok dilacak dan ≤ 5 (BUY-DISC-04).
fn stock_hint(track: bool, stock: f64) -> Option<String> {
    (track && stock > 0.0 && stock <= 5.0).then(|| format!("Tersisa {}", trim(stock)))
}

fn trim(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

/// Toko eligible bagi titik pembeli (404 bila di luar radius efektif atau tidak ACTIVE).
async fn eligible_store(
    state: &AppState,
    c: &Ctx,
    id: Uuid,
) -> Result<(sqlx::postgres::PgRow, i64), AppError> {
    const SQL: &str = concat!(
        "SELECT ",
        store_cols!(),
        ", s.description, s.address_text, ST_Distance(s.location, me.p) AS dist \
         FROM stores s, ",
        me!(),
        " WHERE s.id = $6::uuid AND ",
        eligible!()
    );
    let row = sqlx::query(SQL)
        .bind(c.lng)
        .bind(c.lat)
        .bind(c.filter_m as i32)
        .bind(c.gmax as i32)
        .bind(c.gmin as i32)
        .bind(id)
        .fetch_optional(&state.pool)
        .await
        .map_err(db_err)?
        .ok_or_else(AppError::not_found)?;
    let dist = round_up_10m(row.get::<f64, _>("dist"));
    Ok((row, dist))
}

/// Detail toko/produk tidak memakai filter pembeli: cukup di dalam radius efektif toko.
async fn detail_ctx(state: &AppState, auth: &AuthBuyer, p: &Params) -> Result<Ctx, AppError> {
    let mut c = context(state, auth, p).await?;
    c.filter_m = c.gmax;
    Ok(c)
}

#[utoipa::path(
    get, path = "/api/v1/buyer/stores/{id}", tag = "discovery",
    params(("id" = Uuid, Path, description = "ID toko"), ("lat" = f64, Query, description = "Lintang"), ("lng" = f64, Query, description = "Bujur")),
    responses((status = 200, description = "Detail toko"), (status = 404, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn store_detail(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
    Query(p): Query<Params>,
) -> Result<impl IntoResponse, AppError> {
    let auth = buyer(auth)?;
    rate_limit(&state, &auth).await?;
    let c = detail_ctx(&state, &auth, &p).await?;
    let (row, dist) = eligible_store(&state, &c, id).await?;
    let offline_after = setting(&state, "seller_offline_after_min")
        .await?
        .as_i64()
        .unwrap_or(5);
    let m = meta_of(&state, &row, offline_after, dist).await?;
    let cell = map_cell(&state).await?;
    let slots = slots_of(&state, id).await?;
    let hours: Vec<Value> = slots
        .iter()
        .map(|s| json!({ "weekday": s.weekday, "open_minute": s.open, "close_minute": s.close }))
        .collect();
    let mut card = store_card(&row, &m, dist, cell);
    card["description"] = json!(row.get::<Option<String>, _>("description"));
    card["address_text"] = json!(row.get::<String, _>("address_text"));
    card["delivery_radius_m"] = json!(row.get::<i32, _>("delivery_radius_m"));
    card["hours"] = json!(hours);
    Ok(ok(card))
}

#[utoipa::path(
    get, path = "/api/v1/buyer/stores/{id}/products", tag = "discovery",
    params(("id" = Uuid, Path, description = "ID toko"), ("lat" = f64, Query, description = "Lintang"), ("lng" = f64, Query, description = "Bujur"),
           ("category_id" = Option<String>, Query, description = "Daftar ID dipisah koma"), ("q" = Option<String>, Query, description = "Cari")),
    responses((status = 200, description = "ProductCard[] toko"), (status = 404, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn store_products(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
    Query(p): Query<Params>,
) -> Result<impl IntoResponse, AppError> {
    let auth = buyer(auth)?;
    rate_limit(&state, &auth).await?;
    let c = detail_ctx(&state, &auth, &p).await?;
    eligible_store(&state, &c, id).await?;
    let f = filters(&p, true)?;
    let offline_after = setting(&state, "seller_offline_after_min")
        .await?
        .as_i64()
        .unwrap_or(5);
    let sql: &'static str = product_sql!(
        "(-(extract(epoch from p.created_at) * 1000000))::bigint",
        "$6::text IS NULL OR unaccent(p.name) ILIKE unaccent($6) OR word_similarity(unaccent($7), unaccent(p.name)) > 0.4"
    );
    page_products(&state, &c, &f, sql, Some(id), offline_after).await
}

#[utoipa::path(
    get, path = "/api/v1/buyer/products/{id}", tag = "discovery",
    params(("id" = Uuid, Path, description = "ID produk"), ("lat" = f64, Query, description = "Lintang"), ("lng" = f64, Query, description = "Bujur")),
    responses((status = 200, description = "ProductDetail + is_available"), (status = 404, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn product_detail(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
    Query(p): Query<Params>,
) -> Result<impl IntoResponse, AppError> {
    let auth = buyer(auth)?;
    rate_limit(&state, &auth).await?;
    let c = detail_ctx(&state, &auth, &p).await?;
    let r = sqlx::query(
        "SELECT store_id, name, description, price, unit::text AS unit, qty_step::float8 AS qty_step, min_qty::float8 AS min_qty, \
                max_qty_per_order::float8 AS max_qty_per_order, track_stock, stock::float8 AS stock, status::text AS status, \
                moderation_flag FROM products WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;
    let store: Uuid = r.get("store_id");
    let (srow, dist) = eligible_store(&state, &c, store).await?;
    let offline_after = setting(&state, "seller_offline_after_min")
        .await?
        .as_i64()
        .unwrap_or(5);
    let m = meta_of(&state, &srow, offline_after, dist).await?;
    let cell = map_cell(&state).await?;
    let track: bool = r.get("track_stock");
    let stock: f64 = r.get("stock");
    let status: String = r.get("status");
    let flagged: bool = r.get("moderation_flag");
    let available = status == "ACTIVE" && !flagged && (!track || stock > 0.0);
    let images: Vec<Uuid> = sqlx::query_scalar(
        "SELECT media_id FROM product_images WHERE product_id = $1 ORDER BY sort_order",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(ok(json!({
        "id": id,
        "name": r.get::<String, _>("name"),
        "description": r.get::<Option<String>, _>("description"),
        "price": r.get::<i64, _>("price"),
        "unit": r.get::<String, _>("unit"),
        "qty_step": r.get::<f64, _>("qty_step"),
        "min_qty": r.get::<f64, _>("min_qty"),
        "max_qty_per_order": r.get::<Option<f64>, _>("max_qty_per_order"),
        "images": images,
        "is_available": available,
        "stock_hint": stock_hint(track, stock),
        "store": store_card(&srow, &m, dist, cell),
    })))
}

#[utoipa::path(
    get, path = "/api/v1/buyer/stores/{id}/reviews", tag = "discovery",
    params(("id" = Uuid, Path, description = "ID toko"), ("cursor" = Option<String>, Query, description = "Kursor")),
    responses((status = 200, description = "Ulasan toko (baca saja)"), (status = 404, body = dto::ApiError)),
    security(("bearer" = []))
)]
pub async fn store_reviews(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    Path(id): Path<Uuid>,
    Query(p): Query<Params>,
) -> Result<impl IntoResponse, AppError> {
    let auth = buyer(auth)?;
    rate_limit(&state, &auth).await?;
    let after = match p.get("cursor").filter(|s| !s.is_empty()) {
        None => None,
        Some(c) => {
            let (ts, rid) = c.split_once('_').ok_or_else(invalid_cursor)?;
            Some((
                ts.parse::<i64>().map_err(|_| invalid_cursor())?,
                Uuid::parse_str(rid).map_err(|_| invalid_cursor())?,
            ))
        }
    };
    let exists: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM stores WHERE id = $1 AND status = 'ACTIVE'")
            .bind(id)
            .fetch_optional(&state.pool)
            .await
            .map_err(db_err)?;
    exists.ok_or_else(AppError::not_found)?;
    let rows = sqlx::query(
        "SELECT id, rating, comment, created_at, (extract(epoch from created_at) * 1000000)::bigint AS ts FROM reviews \
         WHERE store_id = $1 AND is_hidden = false \
           AND ($2::bigint IS NULL OR ((extract(epoch from created_at) * 1000000)::bigint, id) < ($2::bigint, $3::uuid)) \
         ORDER BY created_at DESC, id DESC LIMIT 21",
    )
    .bind(id)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let more = rows.len() > 20;
    let mut next = None;
    let mut items = vec![];
    for r in rows.iter().take(20) {
        let rid: Uuid = r.get("id");
        if more {
            next = Some(format!("{}_{}", r.get::<i64, _>("ts"), rid));
        }
        items.push(json!({
            "id": rid,
            "rating": r.get::<i16, _>("rating"),
            "comment": r.get::<Option<String>, _>("comment"),
            "created_at": r.get::<DateTime<Utc>, _>("created_at"),
        }));
    }
    Ok(ok_page(items, next))
}
