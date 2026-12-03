//! Change platform-foundation, tugas 1.9: `discover_stores` (skenario E02 dan E03).
//! Aturan `eligible` dua arah (FRD §5.3): dalam filter pembeli DAN dalam
//! `LEAST(delivery_radius_m, radius_global_max_m)` toko; urut `(distance_m, id)`; keyset.

mod common;

use common::exec;
use db::geo_queries::{discover_stores, StoreHit, DISCOVER_STORES_SQL};
use sqlx::migrate::Migrator;
use sqlx::{PgPool, Row};
use uuid::Uuid;

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// Titik pembeli di pusat Jakarta.
const LNG: f64 = 106.8272;
const LAT: f64 = -6.1754;

/// Toko `n` pada jarak `dist_m` tepat di utara pembeli.
async fn add_store(pool: &PgPool, n: u32, status: &str, radius_m: i32, dist_m: f64) {
    exec(
        pool,
        &format!(
            "INSERT INTO users (id, role, phone_e164, password_hash, full_name) \
             VALUES ('00000000-0000-0000-0002-{n:012}', 'SELLER', '+62813{n:08}', 'h', 'Penjual {n}')"
        ),
    )
    .await
    .unwrap();
    exec(
        pool,
        &format!(
            "INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status) \
             VALUES ('00000000-0000-0000-0003-{n:012}', '00000000-0000-0000-0002-{n:012}', 'Toko {n}', 'toko-{n}', 'Jl. Uji', \
                     ST_Project(ST_SetSRID(ST_MakePoint({LNG}, {LAT}), 4326)::geography, {dist_m}, 0), {radius_m}, '{status}')"
        ),
    )
    .await
    .unwrap();
}

fn names(hits: &[StoreHit]) -> Vec<&str> {
    hits.iter().map(|h| h.name.as_str()).collect()
}

/// platform-foundation-E02: toko di luar salah satu radius tidak muncul.
#[sqlx::test(migrations = false)]
async fn e02_store_outside_either_radius_is_excluded(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    add_store(&pool, 1, "ACTIVE", 3000, 2000.0).await; // dalam keduanya: muncul
    add_store(&pool, 2, "ACTIVE", 3000, 4000.0).await; // di luar radius toko (3000): tidak
    add_store(&pool, 3, "ACTIVE", 8000, 4000.0).await; // dalam keduanya: muncul
    add_store(&pool, 4, "ACTIVE", 8000, 6000.0).await; // di luar filter pembeli (5000): tidak
    add_store(&pool, 5, "SUSPENDED", 3000, 1000.0).await; // bukan ACTIVE: tidak
    add_store(&pool, 6, "ACTIVE", 8000, 5500.0).await; // radius toko 8000 tetapi global max 5000: tidak

    let hits = discover_stores(&pool, LNG, LAT, 5000, 5000, None, 20)
        .await
        .unwrap();
    assert_eq!(
        names(&hits),
        ["Toko 1", "Toko 3"],
        "hanya toko yang eligible dua arah"
    );
    assert!(
        (hits[0].distance_m - 2000).abs() <= 2,
        "jarak {}",
        hits[0].distance_m
    );
    assert!(
        (hits[1].distance_m - 4000).abs() <= 2,
        "jarak {}",
        hits[1].distance_m
    );
    assert!(hits[0].distance_m <= hits[1].distance_m, "terurut naik");

    // filter 10000 tetapi global max 5000: toko 4 (6000 m) tetap tidak muncul
    let wide = discover_stores(&pool, LNG, LAT, 10_000, 5000, None, 20)
        .await
        .unwrap();
    assert_eq!(names(&wide), ["Toko 1", "Toko 3"]);

    // filter 1000: tidak ada
    assert!(discover_stores(&pool, LNG, LAT, 1000, 5000, None, 20)
        .await
        .unwrap()
        .is_empty());
}

/// Paginasi keyset `(distance_m, id)`: tanpa duplikat dan tanpa terlewat, termasuk jarak sama.
#[sqlx::test(migrations = false)]
async fn keyset_pagination_is_stable_with_ties(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    for (n, d) in [
        (1, 500.0),
        (2, 1000.0),
        (3, 1000.0),
        (4, 1000.0),
        (5, 1500.0),
    ] {
        add_store(&pool, n, "ACTIVE", 5000, d).await;
    }
    let all = discover_stores(&pool, LNG, LAT, 5000, 10_000, None, 50)
        .await
        .unwrap();
    assert_eq!(all.len(), 5);

    let mut seen: Vec<Uuid> = vec![];
    let mut cursor: Option<(i32, Uuid)> = None;
    for _ in 0..10 {
        let page = discover_stores(&pool, LNG, LAT, 5000, 10_000, cursor, 2)
            .await
            .unwrap();
        if page.is_empty() {
            break;
        }
        cursor = page.last().map(|h| (h.distance_m, h.id));
        seen.extend(page.iter().map(|h| h.id));
    }
    let expected: Vec<Uuid> = all.iter().map(|h| h.id).collect();
    assert_eq!(
        seen, expected,
        "halaman berurutan = hasil penuh, tanpa duplikat/terlewat"
    );
}

/// platform-foundation-E03: rencana kueri memakai indeks GiST pada 5.000 toko.
#[sqlx::test(migrations = false)]
async fn e03_plan_uses_gist_index_with_5000_stores(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    exec(
        &pool,
        "INSERT INTO users (id, role, phone_e164, password_hash, full_name) \
         SELECT gen_random_uuid(), 'SELLER', '+62814' || lpad(g::text, 8, '0'), 'h', 'Penjual' FROM generate_series(1, 5000) g",
    )
    .await
    .unwrap();
    // sebar di kotak ~60 km x 60 km di sekitar pembeli
    exec(
        &pool,
        &format!(
            "INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status) \
             SELECT gen_random_uuid(), u.id, 'Toko ' || u.rn, 'toko-' || u.rn, 'Jl. Uji', \
                    ST_SetSRID(ST_MakePoint({LNG} + (random() - 0.5) * 0.6, {LAT} + (random() - 0.5) * 0.6), 4326)::geography, \
                    3000, 'ACTIVE' \
             FROM (SELECT id, row_number() OVER () AS rn FROM users) u"
        ),
    )
    .await
    .unwrap();
    exec(&pool, "ANALYZE stores").await.unwrap();

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM stores")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 5000);

    let explain = format!("EXPLAIN {DISCOVER_STORES_SQL}");
    let rows = sqlx::query(sqlx::AssertSqlSafe(explain))
        .bind(LNG)
        .bind(LAT)
        .bind(3000_i32)
        .bind(5000_i32)
        .bind(Option::<i32>::None)
        .bind(Option::<Uuid>::None)
        .bind(21_i64)
        .fetch_all(&pool)
        .await
        .unwrap();
    let plan: String = rows
        .iter()
        .map(|r| r.get::<String, _>(0))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        plan.contains("stores_loc_gix"),
        "rencana harus memakai stores_loc_gix:\n{plan}"
    );
    assert!(
        !plan.contains("Seq Scan on stores"),
        "tidak boleh seq scan penuh:\n{plan}"
    );

    // hasil nyata tetap benar dan terurut
    let hits = discover_stores(&pool, LNG, LAT, 3000, 5000, None, 21)
        .await
        .unwrap();
    assert!(hits
        .windows(2)
        .all(|w| (w[0].distance_m, w[0].id) <= (w[1].distance_m, w[1].id)));
    assert!(hits.iter().all(|h| h.distance_m <= 3000));
}
