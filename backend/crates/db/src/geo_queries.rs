//! Query spasial discovery (FRD §5.3). Aturan `eligible` dua arah:
//! toko ACTIVE, dalam filter pembeli DAN dalam `LEAST(delivery_radius_m, radius_global_max_m)`.
//! Dua `ST_DWithin` memakai indeks GiST `stores_loc_gix`; urutan `(distance_m, id)` dengan keyset.

use sqlx::{FromRow, PgPool};
use uuid::Uuid;

/// Parameter: $1 lng, $2 lat, $3 filter pembeli (m), $4 global max (m),
/// $5/$6 kursor `(distance_m, id)` atau NULL, $7 batas baris.
pub const DISCOVER_STORES_SQL: &str = "\
WITH me AS (SELECT ST_SetSRID(ST_MakePoint($1::float8, $2::float8), 4326)::geography AS p), \
cand AS ( \
  SELECT s.id, s.name, ST_Distance(s.location, me.p)::int AS distance_m \
  FROM stores s, me \
  WHERE s.status = 'ACTIVE' \
    AND ST_DWithin(s.location, me.p, LEAST($3::int, $4::int)::float8) \
    AND ST_DWithin(s.location, me.p, LEAST(s.delivery_radius_m, $4::int)::float8) \
) \
SELECT id, name, distance_m FROM cand \
WHERE $5::int IS NULL OR (distance_m, id) > ($5::int, $6::uuid) \
ORDER BY distance_m, id \
LIMIT $7::bigint";

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct StoreHit {
    pub id: Uuid,
    pub name: String,
    pub distance_m: i32,
}

/// Toko yang eligible bagi titik `(lng, lat)`. `cursor` = `(distance_m, id)` baris terakhir halaman sebelumnya.
pub async fn discover_stores(
    pool: &PgPool,
    lng: f64,
    lat: f64,
    filter_m: i32,
    global_max_m: i32,
    cursor: Option<(i32, Uuid)>,
    limit: i64,
) -> Result<Vec<StoreHit>, sqlx::Error> {
    let (cursor_d, cursor_id) = match cursor {
        Some((d, id)) => (Some(d), Some(id)),
        None => (None, None),
    };
    sqlx::query_as::<_, StoreHit>(DISCOVER_STORES_SQL)
        .bind(lng)
        .bind(lat)
        .bind(filter_m)
        .bind(global_max_m)
        .bind(cursor_d)
        .bind(cursor_id)
        .bind(limit)
        .fetch_all(pool)
        .await
}
