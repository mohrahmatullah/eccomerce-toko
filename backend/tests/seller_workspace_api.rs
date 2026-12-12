#![allow(dead_code)]
//! seller-landing-dashboard 2.1-2.4: dashboard, notifikasi dan matriks peran lewat router sungguhan.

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

// ======================================================================== bantu sengketa

async fn add_strikes(pool: &PgPool, user: Uuid, target: &str, n: i32) {
    for _ in 0..n {
        sqlx::query("INSERT INTO strikes (id, target, user_id, code, points, expires_at, created_by) VALUES (gen_random_uuid(), $1::strike_target, $2, 'SELLER_TIMEOUT', 1, now() + interval '60 days', 'SYSTEM')")
            .bind(target).bind(user).execute(pool).await.unwrap();
    }
}

async fn raw_order(pool: &PgPool, w: &World, buyer: &Actor, status: &str, delivered: bool) {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, \
            recipient_name, recipient_phone, address_text, delivery_point, buyer_gps_point, store_point_snapshot, \
            store_radius_snapshot_m, distance_m, idempotency_key, delivered_at) \
         VALUES ($1, $2, $3, $4, $5, $6::order_status, 27000, 3000, 30000, 'Budi', '+628123456789', 'Jl. Melati 12', \
            (SELECT location FROM stores WHERE id = $5), (SELECT location FROM stores WHERE id = $5), \
            (SELECT location FROM stores WHERE id = $5), 3000, 1000, gen_random_uuid(), CASE WHEN $7 THEN now() END)",
    )
    .bind(id)
    .bind(format!("DDK-20261206-{}", &id.to_string()[..4]))
    .bind(id.to_string()[..8].to_owned())
    .bind(buyer.id)
    .bind(w.store)
    .bind(status)
    .bind(delivered)
    .execute(pool)
    .await
    .unwrap();
}

async fn notif(pool: &PgPool, user: Uuid, template: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO notification_outbox (id, channel, to_user_id, to_address, template, params) VALUES ($1, 'FCM', $2, 'tok', $3, '{}')")
        .bind(id).bind(user).bind(template).execute(pool).await.unwrap();
    id
}

#[sqlx::test(migrations = "../../migrations")]
async fn dashboard_metrics_period_and_isolation(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let other = world(&r, &pool).await;
    let by = buyer(&r, &pool).await;
    // kosong: semua 0
    let (st, v) = s(&r, &w.seller, "GET", "/seller/dashboard", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["data"]["orders_today"].as_i64(),
            v["data"]["cash_today"].as_i64()
        ),
        (Some(0), Some(0))
    );
    raw_order(&pool, &w, &by, "DELIVERED_PAID", true).await;
    raw_order(&pool, &w, &by, "PENDING_SELLER", false).await;
    raw_order(&pool, &w, &by, "AUTO_CANCELLED", false).await;
    raw_order(&pool, &other, &by, "DELIVERED_PAID", true).await;
    add_strikes(&pool, w.seller.id, "SELLER", 3).await;
    // store_id toko lain diabaikan
    let (_, v) = s(
        &r,
        &w.seller,
        "GET",
        &format!("/seller/dashboard?period=today&store_id={}", other.store),
        None,
    )
    .await;
    assert_eq!(v["data"]["orders_today"], 3, "{v}");
    assert_eq!(v["data"]["cash_today"], 30000);
    assert_eq!(v["data"]["active_strikes"], 3);
    assert_eq!(v["data"]["warnings"][0]["code"], "STRIKE_WARNING");
    for p in ["7d", "30d"] {
        let (st, v) = s(
            &r,
            &w.seller,
            "GET",
            &format!("/seller/dashboard?period={p}"),
            None,
        )
        .await;
        assert_eq!(
            (st, v["data"]["orders_today"].as_i64()),
            (StatusCode::OK, Some(3))
        );
    }
    // periode tidak valid
    for p in ["1y", "today%27%3B%20DROP", ""] {
        let (st, v) = s(
            &r,
            &w.seller,
            "GET",
            &format!("/seller/dashboard?period={p}"),
            None,
        )
        .await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            "{p}"
        );
    }
    // pembeli ditolak
    let (st, v) = b(&r, &by, "GET", "/seller/dashboard", None).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn dashboard_pending_store_has_status_and_zero_metrics(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let by = buyer(&r, &pool).await;
    raw_order(&pool, &w, &by, "DELIVERED_PAID", true).await;
    sqlx::query("UPDATE stores SET status='PENDING_REVIEW' WHERE id=$1")
        .bind(w.store)
        .execute(&pool)
        .await
        .unwrap();
    let (_, v) = s(&r, &w.seller, "GET", "/seller/dashboard", None).await;
    assert_eq!(v["data"]["store_status"], "PENDING_REVIEW");
    assert_eq!(
        (
            v["data"]["orders_today"].as_i64(),
            v["data"]["cash_today"].as_i64()
        ),
        (Some(0), Some(0))
    );
    assert!(v["data"]["rating"].is_null());
}

#[sqlx::test(migrations = "../../migrations")]
async fn notifications_list_read_idor_and_roles(pool: PgPool) {
    let r = rig(&pool).await;
    let a = world(&r, &pool).await;
    let c = world(&r, &pool).await;
    let n1 = notif(&pool, a.seller.id, "order_baru_penjual").await;
    let _n2 = notif(&pool, a.seller.id, "pengingat_pesanan").await;
    let theirs = notif(&pool, c.seller.id, "order_baru_penjual").await;
    let (st, v) = s(&r, &a.seller, "GET", "/seller/notifications", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"].as_array().unwrap().len(), 2);
    assert!(v["data"]
        .as_array()
        .unwrap()
        .iter()
        .all(|i| i["read"] == false));
    let (st, _) = s(
        &r,
        &a.seller,
        "POST",
        &format!("/seller/notifications/{n1}/read"),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, v) = s(&r, &a.seller, "GET", "/seller/notifications?limit=1", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    assert!(v["meta"]["next_cursor"].is_string());
    // milik orang lain: 404 dan tidak berubah
    let (st, v) = s(
        &r,
        &a.seller,
        "POST",
        &format!("/seller/notifications/{theirs}/read"),
        Some(json!({})),
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM notification_reads")
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
    // idempoten
    let (st, _) = s(
        &r,
        &a.seller,
        "POST",
        &format!("/seller/notifications/{n1}/read"),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    // pembeli ditolak
    let by = buyer(&r, &pool).await;
    for (m, p) in [
        ("GET", "/seller/notifications".to_string()),
        ("POST", format!("/seller/notifications/{n1}/read")),
    ] {
        let (st, v) = b(&r, &by, m, &p, None).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
            "{m} {p}"
        );
    }
    // tanpa kredensial
    let (st, _, _) = call(
        &r,
        "GET",
        "/seller/dashboard",
        "bukan-token",
        SELLER_APP,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn notification_reads_migration_shape(pool: PgPool) {
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM information_schema.columns WHERE table_name='notification_reads' AND column_name IN ('user_id','outbox_id','read_at')")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(n, 3);
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let id = notif(&pool, w.seller.id, "order_baru_penjual").await;
    let ins = || {
        sqlx::query("INSERT INTO notification_reads (user_id, outbox_id) VALUES ($1,$2)")
            .bind(w.seller.id)
            .bind(id)
    };
    ins().execute(&pool).await.unwrap();
    assert!(ins().execute(&pool).await.is_err(), "PK (user, outbox)");
}
