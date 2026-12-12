//! order-lifecycle-handover: T2–T13, T15, PIN, privasi, chat, admin, realtime, IDOR/RBAC lewat router sungguhan.
//! Pesanan disemai langsung (status dan tenggat dapat dimundurkan lewat SQL) sehingga tidak perlu menggeser jam.
//! Pusat uji (alamat antar): -6.2000,106.8166; toko 1 km di timur.

use api::config::{AuthSettings, Config, NotifySettings};
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use services::tokens::{hash_refresh_token, Audience};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const LAT: f64 = -6.2;
const LNG: f64 = 106.8166;
const BUYER_APP: &str = "com.daridanke.buyer";
const SELLER_APP: &str = "com.daridanke.seller";

struct Rig {
    router: axum::Router,
    state: api::state::AppState,
    redis: Option<cache::redis::RedisCache>,
}
struct Actor {
    id: Uuid,
    token: String,
}

async fn rig_with(pool: &PgPool, with_redis: bool) -> Rig {
    let redis = if with_redis {
        let url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into());
        Some(
            cache::redis::RedisCache::connect(&format!("{}/10", url.trim_end_matches('/')))
                .await
                .unwrap(),
        )
    } else {
        None
    };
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
    let state = api::state::Inner::new(config, pool.clone(), redis.clone());
    Rig {
        router: api::app::router(state.clone()),
        state,
        redis,
    }
}

async fn rig(pool: &PgPool) -> Rig {
    rig_with(pool, true).await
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

async fn buyer(r: &Rig, p: &PgPool) -> Actor {
    let b = actor(r, p, "BUYER", Audience::Buyer, BUYER_APP).await;
    sqlx::query("INSERT INTO buyer_profiles (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(b.id)
        .execute(p)
        .await
        .unwrap();
    sqlx::query("UPDATE devices SET fcm_token = 'fcm-pembeli' WHERE user_id = $1")
        .bind(b.id)
        .execute(p)
        .await
        .unwrap();
    b
}

async fn call(
    r: &Rig,
    method: &str,
    path: &str,
    token: &str,
    app: &str,
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header("x-app-id", app)
        .header("x-app-version", "1.0.0")
        .header("x-integrity-token", "STUB-OK");
    let body = match body {
        Some(b) => {
            req = req.header("content-type", "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let res = r
        .router
        .clone()
        .oneshot(req.body(body).unwrap())
        .await
        .unwrap();
    let (st, h) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, h, serde_json::from_slice(&bytes).unwrap_or_default())
}

async fn b(r: &Rig, a: &Actor, m: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    let (s, _, v) = call(r, m, path, &a.token, BUYER_APP, body).await;
    (s, v)
}
async fn s(r: &Rig, a: &Actor, m: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    // Uji berpindah titik dalam hitungan milidetik: buang fix terakhir agar cek kecepatan tidak menuduh mock.
    if let Some(redis) = &r.redis {
        let _ = redis
            .del(&cache::keys::gps_last(&cache::keys::Digest::of(
                &a.id.to_string(),
            )))
            .await;
    }
    let (s, _, v) = call(r, m, path, &a.token, SELLER_APP, body).await;
    (s, v)
}
fn code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("")
}

fn gps(lat: f64, lng: f64, mock: bool) -> Value {
    json!({ "lat": lat, "lng": lng, "accuracy_m": 6.0, "is_mock": mock, "provider": "fused",
            "captured_at": chrono::Utc::now().to_rfc3339() })
}

/// Titik `m` meter di timur pusat (garis lurus; cukup akurat untuk uji jarak).
fn east(m: f64) -> (f64, f64) {
    (LAT, LNG + m / (111_320.0 * LAT.to_radians().cos()))
}

struct World {
    seller: Actor,
    store: Uuid,
    cat: Uuid,
}

async fn world(r: &Rig, pool: &PgPool) -> World {
    let seller = actor(r, pool, "SELLER", Audience::Seller, SELLER_APP).await;
    let (store, cat) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query("INSERT INTO categories (id, name, slug) VALUES ($1,'Sayur',$2)")
        .bind(cat)
        .bind(format!("k-{cat}"))
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount) \
         VALUES ($1,$2,'Toko Uji',$3,'Jl. Uji 1', ST_Project(ST_SetSRID(ST_MakePoint($4,$5),4326)::geography, 1000, radians(90))::geography, 3000, 'ACTIVE', true, 'FLAT', 3000, 15000)",
    )
    .bind(store).bind(seller.id).bind(format!("s-{store}")).bind(LNG).bind(LAT)
    .execute(pool).await.unwrap();
    sqlx::query("UPDATE devices SET fcm_token = 'fcm-uji' WHERE user_id = $1")
        .bind(seller.id)
        .execute(pool)
        .await
        .unwrap();
    World { seller, store, cat }
}

async fn product(pool: &PgPool, w: &World, stock: f64, track: bool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO products (id, store_id, category_id, name, price, unit, qty_step, min_qty, track_stock, stock, status) VALUES ($1,$2,$3,'Tomat',18000,'kg',0.5,0.5,$4,$5::numeric,'ACTIVE')")
        .bind(id).bind(w.store).bind(w.cat).bind(track).bind(stock.to_string()).execute(pool).await.unwrap();
    id
}

async fn stock(pool: &PgPool, p: Uuid) -> f64 {
    sqlx::query_scalar("SELECT stock::float8 FROM products WHERE id = $1")
        .bind(p)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Pesanan 2 kg tomat (36.000 + ongkir 3.000) dengan status awal; `deducted` = stok sudah dikurangi.
async fn order(
    pool: &PgPool,
    w: &World,
    buyer: &Actor,
    prod: Uuid,
    status: &str,
    deducted: bool,
) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, \
            recipient_name, recipient_phone, address_text, delivery_point, buyer_gps_point, store_point_snapshot, \
            store_radius_snapshot_m, distance_m, idempotency_key, expires_at, \
            accepted_at, dispatch_deadline_at, seller_phone_revealed) \
         VALUES ($1, $2, $3, $4, $5, $6::order_status, 36000, 3000, 39000, 'Budi', '+628123456789', 'Jl. Melati 12', \
            ST_SetSRID(ST_MakePoint($7,$8),4326)::geography, ST_SetSRID(ST_MakePoint($7,$8),4326)::geography, \
            (SELECT location FROM stores WHERE id = $5), 3000, 1000, gen_random_uuid(), now() + interval '10 minutes', \
            CASE WHEN $6 = 'PENDING_SELLER' THEN NULL ELSE now() END, \
            CASE WHEN $6 IN ('ACCEPTED','PREPARING') THEN now() + interval '90 minutes' END, $6 <> 'PENDING_SELLER')",
    )
    .bind(id)
    .bind(format!("DDK-20261206-{}", &id.to_string()[..4]))
    .bind(id.to_string()[..8].to_owned())
    .bind(buyer.id)
    .bind(w.store)
    .bind(status)
    .bind(LNG)
    .bind(LAT)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO order_items (id, order_id, product_id, product_name, unit, unit_price, qty, line_total, stock_deducted) VALUES (gen_random_uuid(), $1, $2, 'Tomat', 'kg', 18000, 2, 36000, $3 AND (SELECT track_stock FROM products WHERE id = $2))")
        .bind(id).bind(prod).bind(deducted).execute(pool).await.unwrap();
    if deducted {
        sqlx::query("UPDATE products SET stock = stock - 2 WHERE id = $1 AND track_stock")
            .bind(prod)
            .execute(pool)
            .await
            .unwrap();
    }
    id
}

async fn status(pool: &PgPool, id: Uuid) -> (String, i32) {
    sqlx::query_as("SELECT status::text, version FROM orders WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn n(pool: &PgPool, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Pesanan PREPARING lalu dispatch dari toko; mengembalikan (order, pin dari sisi pembeli).
async fn out_for_delivery(
    r: &Rig,
    pool: &PgPool,
    w: &World,
    bu: &Actor,
    prod: Uuid,
) -> (Uuid, String) {
    let id = order(pool, w, bu, prod, "PREPARING", true).await;
    let (st, v) = s(
        r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{id}/dispatch"),
        Some(json!({"gps": gps(LAT, LNG + 0.009, false)})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (st, v) = b(r, bu, "GET", &format!("/buyer/orders/{id}/handover"), None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    (id, v["data"]["pin"].as_str().unwrap().to_owned())
}

async fn verified_media(pool: &PgPool, owner: Uuid, purpose: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes, sha256, is_private, verified_at) VALUES ($1,$2,$3,$4,'image/jpeg',1000,'\\x00'::bytea,true,now())")
        .bind(id).bind(owner).bind(purpose).bind(format!("k/{id}")).execute(pool).await.unwrap();
    id
}

// ======================================================================== T2

#[sqlx::test(migrations = "../../migrations")]
async fn t2_accept_mengurangi_stok_membuka_nomor_dan_menjadwalkan_job(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let id = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;

    // M04: sebelum ACCEPTED nomor dan alamat tersembunyi
    let (st, v) = s(&r, &w.seller, "GET", &format!("/seller/orders/{id}"), None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(
        v["data"].get("recipient_phone").is_none() && v["data"].get("address_text").is_none(),
        "{v}"
    );
    assert!(v["data"]["address_summary"].is_string());
    // mobile-maps C10: titik antar tidak keluar sebelum ACCEPTED (peta penjual hanya menampilkan jarak)
    assert!(v["data"].get("delivery_point").is_none(), "{v}");
    assert!(v["data"]["recipient_phone_masked"]
        .as_str()
        .unwrap()
        .contains("****"));

    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{id}/accept"),
        Some(json!({"version": 1})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["data"]["status"].as_str(), v["data"]["version"].as_i64()),
        (Some("ACCEPTED"), Some(2))
    );
    assert_eq!(stock(&pool, p).await, 8.0);
    assert_eq!(n(&pool, "SELECT count(*) FROM order_status_history WHERE order_id = $1 AND to_status = 'ACCEPTED' AND actor = 'SELLER'", id).await, 1);
    let secs: f64 = sqlx::query_scalar("SELECT extract(epoch FROM dispatch_deadline_at - accepted_at)::float8 FROM orders WHERE id = $1").bind(id).fetch_one(&pool).await.unwrap();
    assert!((secs - 5400.0).abs() < 2.0, "{secs}");
    assert_eq!(n(&pool, "SELECT count(*) FROM jobs WHERE job_type = 'AUTO_CANCEL_NOT_DISPATCHED' AND payload->>'order_id' = $1::text", id).await, 1);
    // nomor terbuka setelah ACCEPTED
    let (_, v) = s(&r, &w.seller, "GET", &format!("/seller/orders/{id}"), None).await;
    assert_eq!(v["data"]["recipient_phone"], "+628123456789");
    assert_eq!(v["data"]["address_text"], "Jl. Melati 12");
    let dp = &v["data"]["delivery_point"];
    assert!(
        dp["lat"].is_f64() && dp["lng"].is_f64(),
        "mobile-maps C10: titik antar sejak ACCEPTED: {dp}"
    );
    // mobile-maps C07: pembeli melihat titik antar miliknya sendiri
    let (st, bv) = b(&r, &bu, "GET", &format!("/buyer/orders/{id}"), None).await;
    assert_eq!(st, StatusCode::OK, "{bv}");
    assert!(bv["data"]["delivery_point"]["lat"].is_f64(), "{bv}");
    // pembeli diberi tahu lewat outbox
    assert!(n(&pool, "SELECT count(*) FROM notification_outbox WHERE order_id = $1 AND template = 'status_pesanan_pembeli'", id).await >= 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn t2_stok_kurang_versi_basi_dan_lewat_batas(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 1.0, true).await;
    let id = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    let path = format!("/seller/orders/{id}/accept");

    let (st, v) = s(&r, &w.seller, "POST", &path, Some(json!({"version": 1}))).await;
    assert_eq!(
        (st, code(&v), v["error"]["message"].as_str()),
        (
            StatusCode::CONFLICT,
            "INSUFFICIENT_STOCK",
            Some("Stok tidak mencukupi.")
        )
    );
    assert_eq!(status(&pool, id).await, ("PENDING_SELLER".into(), 1));
    assert_eq!(stock(&pool, p).await, 1.0, "stok tak berubah");

    sqlx::query("UPDATE products SET stock = 10 WHERE id = $1")
        .bind(p)
        .execute(&pool)
        .await
        .unwrap();
    let (st, v) = s(&r, &w.seller, "POST", &path, Some(json!({"version": 7}))).await;
    assert_eq!((st, code(&v)), (StatusCode::CONFLICT, "VERSION_CONFLICT"));
    let (st, v) = s(&r, &w.seller, "POST", &path, Some(json!({"version": "1"}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );

    sqlx::query("UPDATE orders SET expires_at = now() - interval '2 seconds' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (st, v) = s(&r, &w.seller, "POST", &path, Some(json!({"version": 1}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION")
    );
    assert_eq!(status(&pool, id).await.0, "PENDING_SELLER");
}

#[sqlx::test(migrations = "../../migrations")]
async fn accept_ganda_dan_stok_terakhir_aman_dari_balapan(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let id = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    let path = format!("/seller/orders/{id}/accept");
    let (a, c) = tokio::join!(
        s(&r, &w.seller, "POST", &path, Some(json!({"version": 1}))),
        s(&r, &w.seller, "POST", &path, Some(json!({"version": 1})))
    );
    let mut codes = vec![a.0.as_u16(), c.0.as_u16()];
    codes.sort();
    assert_eq!(codes, [200, 409], "{a:?} {c:?}");
    let loser = if a.0 == StatusCode::OK { &c.1 } else { &a.1 };
    assert!(["VERSION_CONFLICT", "INVALID_STATE_TRANSITION"].contains(&code(loser)));
    assert_eq!(stock(&pool, p).await, 8.0, "stok hanya dikurangi sekali");

    // dua pesanan qty 2 untuk stok 3: tepat satu menang, stok >= 0
    let p2 = product(&pool, &w, 3.0, true).await;
    let (o1, o2) = (
        order(&pool, &w, &bu, p2, "PENDING_SELLER", false).await,
        order(&pool, &w, &bu, p2, "PENDING_SELLER", false).await,
    );
    let (path1, path2) = (
        format!("/seller/orders/{o1}/accept"),
        format!("/seller/orders/{o2}/accept"),
    );
    let (x, y) = tokio::join!(
        s(&r, &w.seller, "POST", &path1, Some(json!({"version": 1}))),
        s(&r, &w.seller, "POST", &path2, Some(json!({"version": 1})))
    );
    let mut codes = vec![x.0.as_u16(), y.0.as_u16()];
    codes.sort();
    assert_eq!(codes, [200, 409], "{x:?} {y:?}");
    let loser = if x.0 == StatusCode::OK { &y.1 } else { &x.1 };
    assert_eq!(code(loser), "INSUFFICIENT_STOCK");
    assert_eq!(stock(&pool, p2).await, 1.0);
}

// ======================================================================== T3, T6, T8

#[sqlx::test(migrations = "../../migrations")]
async fn t3_tolak_t6_siapkan_t8_batal_dan_validasi(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let id = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    let rej = format!("/seller/orders/{id}/reject");

    for body in [
        json!({}),
        json!({"reason_code": "BOSAN"}),
        json!({"reason_code": ""}),
    ] {
        let (st, v) = s(&r, &w.seller, "POST", &rej, Some(body)).await;
        assert_eq!(
            (st, v["error"]["message"].as_str()),
            (
                StatusCode::BAD_REQUEST,
                Some("Alasan penolakan wajib diisi.")
            )
        );
    }
    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &rej,
        Some(json!({"reason_code": "OTHER", "foo": 1})),
    )
    .await;
    assert_eq!(
        (st, v["error"]["details"][0]["field"].as_str()),
        (StatusCode::BAD_REQUEST, Some("foo"))
    );
    assert_eq!(status(&pool, id).await.0, "PENDING_SELLER");
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &rej,
        Some(json!({"reason_code": "OUT_OF_STOCK"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(status(&pool, id).await.0, "REJECTED_BY_SELLER");
    assert_eq!(stock(&pool, p).await, 10.0, "tolak tidak menyentuh stok");

    // T6 + T8 dengan strike
    let o2 = order(&pool, &w, &bu, p, "ACCEPTED", true).await;
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{o2}/preparing"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM orders WHERE id = $1 AND preparing_at IS NOT NULL",
            o2
        )
        .await,
        1
    );
    let can = format!("/seller/orders/{o2}/cancel");
    let (st, v) = s(&r, &w.seller, "POST", &can, Some(json!({}))).await;
    assert_eq!(
        (st, v["error"]["message"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Alasan pembatalan wajib diisi.")
        )
    );
    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &can,
        Some(json!({"reason_code": "OUT_OF_STOCK"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(status(&pool, o2).await.0, "CANCELLED_BY_SELLER");
    assert_eq!(stock(&pool, p).await, 10.0, "stok kembali");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM strikes WHERE order_id = $1 AND code = 'SELLER_CANCEL'",
            o2
        )
        .await,
        1
    );

    // alasan terbukti lewat chat -> tanpa strike
    let o3 = order(&pool, &w, &bu, p, "ACCEPTED", true).await;
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{o3}/messages"),
        Some(json!({"body": "Halo, alamat di mana?"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{o3}/cancel"),
        Some(json!({"reason_code": "BUYER_UNREACHABLE"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM strikes WHERE order_id = $1",
            o3
        )
        .await,
        0
    );
    // tanpa bukti chat -> strike
    let o4 = order(&pool, &w, &bu, p, "ACCEPTED", true).await;
    s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{o4}/cancel"),
        Some(json!({"reason_code": "ADDRESS_INVALID"})),
    )
    .await;
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM strikes WHERE order_id = $1",
            o4
        )
        .await,
        1
    );
}

// ======================================================================== T4, T7, T13

#[sqlx::test(migrations = "../../migrations")]
async fn pembeli_batal_t4_t7_dan_jendela_gratis(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let np = product(&pool, &w, 5.0, false).await;

    // T4 gratis: job timeout SKIPPED
    let id = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    sqlx::query("INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) VALUES (gen_random_uuid(), 'AUTO_CANCEL_SELLER_TIMEOUT', now() + interval '5 minutes', jsonb_build_object('order_id', $1::text), 'AUTO_CANCEL_SELLER_TIMEOUT:' || $1::text)").bind(id.to_string()).execute(&pool).await.unwrap();
    let path = format!("/buyer/orders/{id}/cancel");
    let (st, v) = b(&r, &bu, "POST", &path, Some(json!({}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
    let (st, v) = b(
        &r,
        &bu,
        "POST",
        &path,
        Some(json!({"reason_code": "CHANGED_MIND"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(status(&pool, id).await.0, "CANCELLED_BY_BUYER");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM strikes WHERE order_id = $1",
            id
        )
        .await,
        0
    );
    assert_eq!(n(&pool, "SELECT count(*) FROM jobs WHERE status = 'SKIPPED' AND job_type = 'AUTO_CANCEL_SELLER_TIMEOUT' AND payload->>'order_id' = $1::text", id).await, 1);

    // T7 299 detik: gratis, stok kembali
    let o1 = order(&pool, &w, &bu, p, "ACCEPTED", true).await;
    sqlx::query("UPDATE orders SET accepted_at = now() - interval '299 seconds' WHERE id = $1")
        .bind(o1)
        .execute(&pool)
        .await
        .unwrap();
    let (st, v) = b(
        &r,
        &bu,
        "POST",
        &format!("/buyer/orders/{o1}/cancel"),
        Some(json!({"reason_code": "WRONG_ORDER"})),
    )
    .await;
    assert_eq!(
        (st, v["data"]["strike"].as_bool()),
        (StatusCode::OK, Some(false)),
        "{v}"
    );
    assert_eq!(stock(&pool, p).await, 10.0);
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM strikes WHERE order_id = $1",
            o1
        )
        .await,
        0
    );

    // T7 301 detik: strike, stok kembali
    let o2 = order(&pool, &w, &bu, p, "PREPARING", true).await;
    sqlx::query("UPDATE orders SET accepted_at = now() - interval '301 seconds' WHERE id = $1")
        .bind(o2)
        .execute(&pool)
        .await
        .unwrap();
    let (_, d) = b(&r, &bu, "GET", &format!("/buyer/orders/{o2}"), None).await;
    assert_eq!(d["data"]["cancel_impact"], "STRIKE");
    let (st, _) = b(
        &r,
        &bu,
        "POST",
        &format!("/buyer/orders/{o2}/cancel"),
        Some(json!({"reason_code": "OTHER", "reason_text": "berubah"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(stock(&pool, p).await, 10.0);
    assert_eq!(n(&pool, "SELECT count(*) FROM strikes WHERE order_id = $1 AND code = 'BUYER_LATE_CANCEL' AND target = 'BUYER'", o2).await, 1);

    // produk tanpa pelacakan stok: tidak berubah di kedua langkah
    let o3 = order(&pool, &w, &bu, np, "ACCEPTED", true).await;
    b(
        &r,
        &bu,
        "POST",
        &format!("/buyer/orders/{o3}/cancel"),
        Some(json!({"reason_code": "OTHER"})),
    )
    .await;
    assert_eq!(stock(&pool, np).await, 5.0);

    // status selain yang diizinkan: 409
    let done = order(&pool, &w, &bu, p, "DELIVERED_PAID", false).await;
    let (st, v) = b(
        &r,
        &bu,
        "POST",
        &format!("/buyer/orders/{done}/cancel"),
        Some(json!({"reason_code": "OTHER"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION")
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn t13_batal_saat_pengantaran_bergantung_jarak_penjual(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let far = order(&pool, &w, &bu, p, "OUT_FOR_DELIVERY", true).await;
    let near = order(&pool, &w, &bu, p, "OUT_FOR_DELIVERY", true).await;
    for (id, m) in [(far, 850.0), (near, 120.0)] {
        let (la, ln) = east(m);
        sqlx::query("UPDATE orders SET seller_last_gps = ST_SetSRID(ST_MakePoint($2,$3),4326)::geography WHERE id = $1").bind(id).bind(ln).bind(la).execute(&pool).await.unwrap();
    }
    let (st, v) = b(
        &r,
        &bu,
        "POST",
        &format!("/buyer/orders/{near}/cancel"),
        Some(json!({"reason_code": "TOO_LONG"})),
    )
    .await;
    assert_eq!(
        (st, code(&v), v["error"]["message"].as_str()),
        (
            StatusCode::CONFLICT,
            "INVALID_STATE_TRANSITION",
            Some("Penjual sudah dekat, gunakan komplain saat serah-terima.")
        )
    );
    assert_eq!(status(&pool, near).await.0, "OUT_FOR_DELIVERY");
    let (_, d) = b(&r, &bu, "GET", &format!("/buyer/orders/{near}"), None).await;
    assert_eq!(d["data"]["cancel_impact"], "BLOCKED");
    let (st, v) = b(
        &r,
        &bu,
        "POST",
        &format!("/buyer/orders/{far}/cancel"),
        Some(json!({"reason_code": "TOO_LONG"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(status(&pool, far).await.0, "CANCELLED_BY_BUYER");
    assert_eq!(n(&pool, "SELECT count(*) FROM strikes WHERE order_id = $1 AND code = 'BUYER_CANCEL_IN_DELIVERY'", far).await, 1);
}

// ======================================================================== T10, PIN, T11

#[sqlx::test(migrations = "../../migrations")]
async fn t10_dispatch_gps_integrity_dan_pin_hanya_ke_pembeli(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let id = order(&pool, &w, &bu, p, "PREPARING", true).await;
    let path = format!("/seller/orders/{id}/dispatch");

    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &path,
        Some(json!({"gps": gps(LAT, LNG + 0.009, true)})),
    )
    .await;
    assert_eq!(
        (st, code(&v), v["error"]["message"].as_str()),
        (
            StatusCode::FORBIDDEN,
            "MOCK_LOCATION_DETECTED",
            Some("Matikan aplikasi lokasi palsu.")
        )
    );
    assert_eq!(status(&pool, id).await.0, "PREPARING");
    // radius efektif 3000 + 100: titik 5 km dari toko ditolak
    let (la, ln) = east(6_000.0);
    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &path,
        Some(json!({"gps": gps(la, ln, false)})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "OUT_OF_RANGE"),
        "{v}"
    );

    // 40 m dari toko -> OUT_FOR_DELIVERY; respons penjual tanpa PIN
    let (la, ln) = east(1_040.0);
    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &path,
        Some(json!({"gps": gps(la, ln, false)})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["message"], "PIN dikirim ke pembeli");
    assert!(!v.to_string().to_lowercase().contains("pin\":\"") && v["data"].get("pin").is_none());
    assert_eq!(status(&pool, id).await.0, "OUT_FOR_DELIVERY");
    let mins: f64 = sqlx::query_scalar("SELECT extract(epoch FROM h.expires_at - o.dispatched_at)::float8 / 60 FROM order_handovers h JOIN orders o ON o.id = h.order_id WHERE h.order_id = $1").bind(id).fetch_one(&pool).await.unwrap();
    assert!((mins - 180.0).abs() < 0.1, "{mins}");
    assert_eq!(n(&pool, "SELECT count(*) FROM jobs WHERE job_type = 'OUT_FOR_DELIVERY_OVERDUE' AND payload->>'order_id' = $1::text", id).await, 1);

    // pembeli melihat PIN; pembukaan tercatat; seller dilarang
    let (st, v) = b(
        &r,
        &bu,
        "GET",
        &format!("/buyer/orders/{id}/handover"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let pin = v["data"]["pin"].as_str().unwrap().to_owned();
    assert!(domain::pin::is_valid_format(&pin));
    assert_eq!(
        v["data"]["warning"],
        "Jangan berikan PIN sebelum barang diperiksa & dibayar."
    );
    assert!(v["data"]["qr_payload"].as_str().unwrap().ends_with(&pin));
    let (_, v2) = b(
        &r,
        &bu,
        "GET",
        &format!("/buyer/orders/{id}/handover"),
        None,
    )
    .await;
    assert_eq!(
        v2["data"]["pin"],
        pin.as_str(),
        "PIN yang sama diambil ulang"
    );
    assert_eq!(
        n(
            &pool,
            "SELECT view_count::bigint FROM order_handovers WHERE order_id = $1",
            id
        )
        .await,
        2
    );
    let (st, v) = s(
        &r,
        &w.seller,
        "GET",
        &format!("/buyer/orders/{id}/handover"),
        None,
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));

    // M03: detail penjual, outbox dan hash tidak memuat PIN
    let (_, d) = s(&r, &w.seller, "GET", &format!("/seller/orders/{id}"), None).await;
    assert!(
        !d.to_string().contains(&pin),
        "PIN bocor di respons penjual"
    );
    assert!(!d.to_string().contains("pin_hash") && !d.to_string().contains("pin_encrypted"));
    let leaked: i64 = sqlx::query_scalar("SELECT count(*) FROM notification_outbox WHERE order_id = $1 AND params::text LIKE '%' || $2 || '%'").bind(id).bind(&pin).fetch_one(&pool).await.unwrap();
    assert_eq!(leaked, 0, "PIN bocor di outbox");

    // PREPARING: handover pembeli 409
    let prep = order(&pool, &w, &bu, p, "PREPARING", true).await;
    let (st, v) = b(
        &r,
        &bu,
        "GET",
        &format!("/buyer/orders/{prep}/handover"),
        None,
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION")
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn t11_deliver_pin_benar_jarak_override_dan_qr(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let (id, pin) = out_for_delivery(&r, &pool, &w, &bu, p).await;
    let path = format!("/seller/orders/{id}/deliver");
    let (la, ln) = east(310.0);

    // format salah: 400, attempts tidak bertambah
    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &path,
        Some(json!({"pin": "12ab", "gps": gps(LAT, LNG, false)})),
    )
    .await;
    assert_eq!(
        (st, v["error"]["message"].as_str()),
        (StatusCode::BAD_REQUEST, Some("PIN harus 6 digit."))
    );
    assert_eq!(
        n(
            &pool,
            "SELECT attempts::bigint FROM order_handovers WHERE order_id = $1",
            id
        )
        .await,
        0
    );
    // 310 m: OUT_OF_RANGE sebelum PIN dinilai
    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &path,
        Some(json!({"pin": pin, "gps": gps(la, ln, false)})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "OUT_OF_RANGE")
    );
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Anda terlalu jauh dari titik antar ("),
        "{v}"
    );
    assert_eq!(status(&pool, id).await.0, "OUT_FOR_DELIVERY");
    // override butuh foto terverifikasi
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &path,
        Some(json!({"pin": pin, "gps": gps(la, ln, false), "override_reason": "Pagar terkunci"})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let photo = verified_media(&pool, w.seller.id, "HANDOVER").await;
    let (st, v) = s(&r, &w.seller, "POST", &path, Some(json!({"pin": pin, "gps": gps(la, ln, false), "override_reason": "Pagar terkunci", "photo_media_id": photo}))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "DELIVERED_PAID");
    assert_eq!(v["data"]["cash_text"], "Terima tunai Rp 39.000");
    assert_eq!(n(&pool, "SELECT count(*) FROM order_handovers WHERE order_id = $1 AND override_reason = 'Pagar terkunci' AND photo_media_id IS NOT NULL AND verified_at IS NOT NULL AND seller_distance_m BETWEEN 300 AND 320", id).await, 1);
    let hrs: f64 = sqlx::query_scalar("SELECT extract(epoch FROM complaint_deadline_at - delivered_at)::float8 / 3600 FROM orders WHERE id = $1").bind(id).fetch_one(&pool).await.unwrap();
    assert!((hrs - 24.0).abs() < 0.01);
    assert_eq!(n(&pool, "SELECT count(*) FROM jobs WHERE job_type = 'COMPLETE_ORDER' AND payload->>'order_id' = $1::text", id).await, 1);

    // QR: pesanan lain, payload setara PIN
    let (id2, _) = out_for_delivery(&r, &pool, &w, &bu, p).await;
    let (_, h) = b(
        &r,
        &bu,
        "GET",
        &format!("/buyer/orders/{id2}/handover"),
        None,
    )
    .await;
    let qr = h["data"]["qr_payload"].as_str().unwrap();
    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{id2}/deliver"),
        Some(json!({"qr_payload": qr, "gps": gps(LAT, LNG + 0.0005, false)})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        v["data"]["seller_distance_m"].as_i64().map(|d| d < 60),
        Some(true)
    );
    // QR milik pesanan lain ditolak 400
    let (id3, _) = out_for_delivery(&r, &pool, &w, &bu, p).await;
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{id3}/deliver"),
        Some(json!({"qr_payload": qr, "gps": gps(LAT, LNG, false)})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../../migrations")]
async fn lockout_lima_salah_kedaluwarsa_dan_reissue(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let (id, pin) = out_for_delivery(&r, &pool, &w, &bu, p).await;
    let path = format!("/seller/orders/{id}/deliver");
    let wrong = if pin == "000000" { "111111" } else { "000000" };
    let body = |x: &str| json!({"pin": x, "gps": gps(LAT, LNG, false)});

    for left in [4, 3, 2, 1] {
        let (st, v) = s(&r, &w.seller, "POST", &path, Some(body(wrong))).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::UNPROCESSABLE_ENTITY, "PIN_INVALID"),
            "{v}"
        );
        assert_eq!(v["error"]["details"][0]["issue"], left.to_string());
        assert_eq!(
            v["error"]["message"],
            format!("PIN salah. Sisa percobaan: {left}")
        );
    }
    let (st, v) = s(&r, &w.seller, "POST", &path, Some(body(wrong))).await;
    assert_eq!(
        (st, code(&v), v["error"]["message"].as_str()),
        (
            StatusCode::LOCKED,
            "PIN_LOCKED",
            Some("Terlalu banyak percobaan. Coba lagi 30 menit.")
        )
    );
    let (st, v) = s(&r, &w.seller, "POST", &path, Some(body(&pin))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::LOCKED, "PIN_LOCKED"),
        "PIN benar tetap terkunci"
    );
    assert_eq!(n(&pool, "SELECT attempts::bigint FROM order_handovers WHERE order_id = $1 AND locked_until > now() AND lockout_flagged_at IS NOT NULL", id).await, 5);
    assert_eq!(status(&pool, id).await.0, "OUT_FOR_DELIVERY");

    // reissue: alasan wajib; PIN lama tidak berlaku, kunci direset
    let re = format!("/seller/orders/{id}/handover/reissue");
    let (st, v) = s(&r, &w.seller, "POST", &re, Some(json!({"reason": ""}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &re,
        Some(json!({"reason": "Pembeli lupa PIN"})),
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    assert_eq!(
        n(
            &pool,
            "SELECT reissue_count::bigint FROM order_handovers WHERE order_id = $1",
            id
        )
        .await,
        1
    );
    let (_, h) = b(
        &r,
        &bu,
        "GET",
        &format!("/buyer/orders/{id}/handover"),
        None,
    )
    .await;
    let new_pin = h["data"]["pin"].as_str().unwrap().to_owned();
    if new_pin != pin {
        let (st, v) = s(&r, &w.seller, "POST", &path, Some(body(&pin))).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::UNPROCESSABLE_ENTITY, "PIN_INVALID"),
            "PIN lama ditolak"
        );
    }

    // kedaluwarsa: 410, lalu reissue memulihkan
    sqlx::query(
        "UPDATE order_handovers SET expires_at = now() - interval '1 minute' WHERE order_id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let (st, v) = s(&r, &w.seller, "POST", &path, Some(body(&new_pin))).await;
    assert_eq!(
        (st, code(&v), v["error"]["message"].as_str()),
        (
            StatusCode::GONE,
            "PIN_EXPIRED",
            Some("PIN sudah kedaluwarsa.")
        )
    );
    let (_, h) = b(
        &r,
        &bu,
        "GET",
        &format!("/buyer/orders/{id}/handover"),
        None,
    )
    .await;
    assert_eq!(h["data"]["expired"], true);
    assert!(
        h["data"].get("pin").is_none(),
        "PIN disembunyikan saat kedaluwarsa"
    );
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &re,
        Some(json!({"reason": "Kedaluwarsa"})),
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (_, h) = b(
        &r,
        &bu,
        "GET",
        &format!("/buyer/orders/{id}/handover"),
        None,
    )
    .await;
    let latest = h["data"]["pin"].as_str().unwrap().to_owned();
    let (st, v) = s(&r, &w.seller, "POST", &path, Some(body(&latest))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        n(
            &pool,
            "SELECT reissue_count::bigint FROM order_handovers WHERE order_id = $1",
            id
        )
        .await,
        2
    );
}

// ======================================================================== T12

#[sqlx::test(migrations = "../../migrations")]
async fn t12_gagal_antar_menunggu_dan_posisi_penjual(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let (id, _) = out_for_delivery(&r, &pool, &w, &bu, p).await;
    let photo = verified_media(&pool, w.seller.id, "DELIVERY_FAIL").await;
    let (la, ln) = east(80.0);
    let fail = format!("/seller/orders/{id}/delivery-failed");
    let body = json!({"gps": gps(la, ln, false), "note": "Pembeli tidak ada", "photo_media_id": photo, "contact_attempts": 2});

    // belum tiba: menunggu 0 menit
    let (st, v) = s(&r, &w.seller, "POST", &fail, Some(body.clone())).await;
    assert_eq!(
        (st, code(&v), v["error"]["message"].as_str()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            "DELIVERY_FAILED_TOO_EARLY",
            Some("Tunggu minimal 15 menit sebelum menandai gagal.")
        )
    );
    // posisi: dekat menandai kedatangan; jauh menghapusnya
    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{id}/location"),
        Some(json!({"gps": gps(la, ln, false)})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(v["data"]["arrived_at"].is_string());
    // 10 menit vs 16 menit
    sqlx::query(
        "UPDATE orders SET seller_arrived_at = now() - interval '10 minutes' WHERE id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let (st, v) = s(&r, &w.seller, "POST", &fail, Some(body.clone())).await;
    assert_eq!(
        (st, code(&v)),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            "DELIVERY_FAILED_TOO_EARLY"
        )
    );
    assert_eq!(status(&pool, id).await.0, "OUT_FOR_DELIVERY");
    sqlx::query(
        "UPDATE orders SET seller_arrived_at = now() - interval '16 minutes' WHERE id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    // terlalu jauh
    let (fl, fn_) = east(400.0);
    let (st, v) = s(&r, &w.seller, "POST", &fail, Some(json!({"gps": gps(fl, fn_, false), "note": "x", "photo_media_id": photo, "contact_attempts": 1}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "OUT_OF_RANGE")
    );
    let (st, v) = s(&r, &w.seller, "POST", &fail, Some(body)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "DELIVERY_FAILED");
    assert_eq!(n(&pool, "SELECT count(*) FROM order_delivery_failures WHERE order_id = $1 AND waited_minutes = 16 AND contact_attempts = 2", id).await, 1);
    assert_eq!(n(&pool, "SELECT count(*) FROM strikes WHERE order_id = $1 AND code = 'BUYER_NO_SHOW' AND target = 'BUYER' AND user_id = (SELECT buyer_id FROM orders WHERE id = $1)", id).await, 1);
    // DELIVERY_FAILED non-final selama jendela sanggah (R2)
    let (_, d) = b(&r, &bu, "GET", &format!("/buyer/orders/{id}"), None).await;
    assert_eq!(d["data"]["is_final"], false);
}

// ======================================================================== transisi SYSTEM

#[sqlx::test(migrations = "../../migrations")]
async fn t9_t15_sistem_idempoten_dan_stok_kembali_sekali(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let id = order(&pool, &w, &bu, p, "PREPARING", true).await;
    assert_eq!(stock(&pool, p).await, 8.0);
    let now = chrono::Utc::now();
    let run = |at, kind| {
        let pool = pool.clone();
        async move {
            let mut tx = pool.begin().await.unwrap();
            let out = db::order_flow::apply_system_transition(&mut tx, id, kind, 90, at)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            out
        }
    };
    use db::order_flow::SystemKind::{Complete, NotDispatched};
    // belum lewat tenggat
    assert!(run(now, NotDispatched).await.is_none());
    sqlx::query(
        "UPDATE orders SET dispatch_deadline_at = now() - interval '1 minute' WHERE id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    assert!(run(now, NotDispatched).await.is_some());
    assert_eq!(status(&pool, id).await.0, "AUTO_CANCELLED");
    assert_eq!(stock(&pool, p).await, 10.0);
    assert!(run(now, NotDispatched).await.is_none(), "idempoten");
    assert_eq!(stock(&pool, p).await, 10.0, "stok kembali tepat sekali");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM strikes WHERE order_id = $1 AND code = 'SELLER_AUTO_CANCEL'",
            id
        )
        .await,
        1
    );
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM order_items WHERE order_id = $1 AND stock_deducted",
            id
        )
        .await,
        0
    );

    // T15
    let done = order(&pool, &w, &bu, p, "DELIVERED_PAID", false).await;
    sqlx::query("UPDATE orders SET delivered_at = now() - interval '25 hours', complaint_deadline_at = now() + interval '1 hour' WHERE id = $1").bind(done).execute(&pool).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    assert!(
        db::order_flow::apply_system_transition(&mut tx, done, Complete, 90, now)
            .await
            .unwrap()
            .is_none()
    );
    let later = now + chrono::Duration::hours(2);
    let out = db::order_flow::apply_system_transition(&mut tx, done, Complete, 90, later)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(out.unwrap().status.as_str(), "COMPLETED");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM orders WHERE id = $1 AND completed_at IS NOT NULL",
            done
        )
        .await,
        1
    );

    // konfirmasi pembeli lebih awal; is_final
    let early = order(&pool, &w, &bu, p, "DELIVERED_PAID", false).await;
    let (st, v) = b(
        &r,
        &bu,
        "POST",
        &format!("/buyer/orders/{early}/confirm-received"),
        None,
    )
    .await;
    assert_eq!(
        (st, v["data"]["status"].as_str()),
        (StatusCode::OK, Some("COMPLETED")),
        "{v}"
    );
    let (st, v) = b(
        &r,
        &bu,
        "POST",
        &format!("/buyer/orders/{early}/confirm-received"),
        None,
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION")
    );
    let (_, d) = b(&r, &bu, "GET", &format!("/buyer/orders/{id}"), None).await;
    assert_eq!(d["data"]["is_final"], true, "AUTO_CANCELLED final");
    let live = order(&pool, &w, &bu, p, "OUT_FOR_DELIVERY", false).await;
    let (_, d) = b(&r, &bu, "GET", &format!("/buyer/orders/{live}"), None).await;
    assert_eq!(d["data"]["is_final"], false);
}

// ======================================================================== chat, IDOR, RBAC

#[sqlx::test(migrations = "../../migrations")]
async fn chat_terbatas_dan_hanya_pihak_pesanan(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let other = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let pending = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    let id = order(&pool, &w, &bu, p, "PREPARING", true).await;
    let path = format!("/buyer/orders/{id}/messages");

    let (st, v) = b(
        &r,
        &bu,
        "POST",
        &format!("/buyer/orders/{pending}/messages"),
        Some(json!({"body": "Halo"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION"),
        "chat setelah ACCEPTED"
    );
    let (st, _) = b(
        &r,
        &bu,
        "POST",
        &path,
        Some(json!({"body": "Pagar warna biru"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, v) = s(
        &r,
        &w.seller,
        "GET",
        &format!("/seller/orders/{id}/messages"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["data"][0]["body"], "Pagar warna biru");
    assert_eq!(v["data"][0]["mine"], false);
    let long = "a".repeat(301);
    let (st, v) = b(&r, &bu, "POST", &path, Some(json!({"body": long}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
    let (st, _) = b(&r, &bu, "POST", &path, Some(json!({"body": ""}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM order_messages WHERE order_id = $1",
            id
        )
        .await,
        1
    );
    // pihak ketiga
    let (st, _) = b(&r, &other, "GET", &path, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = b(&r, &other, "POST", &path, Some(json!({"body": "intip"}))).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn idor_dan_rbac_semua_endpoint_pesanan(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let w2 = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let other = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let id = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    let out = order(&pool, &w, &bu, p, "OUT_FOR_DELIVERY", true).await;

    // pembeli lain
    for (m, path) in [
        ("GET", format!("/buyer/orders/{id}")),
        ("POST", format!("/buyer/orders/{id}/cancel")),
        ("GET", format!("/buyer/orders/{out}/handover")),
        ("POST", format!("/buyer/orders/{id}/confirm-received")),
    ] {
        let body = (m == "POST").then(|| json!({"reason_code": "OTHER"}));
        let (st, v) = b(&r, &other, m, &path, body).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::NOT_FOUND, "NOT_FOUND"),
            "{m} {path}"
        );
    }
    // penjual toko lain
    for (m, path, body) in [
        ("GET", format!("/seller/orders/{id}"), None),
        (
            "POST",
            format!("/seller/orders/{id}/accept"),
            Some(json!({"version": 1})),
        ),
        (
            "POST",
            format!("/seller/orders/{id}/reject"),
            Some(json!({"reason_code": "OTHER"})),
        ),
        ("POST", format!("/seller/orders/{id}/preparing"), None),
        (
            "POST",
            format!("/seller/orders/{out}/deliver"),
            Some(json!({"pin": "123456", "gps": gps(LAT, LNG, false)})),
        ),
        (
            "POST",
            format!("/seller/orders/{out}/handover/reissue"),
            Some(json!({"reason": "x"})),
        ),
        (
            "POST",
            format!("/seller/orders/{out}/delivery-failed"),
            Some(
                json!({"gps": gps(LAT, LNG, false), "note": "x", "photo_media_id": Uuid::new_v4(), "contact_attempts": 1}),
            ),
        ),
        ("GET", format!("/seller/orders/{id}/messages"), None),
    ] {
        let (st, v) = s(&r, &w2.seller, m, &path, body).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::NOT_FOUND, "NOT_FOUND"),
            "{m} {path}"
        );
    }
    assert_eq!(status(&pool, id).await, ("PENDING_SELLER".into(), 1));
    // daftar penjual lain kosong
    let (_, v) = s(&r, &w2.seller, "GET", "/seller/orders", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 0);

    // token pembeli di /seller/*, token penjual di /buyer/*: FORBIDDEN_ROLE; tanpa token 401
    for (m, path) in [
        ("POST", format!("/seller/orders/{id}/accept")),
        ("GET", "/seller/orders".to_owned()),
    ] {
        let (st, v) = b(
            &r,
            &bu,
            m,
            &path,
            (m == "POST").then(|| json!({"version": 1})),
        )
        .await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
            "{path}"
        );
    }
    let (st, v) = s(&r, &w.seller, "GET", "/buyer/orders", None).await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));
    let (st, v) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{id}/deliver"),
        Some(json!({"pin": "123456", "gps": gps(LAT, LNG, false)})),
    )
    .await;
    assert_ne!(
        code(&v),
        "FORBIDDEN_ROLE",
        "penjual pemilik lolos peran: {st}"
    );
    let (st, _, _) = call(&r, "GET", "/buyer/orders", "", BUYER_APP, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    // pembeli dengan token pembeli memanggil deliver: 403
    let (st, v) = b(
        &r,
        &bu,
        "POST",
        &format!("/seller/orders/{out}/deliver"),
        Some(json!({"pin": "123456", "gps": gps(LAT, LNG, false)})),
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));
    // order dengan buyer_integrity_ok=false tidak diteruskan ke penjual
    let hidden = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    sqlx::query("UPDATE orders SET buyer_integrity_ok = false WHERE id = $1")
        .bind(hidden)
        .execute(&pool)
        .await
        .unwrap();
    let (st, _) = s(
        &r,
        &w.seller,
        "GET",
        &format!("/seller/orders/{hidden}"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (_, v) = s(
        &r,
        &w.seller,
        "GET",
        "/seller/orders?status=PENDING_SELLER",
        None,
    )
    .await;
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
}

// ======================================================================== daftar, CSV, realtime

#[sqlx::test(migrations = "../../migrations")]
async fn daftar_filter_csv_rekap_dan_polling_tanpa_redis(pool: PgPool) {
    let r = rig_with(&pool, false).await; // Redis mati: tetap benar dari DB
    let w = world(&r, &pool).await;
    let w2 = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let p2 = product(&pool, &w2, 10.0, true).await;
    let done = order(&pool, &w, &bu, p, "DELIVERED_PAID", false).await;
    sqlx::query("UPDATE orders SET delivered_at = now() WHERE id = $1")
        .bind(done)
        .execute(&pool)
        .await
        .unwrap();
    let pending = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    let _foreign = order(&pool, &w2, &bu, p2, "DELIVERED_PAID", false).await;

    let (st, v) = s(
        &r,
        &w.seller,
        "GET",
        "/seller/orders?updated_since=2020-01-01T00:00:00Z",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"].as_array().unwrap().len(), 2);
    let (_, v) = s(
        &r,
        &w.seller,
        "GET",
        "/seller/orders?status=PENDING_SELLER",
        None,
    )
    .await;
    assert_eq!(v["data"][0]["id"], pending.to_string());
    let (st, _) = s(&r, &w.seller, "GET", "/seller/orders?status=BOHONG", None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = s(&r, &w.seller, "GET", "/seller/orders?limit=51", None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    // aksi tetap jalan tanpa Redis
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{pending}/accept"),
        Some(json!({"version": 1})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    // stream tanpa Redis: 503
    let (st, _, _) = call(
        &r,
        "GET",
        "/seller/orders/stream",
        &w.seller.token,
        SELLER_APP,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::SERVICE_UNAVAILABLE);

    // pembeli: tab active/history
    let (_, v) = b(&r, &bu, "GET", "/buyer/orders?tab=history", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 0);
    let (_, v) = b(&r, &bu, "GET", "/buyer/orders?tab=active", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 3);

    // CSV: hanya toko sendiri, total harian = jumlah DELIVERED_PAID/COMPLETED
    let res = r
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/seller/orders/export.csv")
                .header("authorization", format!("Bearer {}", w.seller.token))
                .header("x-app-id", SELLER_APP)
                .header("x-app-version", "1.0.0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(res.headers()["content-type"]
        .to_str()
        .unwrap()
        .starts_with("text/csv"));
    let csv =
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some("order_code,status,total_amount,delivered_at")
    );
    assert_eq!(
        csv.lines().count(),
        3,
        "2 pesanan milik toko + header: {csv}"
    );
    assert!(csv.contains("DELIVERED_PAID,39000,"));
    let (_, v) = s(&r, &w.seller, "GET", "/seller/orders/summary", None).await;
    assert_eq!(
        (
            v["data"][0]["total_cash"].as_i64(),
            v["data"][0]["orders"].as_i64()
        ),
        (Some(39000), Some(1))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn transisi_dipublikasikan_ke_redis(pool: PgPool) {
    let r = rig_with(&pool, true).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let id = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    let redis = r.redis.clone().unwrap();
    let mut store_rx = cache::pubsub::subscribe(
        redis.client(),
        &cache::keys::ch_orders(&w.store.to_string()),
    )
    .await
    .unwrap();
    let mut admin_rx = cache::pubsub::subscribe(redis.client(), cache::keys::CH_ORDERS_ADMIN)
        .await
        .unwrap();
    let (st, _) = s(
        &r,
        &w.seller,
        "POST",
        &format!("/seller/orders/{id}/accept"),
        Some(json!({"version": 1})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    for rx in [&mut store_rx, &mut admin_rx] {
        // kanal admin dipakai bersama tes paralel: ambil pesan milik pesanan ini
        let v = loop {
            let m = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv())
                .await
                .unwrap()
                .unwrap();
            let v: Value = serde_json::from_str(&m).unwrap();
            if v["order_id"] == id.to_string() {
                break v;
            }
        };
        assert_eq!(
            (
                v["status"].as_str(),
                v["version"].as_i64(),
                v["order_id"].as_str()
            ),
            (Some("ACCEPTED"), Some(2), Some(id.to_string().as_str()))
        );
    }
}

// ======================================================================== admin

struct Admin {
    token: String,
    csrf: String,
}

async fn admin(r: &Rig, pool: &PgPool, role: &str) -> Admin {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, role, admin_role, email, password_hash, full_name, status) VALUES ($1, 'ADMIN', $2::admin_role, $3, 'x', 'Admin Uji', 'ACTIVE')")
        .bind(id).bind(role).bind(format!("{id}@uji.test")).execute(pool).await.unwrap();
    let device = Uuid::new_v4();
    sqlx::query("INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg) VALUES ($1,$2,'fp-admin','web','web-admin')")
        .bind(device).bind(id).execute(pool).await.unwrap();
    let raw = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) VALUES (gen_random_uuid(), $1, $2, gen_random_uuid(), $3, 'daridanke-admin-web', now() + interval '1 day')")
        .bind(id).bind(device).bind(hash_refresh_token(&raw)).execute(pool).await.unwrap();
    let ctx = r
        .state
        .auth
        .admin_authenticate(&raw)
        .await
        .expect("sesi admin hidup");
    Admin {
        token: raw,
        csrf: ctx.csrf_token,
    }
}

async fn a_call(
    r: &Rig,
    a: &Admin,
    m: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(m)
        .uri(format!("/api/v1{path}"))
        .header("cookie", format!("ddk_admin={}", a.token))
        .header("x-app-id", "web-admin")
        .header("x-csrf-token", &a.csrf)
        .header("content-type", "application/json")
        .body(Body::from(
            body.map(|b| b.to_string()).unwrap_or_else(|| "{}".into()),
        ))
        .unwrap();
    let res = r.router.clone().oneshot(req).await.unwrap();
    let st = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or_default())
}

#[sqlx::test(migrations = "../../migrations")]
async fn admin_monitoring_macet_dan_batalkan_paksa(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let bu = buyer(&r, &pool).await;
    let p = product(&pool, &w, 10.0, true).await;
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let viewer = admin(&r, &pool, "SUPPORT_VIEWER").await;
    let id = order(&pool, &w, &bu, p, "PREPARING", true).await;
    let stuck = order(&pool, &w, &bu, p, "PENDING_SELLER", false).await;
    sqlx::query("UPDATE orders SET expires_at = now() - interval '5 minutes' WHERE id = $1")
        .bind(stuck)
        .execute(&pool)
        .await
        .unwrap();

    let (st, v) = a_call(&r, &viewer, "GET", "/admin/orders", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (_, v) = a_call(&r, &ops, "GET", "/admin/orders?stuck=true", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    assert_eq!(v["data"][0]["id"], stuck.to_string());
    assert_eq!(v["data"][0]["stuck"], true);
    let (st, v) = a_call(&r, &ops, "GET", &format!("/admin/orders/{id}"), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(!v.to_string().contains("pin_hash"));
    assert_eq!(v["data"]["timeline"].as_array().map(Vec::len), Some(0));

    // SUPPORT_VIEWER: 403, tidak berubah
    let path = format!("/admin/orders/{id}/force-cancel");
    let (st, v) = a_call(
        &r,
        &viewer,
        "POST",
        &path,
        Some(json!({"reason": "Toko tutup mendadak"})),
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));
    assert_eq!(status(&pool, id).await.0, "PREPARING");
    // alasan wajib
    let (st, _) = a_call(&r, &ops, "POST", &path, Some(json!({}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let audit_before: i64 = sqlx::query_scalar("SELECT count(*) FROM admin_audit_logs")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (st, v) = a_call(
        &r,
        &ops,
        "POST",
        &path,
        Some(json!({"reason": "Toko tutup mendadak"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(status(&pool, id).await.0, "CANCELLED_BY_SELLER");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM orders WHERE id = $1 AND cancelled_by = 'ADMIN'",
            id
        )
        .await,
        1
    );
    assert_eq!(stock(&pool, p).await, 10.0, "stok kembali");
    let audit_after: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM admin_audit_logs WHERE action = 'ORDER_FORCE_CANCEL'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit_after, 1);
    assert!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM admin_audit_logs")
            .fetch_one(&pool)
            .await
            .unwrap()
            > audit_before
    );
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM strikes WHERE order_id = $1",
            id
        )
        .await,
        0,
        "tanpa strike otomatis"
    );
    // status yang tak bisa dibatalkan paksa
    let (st, v) = a_call(
        &r,
        &ops,
        "POST",
        &format!("/admin/orders/{stuck}/force-cancel"),
        Some(json!({"reason": "coba saja"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION")
    );
    // pembeli dan penjual tidak boleh ke admin
    let (st, _, _) = call(
        &r,
        "GET",
        "/admin/orders",
        &w.seller.token,
        SELLER_APP,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
}
