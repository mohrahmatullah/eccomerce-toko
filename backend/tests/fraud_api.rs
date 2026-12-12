#![allow(dead_code)]
//! fraud-reputation 3.6-3.11, 3.14: strike penjual, reset (SUPER only), banding, blacklist (cache perangkat) dan matriks
//! RBAC/IDOR lewat router sungguhan.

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

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn add_strikes(pool: &PgPool, user: Uuid, target: &str, n: i32) {
    for _ in 0..n {
        sqlx::query("INSERT INTO strikes (id, target, user_id, code, points, expires_at, created_by) VALUES (gen_random_uuid(), $1::strike_target, $2, 'SELLER_TIMEOUT', 1, now() + interval '60 days', 'SYSTEM')")
            .bind(target).bind(user).execute(pool).await.unwrap();
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn seller_strikes_own_only_role_checked_and_warning(pool: PgPool) {
    let r = rig(&pool).await;
    let w1 = world(&r, &pool).await;
    let w2 = world(&r, &pool).await;
    add_strikes(&pool, w1.seller.id, "SELLER", 3).await;
    add_strikes(&pool, w2.seller.id, "SELLER", 1).await;
    // parameter pemilik diabaikan: hanya milik sendiri
    let (st, v) = s(
        &r,
        &w1.seller,
        "GET",
        &format!("/seller/strikes?user_id={}", w2.seller.id),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["items"].as_array().unwrap().len(), 3);
    assert_eq!(v["data"]["warning"], true);
    let (_, v2) = s(&r, &w2.seller, "GET", "/seller/strikes", None).await;
    assert_eq!(v2["data"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(v2["data"]["warning"], false);
    // pembeli ditolak
    let by = buyer(&r, &pool).await;
    let (st, v) = b(&r, &by, "GET", "/seller/strikes", None).await;
    assert!(st == StatusCode::FORBIDDEN, "{st} {v}");
    // tanpa kredensial
    let (st, _, _) = call(
        &r,
        "GET",
        "/seller/strikes",
        "bukan-token",
        SELLER_APP,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn admin_reset_super_only_requires_reason_and_audits(pool: PgPool) {
    let r = rig(&pool).await;
    let by = buyer(&r, &pool).await;
    add_strikes(&pool, by.id, "BUYER", 3).await;
    sqlx::query("UPDATE buyer_profiles SET cod_blocked_until = now() + interval '3 days' WHERE user_id = $1").bind(by.id).execute(&pool).await.unwrap();
    let path = format!("/admin/users/{}/strikes/reset", by.id);
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let (st, v) = a_call(&r, &ops, "POST", &path, Some(json!({"reason": "banding"}))).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{v}");
    let sup = admin(&r, &pool, "SUPER_ADMIN").await;
    sqlx::query("UPDATE users SET reauth_at = now() WHERE role = 'ADMIN'")
        .execute(&pool)
        .await
        .unwrap();
    let (st, v) = a_call(&r, &sup, "POST", &path, Some(json!({}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
    let before = count(&pool, "SELECT count(*) FROM admin_audit_logs").await;
    let (st, v) = a_call(
        &r,
        &sup,
        "POST",
        &path,
        Some(json!({"reason": "banding diterima"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["cancelled"], 3);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM admin_audit_logs").await,
        before + 1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM buyer_profiles WHERE cod_blocked_until IS NOT NULL"
        )
        .await,
        0
    );
    // pengguna tak dikenal -> 404
    let (st, _) = a_call(
        &r,
        &sup,
        "POST",
        &format!("/admin/users/{}/strikes/reset", Uuid::new_v4()),
        Some(json!({"reason": "x"})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn appeals_only_when_sanctioned_and_reason_required(pool: PgPool) {
    let r = rig(&pool).await;
    let by = buyer(&r, &pool).await;
    let (st, v) = b(
        &r,
        &by,
        "POST",
        "/me/appeals",
        Some(json!({"reason": "mohon tinjau"})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{v}");
    sqlx::query("UPDATE buyer_profiles SET cod_blocked_until = now() + interval '3 days' WHERE user_id = $1").bind(by.id).execute(&pool).await.unwrap();
    let (st, v) = b(
        &r,
        &by,
        "POST",
        "/me/appeals",
        Some(json!({"reason": "  "})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
    assert_eq!(v["error"]["message"], "Alasan banding wajib diisi.");
    let (st, v) = b(
        &r,
        &by,
        "POST",
        "/me/appeals",
        Some(json!({"reason": "mohon tinjau"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM account_appeals WHERE status='OPEN'"
        )
        .await,
        1
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn blacklist_device_blocks_checkout_cache_invalidates_and_rbac(pool: PgPool) {
    let r = rig(&pool).await;
    let by = buyer(&r, &pool).await;
    // Produksi menyimpan fingerprint = hex(sha256(X-Device-Id)); fixture meniru itu.
    let raw_id = "perangkat-uji-1".to_string();
    let fp: String = {
        use sha2::{Digest, Sha256};
        Sha256::digest(raw_id.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    sqlx::query("UPDATE devices SET device_fingerprint = $2 WHERE user_id = $1")
        .bind(by.id)
        .bind(&fp)
        .execute(&pool)
        .await
        .unwrap();
    let fp = raw_id;
    let quote = |r: &Rig, a: &Actor, fp: String| {
        let req = Request::builder()
            .method("POST")
            .uri("/api/v1/buyer/checkout/quote")
            .header("authorization", format!("Bearer {}", a.token))
            .header("x-app-id", BUYER_APP)
            .header("x-app-version", "1.0.0")
            .header("x-integrity-token", "STUB-OK")
            .header("x-device-id", fp)
            .header("content-type", "application/json")
            .body(Body::from(json!({}).to_string()))
            .unwrap();
        let router = r.router.clone();
        async move {
            let res = router.oneshot(req).await.unwrap();
            let st = res.status();
            let v: Value =
                serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes())
                    .unwrap_or_default();
            (st, v)
        }
    };
    let (_, v) = quote(&r, &by, fp.clone()).await;
    assert_ne!(code(&v), "ACCOUNT_BLACKLISTED", "belum diblokir: {v}");
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    sqlx::query("UPDATE users SET reauth_at = now() WHERE role = 'ADMIN'")
        .execute(&pool)
        .await
        .unwrap();
    let path = format!("/admin/users/{}/blacklist", by.id);
    let (st, v) = a_call(
        &r,
        &ops,
        "POST",
        &path,
        Some(json!({"kind": "DEVICE", "reason": "penipuan"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (st, v) = quote(&r, &by, fp.clone()).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "ACCOUNT_BLACKLISTED"),
        "{v}"
    );
    let (st, v) = a_call(
        &r,
        &ops,
        "POST",
        &format!("{path}/revoke"),
        Some(json!({"kind": "DEVICE", "reason": "salah"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (_, v) = quote(&r, &by, fp).await;
    assert_ne!(
        code(&v),
        "ACCOUNT_BLACKLISTED",
        "cache dihapus setelah cabut: {v}"
    );
    // jenis tak valid dan peran SUPPORT_VIEWER ditolak
    let (st, _) = a_call(
        &r,
        &ops,
        "POST",
        &path,
        Some(json!({"kind": "XX", "reason": "a"})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let sv = admin(&r, &pool, "SUPPORT_VIEWER").await;
    let (st, _) = a_call(
        &r,
        &sv,
        "POST",
        &path,
        Some(json!({"kind": "PHONE", "reason": "a"})),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action LIKE 'BLACKLIST_%'"
        )
        .await,
        2
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn fraud_flags_queue_rbac(pool: PgPool) {
    let r = rig(&pool).await;
    sqlx::query("INSERT INTO fraud_flags (id, kind, subject_type, subject_id) VALUES (gen_random_uuid(), 'MOCK_GPS_REPEAT','USER','u')").execute(&pool).await.unwrap();
    let sv = admin(&r, &pool, "SUPPORT_VIEWER").await;
    let (st, v) = a_call(&r, &sv, "GET", "/admin/fraud-flags", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"].as_array().map(|a| a.len()), Some(1), "{v}");
    let by = buyer(&r, &pool).await;
    let (st, _, _) = call(&r, "GET", "/admin/fraud-flags", &by.token, BUYER_APP, None).await;
    assert!(st == StatusCode::UNAUTHORIZED || st == StatusCode::FORBIDDEN);
}
