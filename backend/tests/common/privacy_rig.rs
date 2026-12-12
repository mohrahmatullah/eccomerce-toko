//! Rig router sungguhan untuk tes buyer-profile-reviews-privacy (pembeli, penjual, admin, toko, order).
#![allow(dead_code)]

use api::config::{AuthSettings, Config, NotifySettings};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use services::tokens::{hash_refresh_token, Audience};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

pub const BUYER_APP: &str = "com.daridanke.buyer";
pub const SELLER_APP: &str = "com.daridanke.seller";

pub struct Rig {
    pub router: axum::Router,
    pub state: api::state::AppState,
}
pub struct Actor {
    pub id: Uuid,
    pub token: String,
}
pub struct Admin {
    pub id: Uuid,
    pub token: String,
    pub csrf: String,
}

pub async fn rig(pool: &PgPool) -> Rig {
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

pub async fn actor(r: &Rig, pool: &PgPool, role: &str, aud: Audience, pkg: &str) -> Actor {
    let tokens = services::tokens::TokenService::from_spec(
        &r.state.config.auth.jwt_signing_keys,
        &r.state.config.auth.jwt_current_kid,
        &r.state.config.auth.jwt_issuer,
    )
    .unwrap();
    let (uid, did) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query("INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES ($1, $2::user_role, $3, 'argon2id$x', 'Uji Pembeli', 'ACTIVE')")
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

pub async fn buyer(r: &Rig, p: &PgPool) -> Actor {
    let b = actor(r, p, "BUYER", Audience::Buyer, BUYER_APP).await;
    sqlx::query("INSERT INTO buyer_profiles (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(b.id)
        .execute(p)
        .await
        .unwrap();
    b
}

pub async fn seller(r: &Rig, p: &PgPool) -> Actor {
    actor(r, p, "SELLER", Audience::Seller, SELLER_APP).await
}

pub async fn admin(r: &Rig, pool: &PgPool, role: &str) -> Admin {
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
        id,
        token: raw,
        csrf: ctx.csrf_token,
    }
}

async fn send(
    r: &Rig,
    req: axum::http::request::Builder,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (req, body) = match body {
        Some(b) => (
            req.header("content-type", "application/json"),
            Body::from(b.to_string()),
        ),
        None => (req, Body::empty()),
    };
    let res = r
        .router
        .clone()
        .oneshot(req.body(body).unwrap())
        .await
        .unwrap();
    let st = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or_default())
}

/// Panggilan pembeli dengan `X-App-Version` tertentu.
pub async fn bv(
    r: &Rig,
    a: &Actor,
    version: &str,
    m: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(m)
        .uri(format!("/api/v1{path}"))
        .header("authorization", format!("Bearer {}", a.token))
        .header("x-app-id", BUYER_APP)
        .header("x-app-version", version)
        .header("x-integrity-token", "STUB-OK");
    send(r, req, body).await
}

pub async fn b(
    r: &Rig,
    a: &Actor,
    m: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    bv(r, a, "1.0.0", m, path, body).await
}

pub async fn s(
    r: &Rig,
    a: &Actor,
    m: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(m)
        .uri(format!("/api/v1{path}"))
        .header("authorization", format!("Bearer {}", a.token))
        .header("x-app-id", SELLER_APP)
        .header("x-app-version", "1.0.0")
        .header("x-integrity-token", "STUB-OK");
    send(r, req, body).await
}

pub async fn adm(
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
        .header("x-csrf-token", &a.csrf);
    send(r, req, Some(body.unwrap_or_else(|| serde_json::json!({})))).await
}

pub fn code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("")
}

pub async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Toko ACTIVE milik penjual baru; kembalikan id toko.
pub async fn new_store(r: &Rig, pool: &PgPool) -> (Uuid, Uuid) {
    let owner = seller(r, pool).await;
    let store = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual) \
         VALUES ($1,$2,'Toko Uji',$3,'Jl. Uji 1', ST_SetSRID(ST_MakePoint(106.8166,-6.2),4326)::geography, 3000, 'ACTIVE', true)",
    )
    .bind(store).bind(owner.id).bind(format!("s-{store}"))
    .execute(pool).await.unwrap();
    (store, owner.id)
}

/// Order berstatus tertentu milik `buyer` di `store`.
pub async fn new_order(pool: &PgPool, buyer: Uuid, store: Uuid, status: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, \
                recipient_name, recipient_phone, address_text, delivery_point, buyer_gps_point, store_point_snapshot, \
                store_radius_snapshot_m, distance_m, idempotency_key) \
         VALUES ($1, $2, $3, $4, $5, $6::order_status, 100000, 10000, 110000, 'Budi', '+6281200000001', 'Jl. Mawar 5', \
                 ST_SetSRID(ST_MakePoint(106.81,-6.21),4326)::geography, ST_SetSRID(ST_MakePoint(106.81,-6.21),4326)::geography, \
                 ST_SetSRID(ST_MakePoint(106.8,-6.2),4326)::geography, 3000, 1500, gen_random_uuid())",
    )
    .bind(id)
    .bind(format!("DDK-20261211-{}", &id.simple().to_string()[..8]))
    .bind(format!("s{}", &id.simple().to_string()[..8]))
    .bind(buyer).bind(store).bind(status)
    .execute(pool).await.unwrap();
    id
}
