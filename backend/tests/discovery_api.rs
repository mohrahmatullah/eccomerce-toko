//! discovery-radius: kelayakan dua arah, pencarian, filter, detail, validasi, RBAC lewat router sungguhan
//! (tanpa soket, tanpa Redis; DB sumber kebenaran). Pusat uji: -6.2000,106.8166.

use api::config::{AuthSettings, Config, NotifySettings};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use services::tokens::{hash_refresh_token, Audience};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

struct Rig {
    router: axum::Router,
    state: api::state::AppState,
}
struct Actor {
    id: Uuid,
    token: String,
}

fn rig(pool: &PgPool) -> Rig {
    let config = Config {
        database_url: String::new(),
        redis_url: None,
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        password_pepper: "p".into(),
        trust_proxy: false,
        cors_allowed_origins: vec![],
        metrics_basic_auth: None,
        enable_test_routes: false,
        tos_url: "https://example.test/tos".into(),
        auth: AuthSettings::insecure_for_tests(),
        notify: NotifySettings::default(),
    };
    let state = api::state::Inner::new(config, pool.clone(), None);
    Rig {
        router: api::app::router(state.clone()),
        state,
    }
}

async fn actor(r: &Rig, pool: &PgPool, role: &str, aud: Audience, pkg: &str) -> Actor {
    let tokens = services::tokens::TokenService::from_spec(
        &r.state.config.auth.jwt_signing_keys,
        &r.state.config.auth.jwt_current_kid,
        &r.state.config.auth.jwt_issuer,
    )
    .unwrap();
    let (uid, did) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query("INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES ($1, $2::user_role, $3, 'argon2id$x', 'Uji', 'ACTIVE')")
        .bind(uid).bind(role).bind(format!("+62812{:08}", uid.as_u128() % 100_000_000)).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, session_valid_after) VALUES ($1, $2, $3, 'android', $4, now() - interval '1 hour')")
        .bind(did).bind(uid).bind(format!("fp-{did}")).bind(pkg).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) VALUES (gen_random_uuid(), $1, $2, gen_random_uuid(), $3, $4, now() + interval '1 day')")
        .bind(uid).bind(did).bind(hash_refresh_token(&Uuid::new_v4().to_string())).bind(aud.as_str()).execute(pool).await.unwrap();
    let (token, _) = tokens
        .issue(chrono::Utc::now().timestamp(), uid, aud, role, pkg, did)
        .unwrap();
    Actor { id: uid, token }
}

const LAT: f64 = -6.2;
const LNG: f64 = 106.8166;

async fn buyer(r: &Rig, p: &PgPool) -> Actor {
    actor(r, p, "BUYER", Audience::Buyer, "com.daridanke.buyer").await
}

async fn get(r: &Rig, token: &str, app: &str, path: &str) -> (StatusCode, Value) {
    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header("x-app-id", app)
        .header("x-app-version", "1.0.0")
        .body(Body::empty())
        .unwrap();
    let res = r.router.clone().oneshot(req).await.unwrap();
    let st = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or_default())
}

async fn bget(r: &Rig, b: &Actor, path: &str) -> (StatusCode, Value) {
    get(r, &b.token, "com.daridanke.buyer", path).await
}

fn here(extra: &str) -> String {
    format!("lat={LAT}&lng={LNG}{extra}")
}

/// Toko `dist_m` meter di timur pusat uji.
async fn store_at(
    r: &Rig,
    pool: &PgPool,
    name: &str,
    dist_m: f64,
    radius: i32,
    status: &str,
) -> Uuid {
    let owner = actor(r, pool, "SELLER", Audience::Seller, "com.daridanke.seller").await;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual) \
         VALUES ($1,$2,$3,$4,'Jl. Uji 1', ST_Project(ST_SetSRID(ST_MakePoint($5,$6),4326)::geography, $7, radians(90))::geography, $8, $9::store_status, true)",
    )
    .bind(id).bind(owner.id).bind(name).bind(format!("s-{id}")).bind(LNG).bind(LAT).bind(dist_m).bind(radius).bind(status)
    .execute(pool).await.unwrap();
    id
}

async fn category(pool: &PgPool, name: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO categories (id, name, slug) VALUES ($1,$2,$3)")
        .bind(id)
        .bind(name)
        .bind(format!("k-{id}"))
        .execute(pool)
        .await
        .unwrap();
    id
}

#[allow(clippy::too_many_arguments)]
async fn product(
    pool: &PgPool,
    store: Uuid,
    cat: Uuid,
    name: &str,
    price: i64,
    track: bool,
    stock: f64,
    status: &str,
) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO products (id, store_id, category_id, name, price, unit, track_stock, stock, status) VALUES ($1,$2,$3,$4,$5,'kg',$6,$7::numeric,$8::product_status)")
        .bind(id).bind(store).bind(cat).bind(name).bind(price).bind(track).bind(stock.to_string()).bind(status).execute(pool).await.unwrap();
    id
}

fn names(v: &Value) -> Vec<String> {
    v["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrations = "../../migrations")]
async fn c01_c06_c08_c10_e02_e05_kelayakan_dua_arah_dan_ongkir(pool: PgPool) {
    let r = rig(&pool);
    let b = buyer(&r, &pool).await;
    let a = store_at(&r, &pool, "Toko A", 800.0, 3000, "ACTIVE").await;
    let _far = store_at(&r, &pool, "Toko B", 2000.0, 1000, "ACTIVE").await;
    let d = store_at(&r, &pool, "Toko D", 1500.0, 3000, "ACTIVE").await;
    let _susp = store_at(&r, &pool, "Toko E", 300.0, 3000, "SUSPENDED").await;
    let e = store_at(&r, &pool, "Toko F", 1234.0, 3000, "ACTIVE").await;
    sqlx::query("UPDATE stores SET fee_mode='TIERED', fee_tiers='[{\"up_to_m\":1000,\"fee\":0},{\"up_to_m\":3000,\"fee\":5000}]'::jsonb WHERE id = $1")
        .bind(d).execute(&pool).await.unwrap();
    let (st, v) = bget(
        &r,
        &b,
        &format!("/buyer/discover/stores?{}", here("&radius_m=5000")),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    // B (2000 m, radius 1000) dan E (suspend) tidak muncul; urut jarak naik
    assert_eq!(names(&v), ["Toko A", "Toko F", "Toko D"]);
    let rows = v["data"].as_array().unwrap();
    assert_eq!(rows[0]["distance_m"], 800);
    assert_eq!(
        rows[1]["distance_m"], 1240,
        "1234 m dibulatkan ke atas 10 m"
    );
    assert_eq!(rows[2]["estimated_fee"], 5000);
    // filter pembeli 1000 m: hanya A
    let (_, v) = bget(
        &r,
        &b,
        &format!("/buyer/discover/stores?{}", here("&radius_m=1000")),
    )
    .await;
    assert_eq!(names(&v), ["Toko A"]);
    // detail: di dalam radius efektif OK; toko jauh 404 (N01/M02)
    let (st, _) = bget(&r, &b, &format!("/buyer/stores/{a}?{}", here(""))).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = bget(&r, &b, &format!("/buyer/stores/{e}?{}", here(""))).await;
    assert_eq!(st, StatusCode::OK);
    let far: Uuid = sqlx::query_scalar("SELECT id FROM stores WHERE name = 'Toko B'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (st, v) = bget(&r, &b, &format!("/buyer/stores/{far}?{}", here(""))).await;
    assert_eq!(
        (st, v["error"]["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("NOT_FOUND"))
    );
    // E05: suspend setelah panggilan hangat langsung hilang (tanpa cache hasil)
    sqlx::query("UPDATE stores SET status='SUSPENDED' WHERE id = $1")
        .bind(a)
        .execute(&pool)
        .await
        .unwrap();
    let (_, v) = bget(
        &r,
        &b,
        &format!("/buyer/discover/stores?{}", here("&radius_m=5000")),
    )
    .await;
    assert!(!names(&v).contains(&"Toko A".to_owned()));
}

#[sqlx::test(migrations = "../../migrations")]
async fn n02_n06_n07_m01_m03_m04_validasi_dan_peran(pool: PgPool) {
    let r = rig(&pool);
    let b = buyer(&r, &pool).await;
    let bad = |path: String| {
        let (r, b) = (&r, &b);
        async move { bget(r, b, &path).await }
    };
    let (st, v) = bad(format!("/buyer/discover/stores?{}", here("&radius_m=7000"))).await;
    assert_eq!(
        (st, v["error"]["message"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Radius tidak tersedia."))
    );
    let (st, _) = bad(format!("/buyer/discover/stores?{}", here("&q=a"))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, v) = bad(format!(
        "/buyer/discover/products?{}",
        here("&min_price=9000&max_price=100")
    ))
    .await;
    assert_eq!(
        (st, v["error"]["message"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Harga minimum tidak boleh lebih besar dari maksimum.")
        )
    );
    let (st, _) = bad(format!("/buyer/discover/stores?{}", here("&limit=51"))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, v) = bad("/buyer/discover/stores?lat=35.68&lng=139.69".into()).await;
    assert_eq!(
        (st, v["error"]["message"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Lokasi di luar wilayah Indonesia.")
        )
    );
    let (st, v) = bad(format!("/buyer/discover/stores?{}", here("&cursor=rusak"))).await;
    assert_eq!(
        (st, v["error"]["message"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Cursor tidak valid."))
    );
    // N07: lokasi palsu diblokir dan dicatat
    let (st, v) = bad(format!("/buyer/discover/stores?{}", here("&is_mock=true"))).await;
    assert_eq!(
        (st, v["error"]["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("MOCK_LOCATION_DETECTED"))
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM gps_integrity_events WHERE user_id = $1")
        .bind(b.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
    // M01: token penjual; M04: tanpa token
    let s = actor(
        &r,
        &pool,
        "SELLER",
        Audience::Seller,
        "com.daridanke.seller",
    )
    .await;
    let (st, v) = get(
        &r,
        &s.token,
        "com.daridanke.seller",
        &format!("/buyer/discover/stores?{}", here("")),
    )
    .await;
    assert_eq!(
        (st, v["error"]["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("FORBIDDEN_ROLE"))
    );
    let (st, v) = get(
        &r,
        "",
        "com.daridanke.buyer",
        &format!("/buyer/discover/stores?{}", here("")),
    )
    .await;
    assert_eq!(
        (st, v["error"]["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("UNAUTHENTICATED"))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn c03_c04_c05_e03_e04_e06_m05_produk_pencarian_filter_detail(pool: PgPool) {
    let r = rig(&pool);
    let b = buyer(&r, &pool).await;
    let a = store_at(&r, &pool, "Toko A", 800.0, 3000, "ACTIVE").await;
    let closed = store_at(&r, &pool, "Toko Tutup", 500.0, 3000, "ACTIVE").await;
    sqlx::query("UPDATE stores SET is_open_manual = false WHERE id = $1")
        .bind(closed)
        .execute(&pool)
        .await
        .unwrap();
    let sayur = category(&pool, "Sayur").await;
    let tomat = product(&pool, a, sayur, "Tomat Segar", 18000, true, 3.0, "ACTIVE").await;
    let _murah = product(&pool, a, sayur, "Bayam", 5000, false, 0.0, "ACTIVE").await;
    let _habis = product(&pool, a, sayur, "Cabai", 40000, true, 0.0, "ACTIVE").await;
    let nonaktif = product(&pool, a, sayur, "Wortel", 9000, true, 10.0, "INACTIVE").await;
    let _tutup = product(
        &pool,
        closed,
        sayur,
        "Tomat Tutup",
        10000,
        true,
        10.0,
        "ACTIVE",
    )
    .await;
    // C03: typo "tomt" menemukan Tomat; M05: SQL di q tidak merusak data
    let (_, v) = bget(
        &r,
        &b,
        &format!("/buyer/discover/products?{}", here("&q=tomt")),
    )
    .await;
    assert!(names(&v).contains(&"Tomat Segar".to_owned()), "{v}");
    let (st, v) = bget(
        &r,
        &b,
        &format!(
            "/buyer/discover/products?{}",
            here("&q=x%27%3B%20DROP%20TABLE%20stores%3B--")
        ),
    )
    .await;
    assert_eq!((st, names(&v).len()), (StatusCode::OK, 0));
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM stores")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
    // E04: stok 0 hanya muncul bila tidak dilacak; nonaktif tidak muncul
    let (_, v) = bget(
        &r,
        &b,
        &format!("/buyer/discover/products?{}", here("&sort=price_asc")),
    )
    .await;
    assert_eq!(names(&v), ["Bayam", "Tomat Tutup", "Tomat Segar"]);
    // C04: filter harga + urutan turun
    let (_, v) = bget(
        &r,
        &b,
        &format!(
            "/buyer/discover/products?{}",
            here("&min_price=6000&sort=price_desc")
        ),
    )
    .await;
    assert_eq!(names(&v), ["Tomat Segar", "Tomat Tutup"]);
    // E03: open_only menyembunyikan toko tutup
    let (_, v) = bget(
        &r,
        &b,
        &format!(
            "/buyer/discover/products?{}",
            here("&open_only=true&sort=price_asc")
        ),
    )
    .await;
    assert_eq!(names(&v), ["Bayam", "Tomat Segar"]);
    // C05: detail "Tersisa 3"
    let (st, v) = bget(&r, &b, &format!("/buyer/products/{tomat}?{}", here(""))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["data"]["is_available"].as_bool(),
            v["data"]["stock_hint"].as_str()
        ),
        (Some(true), Some("Tersisa 3"))
    );
    // E06: produk dinonaktifkan -> tombol nonaktif (is_available=false)
    let (_, v) = bget(&r, &b, &format!("/buyer/products/{nonaktif}?{}", here(""))).await;
    assert_eq!(v["data"]["is_available"], false);
    // produk toko
    let (st, v) = bget(&r, &b, &format!("/buyer/stores/{a}/products?{}", here(""))).await;
    assert_eq!((st, names(&v).len()), (StatusCode::OK, 2));
}

#[sqlx::test(migrations = "../../migrations")]
async fn c09_keyset_25_toko_tanpa_duplikat_dan_ulasan(pool: PgPool) {
    let r = rig(&pool);
    let b = buyer(&r, &pool).await;
    let mut first = None;
    for i in 0..25 {
        let id = store_at(
            &r,
            &pool,
            &format!("Toko {i:02}"),
            100.0 + (i as f64) * 50.0,
            3000,
            "ACTIVE",
        )
        .await;
        first.get_or_insert(id);
    }
    let (_, p1) = bget(&r, &b, &format!("/buyer/discover/stores?{}", here(""))).await;
    assert_eq!(p1["data"].as_array().unwrap().len(), 20);
    let cur = p1["meta"]["next_cursor"]
        .as_str()
        .expect("ada halaman berikutnya")
        .to_owned();
    let (_, p2) = bget(
        &r,
        &b,
        &format!("/buyer/discover/stores?{}", here(&format!("&cursor={cur}"))),
    )
    .await;
    assert_eq!(p2["data"].as_array().unwrap().len(), 5);
    assert!(p2["meta"]["next_cursor"].is_null());
    let mut all = names(&p1);
    all.extend(names(&p2));
    let uniq: std::collections::HashSet<_> = all.iter().collect();
    assert_eq!((all.len(), uniq.len()), (25, 25));
    // ulasan: baca saja, yang disembunyikan tidak tampil
    let store = first.unwrap();
    let (st, v) = bget(&r, &b, &format!("/buyer/stores/{store}/reviews")).await;
    assert_eq!(
        (st, v["data"].as_array().map(Vec::len)),
        (StatusCode::OK, Some(0))
    );
}

fn rig_with(pool: &PgPool, redis: Option<cache::redis::RedisCache>) -> Rig {
    let r = rig(pool);
    let state = api::state::Inner::new(r.state.config.clone(), pool.clone(), redis);
    Rig {
        router: api::app::router(state.clone()),
        state,
    }
}

/// discovery-radius-3.5: cache kandidat `disc:*` hanya berisi ID; kelayakan dihitung ulang (E05), Redis mati tetap benar.
#[sqlx::test(migrations = "../../migrations")]
async fn cache_kandidat_hit_suspend_dalam_ttl_dan_redis_mati(pool: PgPool) {
    let url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into());
    let url = format!(
        "{}/7",
        url.trim_end_matches('/')
            .rsplit_once('/')
            .filter(|(h, _)| h.contains("://"))
            .map_or(url.trim_end_matches('/'), |(h, _)| h)
    );
    let redis = cache::redis::RedisCache::connect(&url).await.unwrap();
    redis.flush_db().await.unwrap();
    let r = rig_with(&pool, Some(redis.clone()));
    let b = buyer(&r, &pool).await;
    let a = store_at(&r, &pool, "Toko A", 800.0, 3000, "ACTIVE").await;
    let _c = store_at(&r, &pool, "Toko C", 900.0, 3000, "ACTIVE").await;
    let path = format!("/buyer/discover/stores?{}", here("&radius_m=3000"));
    let (_, v) = bget(&r, &b, &path).await;
    assert_eq!(names(&v), ["Toko A", "Toko C"]);
    let (_, v) = bget(&r, &b, &path).await;
    assert_eq!(names(&v).len(), 2);
    use std::sync::atomic::Ordering::Relaxed;
    assert_eq!(
        (
            r.state.metrics.disc_cache_miss.load(Relaxed),
            r.state.metrics.disc_cache_hit.load(Relaxed)
        ),
        (1, 1)
    );
    // yang tersimpan hanya ID (tanpa nama, jarak, atau harga)
    let keys = redis.scan_all().await.unwrap();
    let disc: Vec<_> = keys.iter().filter(|k| k.0.starts_with("disc:")).collect();
    assert_eq!(disc.len(), 1, "{keys:?}");
    assert!(
        !disc[0].2.contains("Toko") && !disc[0].2.contains("distance"),
        "{}",
        disc[0].2
    );
    // E05: suspend dalam TTL, cache masih hangat -> langsung hilang
    sqlx::query("UPDATE stores SET status='SUSPENDED' WHERE id = $1")
        .bind(a)
        .execute(&pool)
        .await
        .unwrap();
    let (_, v) = bget(&r, &b, &path).await;
    assert_eq!(names(&v), ["Toko C"]);
    // Redis mati: tetap benar (hitung dari DB)
    let down = rig_with(&pool, Some(cache::redis::RedisCache::disconnected()));
    let (st, v) = bget(&down, &b, &path).await;
    assert_eq!((st, names(&v)), (StatusCode::OK, vec!["Toko C".to_owned()]));
}

/// discovery-radius-1.1: indeks spasial dan trigram ada dan dipakai planner untuk ST_DWithin.
#[sqlx::test(migrations = "../../migrations")]
async fn indeks_discovery_ada_dan_dipakai(pool: PgPool) {
    for idx in [
        "stores_loc_gix",
        "stores_name_trgm",
        "products_name_trgm",
        "products_store_status_idx",
    ] {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_indexes WHERE indexname = $1")
            .bind(idx)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 1, "indeks {idx} harus ada");
    }
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SET LOCAL enable_seqscan = off")
        .execute(&mut *tx)
        .await
        .unwrap();
    let plan: Vec<String> = sqlx::query_scalar(
        "EXPLAIN SELECT id FROM stores WHERE ST_DWithin(location, ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography, 3000)",
    )
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    assert!(plan.join("\n").contains("stores_loc_gix"), "{plan:?}");
}

/// discovery-radius-3.3: unaccent (tanpa aksen menemukan "Café") dan urutan terbaru.
#[sqlx::test(migrations = "../../migrations")]
async fn unaccent_dan_urutan_terbaru(pool: PgPool) {
    let r = rig(&pool);
    let b = buyer(&r, &pool).await;
    let s = store_at(&r, &pool, "Toko A", 300.0, 3000, "ACTIVE").await;
    let k = category(&pool, "Minuman").await;
    let _lama = product(&pool, s, k, "Kopi Lama", 10000, true, 5.0, "ACTIVE").await;
    sqlx::query("UPDATE products SET created_at = now() - interval '2 days'")
        .execute(&pool)
        .await
        .unwrap();
    let _cafe = product(&pool, s, k, "Café Susu", 20000, true, 5.0, "ACTIVE").await;
    let (_, v) = bget(
        &r,
        &b,
        &format!("/buyer/discover/products?{}", here("&q=cafe")),
    )
    .await;
    assert_eq!(names(&v), ["Café Susu"]);
    let (_, v) = bget(
        &r,
        &b,
        &format!("/buyer/discover/products?{}", here("&sort=newest")),
    )
    .await;
    assert_eq!(names(&v), ["Café Susu", "Kopi Lama"]);
}

/// discovery-radius-3.7: 60/menit per pengguna; permintaan ke-61 dalam lonjakan -> 429 + Retry-After.
#[sqlx::test(migrations = "../../migrations")]
async fn batas_laju_60_per_menit(pool: PgPool) {
    let url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into());
    let redis = cache::redis::RedisCache::connect(&format!("{}/8", url.trim_end_matches('/')))
        .await
        .unwrap();
    redis.flush_db().await.unwrap();
    let r = rig_with(&pool, Some(redis));
    let b = buyer(&r, &pool).await;
    let path = format!("/buyer/discover/stores?{}", here(""));
    let mut limited = None;
    for i in 1..=80 {
        let req = Request::builder()
            .method("GET")
            .uri(format!("/api/v1{path}"))
            .header("authorization", format!("Bearer {}", b.token))
            .header("x-app-id", "com.daridanke.buyer")
            .header("x-app-version", "1.0.0")
            .body(Body::empty())
            .unwrap();
        let res = r.router.clone().oneshot(req).await.unwrap();
        if res.status() == StatusCode::TOO_MANY_REQUESTS {
            assert!(res.headers().contains_key("retry-after"));
            limited = Some(i);
            break;
        }
    }
    let n = limited.expect("harus ada 429");
    assert!((55..=70).contains(&n), "dibatasi pada permintaan ke-{n}");
}

async fn dist_between(pool: &PgPool, a: (f64, f64), b: (f64, f64)) -> f64 {
    sqlx::query_scalar(
        "SELECT ST_Distance(ST_SetSRID(ST_MakePoint($2,$1),4326)::geography, ST_SetSRID(ST_MakePoint($4,$3),4326)::geography)",
    )
    .bind(a.0).bind(a.1).bind(b.0).bind(b.1)
    .fetch_one(pool).await.unwrap()
}

fn point(v: &Value) -> (f64, f64) {
    (v["lat"].as_f64().unwrap(), v["lng"].as_f64().unwrap())
}

/// mobile-maps C05, N01, N02: `map_point` dibulatkan, deterministik, tanpa koordinat persis, hanya toko eligible.
#[sqlx::test(migrations = "../../migrations")]
async fn mobile_maps_c05_n01_n02_map_point_dibulatkan(pool: PgPool) {
    let r = rig(&pool);
    let b = buyer(&r, &pool).await;
    let a = store_at(&r, &pool, "Toko Peta", 800.0, 3000, "ACTIVE").await;
    let _susp = store_at(&r, &pool, "Toko Skors", 300.0, 3000, "SUSPENDED").await;
    let _far = store_at(&r, &pool, "Toko Jauh", 2000.0, 1000, "ACTIVE").await;
    let exact: (f64, f64) = sqlx::query_as(
        "SELECT ST_Y(location::geometry), ST_X(location::geometry) FROM stores WHERE id = $1",
    )
    .bind(a)
    .fetch_one(&pool)
    .await
    .unwrap();

    let (st, v) = bget(
        &r,
        &b,
        &format!("/buyer/discover/stores?{}", here("&radius_m=5000")),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        names(&v),
        ["Toko Peta"],
        "N02: suspend dan di luar radius tidak muncul"
    );
    let card = &v["data"][0];
    let mp = point(&card["map_point"]);
    assert_ne!(mp, exact, "C05: bukan titik persis");
    assert!(
        dist_between(&pool, exact, mp).await < 75.0,
        "C05: dalam setengah diagonal sel 100 m"
    );
    let raw = card.to_string();
    for k in ["\"lat\"", "\"lng\"", "location", "coordinates"] {
        assert!(
            raw.matches(k).count() <= if k.starts_with("\"l") { 2 } else { 0 },
            "C05: bocor {k} di {raw}"
        );
    }
    assert_eq!(
        raw.matches(&format!("{:.6}", exact.0)).count(),
        0,
        "koordinat persis bocor"
    );

    // N01: titik pembeli lain, hasil map_point identik
    let (_, v2) = bget(
        &r,
        &b,
        &format!(
            "/buyer/discover/stores?lat={}&lng={}&radius_m=5000",
            LAT + 0.001,
            LNG + 0.001
        ),
    )
    .await;
    assert_eq!(
        v2["data"][0]["map_point"], card["map_point"],
        "N01: tanpa jitter"
    );

    // kartu produk: pin toko pemilik
    let cat = category(&pool, "Sayur").await;
    product(&pool, a, cat, "Tomat", 5000, false, 0.0, "ACTIVE").await;
    let (_, pv) = bget(
        &r,
        &b,
        &format!(
            "/buyer/discover/products?{}",
            here("&q=tomat&radius_m=5000")
        ),
    )
    .await;
    assert_eq!(pv["data"][0]["store"]["map_point"], card["map_point"]);

    // setting kisi dihormati
    sqlx::query("UPDATE system_settings SET value = '500' WHERE key = 'store_map_precision_m'")
        .execute(&pool)
        .await
        .unwrap();
    let (_, v3) = bget(
        &r,
        &b,
        &format!("/buyer/discover/stores?{}", here("&radius_m=5000")),
    )
    .await;
    let mp3 = point(&v3["data"][0]["map_point"]);
    assert!(dist_between(&pool, exact, mp3).await < 375.0);
}
