//! disputes-refunds: T14/T16/T21, tanggapan penjual, keputusan mediator (T17/T18/T19), ledger refund (T20),
//! job pendukung dan matriks IDOR/RBAC lewat router sungguhan. Pesanan disemai lewat SQL; tenggat dimundurkan
//! lewat SQL atau `now` eksplisit pada fungsi use case.

#![allow(dead_code)]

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

async fn product(pool: &PgPool, w: &World, stock: f64, track: bool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO products (id, store_id, category_id, name, price, unit, qty_step, min_qty, track_stock, stock, status) VALUES ($1,$2,$3,'Tomat',18000,'kg',0.5,0.5,$4,$5::numeric,'ACTIVE')")
        .bind(id).bind(w.store).bind(w.cat).bind(track).bind(stock.to_string()).execute(pool).await.unwrap();
    id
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

async fn verified_media(pool: &PgPool, owner: Uuid, purpose: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes, sha256, is_private, verified_at) VALUES ($1,$2,$3,$4,'image/jpeg',1000,'\\x00'::bytea,true,now())")
        .bind(id).bind(owner).bind(purpose).bind(format!("k/{id}")).execute(pool).await.unwrap();
    id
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

fn gps(lat: f64, lng: f64, mock: bool) -> Value {
    json!({ "lat": lat, "lng": lng, "accuracy_m": 6.0, "is_mock": mock, "provider": "fused",
            "captured_at": chrono::Utc::now().to_rfc3339() })
}

fn uid() -> String {
    Uuid::new_v4().to_string()
}

async fn open_with(
    r: &Rig,
    a: &Actor,
    order: Uuid,
    key: Option<&str>,
    body: Value,
) -> (StatusCode, HeaderMap, Value) {
    let mut req = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/buyer/orders/{order}/disputes"))
        .header("authorization", format!("Bearer {}", a.token))
        .header("x-app-id", BUYER_APP)
        .header("x-app-version", "1.0.0")
        .header("x-integrity-token", "STUB-OK")
        .header("content-type", "application/json");
    if let Some(k) = key {
        req = req.header("idempotency-key", k);
    }
    let res = r
        .router
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let (st, h) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, h, serde_json::from_slice(&bytes).unwrap_or_default())
}

async fn open(r: &Rig, a: &Actor, order: Uuid, body: Value) -> (StatusCode, Value) {
    let (s, _, v) = open_with(r, a, order, Some(&uid()), body).await;
    (s, v)
}

fn form(photos: &[Uuid]) -> Value {
    json!({
        "reason": "DAMAGED",
        "description": "Telur pecah 4 butir dari 10",
        "requested_amount": 12000,
        "media_ids": photos.iter().map(Uuid::to_string).collect::<Vec<_>>(),
    })
}

struct Ctx {
    r: Rig,
    w: World,
    bu: Actor,
    prod: Uuid,
}

async fn ctx(pool: &PgPool) -> Ctx {
    let r = rig(pool).await;
    let w = world(&r, pool).await;
    let bu = buyer(&r, pool).await;
    let prod = product(pool, &w, 10.0, false).await;
    Ctx { r, w, bu, prod }
}

async fn delivered(pool: &PgPool, c: &Ctx, hours_ago: i64) -> Uuid {
    let id = order(pool, &c.w, &c.bu, c.prod, "DELIVERED_PAID", false).await;
    sqlx::query("UPDATE orders SET delivered_at = now() - make_interval(hours => $2::int), complaint_deadline_at = now() - make_interval(hours => $2::int) + interval '24 hours' WHERE id = $1")
    .bind(id)
    .bind(hours_ago as i32)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn failed(pool: &PgPool, c: &Ctx, hours_ago: i64) -> Uuid {
    let id = order(pool, &c.w, &c.bu, c.prod, "DELIVERY_FAILED", false).await;
    sqlx::query("UPDATE orders SET delivery_failed_at = now() - make_interval(hours => $2::int) WHERE id = $1")
    .bind(id)
    .bind(hours_ago as i32)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn photos(pool: &PgPool, owner: Uuid, k: usize) -> Vec<Uuid> {
    let mut v = vec![];
    for _ in 0..k {
        v.push(verified_media(pool, owner, "DISPUTE_PHOTO").await);
    }
    v
}

/// Pesanan DELIVERED_PAID + sengketa OPEN (via API); mengembalikan (order, dispute).
async fn open_dispute(pool: &PgPool, c: &Ctx) -> (Uuid, Uuid) {
    let o = delivered(pool, c, 3).await;
    let p = photos(pool, c.bu.id, 2).await;
    let (st, v) = open(&c.r, &c.bu, o, form(&p)).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    (o, v["data"]["id"].as_str().unwrap().parse().unwrap())
}

async fn mediator(r: &Rig, pool: &PgPool) -> Admin {
    let a = admin(r, pool, "DISPUTE_MEDIATOR").await;
    sqlx::query("UPDATE users SET reauth_at = now() WHERE role = 'ADMIN' AND admin_role = 'DISPUTE_MEDIATOR'")
        .execute(pool)
        .await
        .unwrap();
    a
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

async fn dispute_status(pool: &PgPool, d: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM disputes WHERE id = $1")
        .bind(d)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn cfg(pool: &PgPool) -> db::dispute_flow::Cfg {
    let g = |k: &'static str| async move {
        sqlx::query_scalar::<_, Value>("SELECT value FROM system_settings WHERE key = $1")
            .bind(k)
            .fetch_one(pool)
            .await
            .unwrap()
            .as_i64()
            .unwrap()
    };
    db::dispute_flow::Cfg {
        window_h: g("complaint_window_hours").await,
        seller_h: g("dispute_seller_response_hours").await,
        sla_h: g("dispute_admin_sla_hours").await,
        refund_h: g("refund_settlement_hours").await,
        contest_h: g("delivery_failed_contest_hours").await,
        strike_days: g("strike_expiry_days").await,
        app_url: "https://app.test".into(),
    }
}

// ======================================================================== T14 / T16 / T21

#[sqlx::test(migrations = "../../migrations")]
async fn t16_dalam_jendela_membuat_sengketa_menahan_complete_dan_memberi_notifikasi(pool: PgPool) {
    let c = ctx(&pool).await;
    let o = delivered(&pool, &c, 3).await;
    sqlx::query("INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) VALUES (gen_random_uuid(), 'COMPLETE_ORDER', now() + interval '21 hours', $1, $2)")
        .bind(json!({"order_id": o.to_string()})).bind(format!("COMPLETE_ORDER:{o}")).execute(&pool).await.unwrap();
    let p = photos(&pool, c.bu.id, 2).await;
    let (st, v) = open(&c.r, &c.bu, o, form(&p)).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(v["data"]["status"], "OPEN");
    assert_eq!(v["data"]["reason"], "DAMAGED");
    assert_eq!(v["data"]["evidence"].as_array().unwrap().len(), 2);
    assert_eq!(status(&pool, o).await.0, "DISPUTED");
    assert_eq!(
        n(&pool, "SELECT count(*) FROM jobs WHERE payload->>'order_id' = $1::text AND job_type = 'COMPLETE_ORDER' AND status = 'SKIPPED'", o).await,
        1,
        "COMPLETE_ORDER ditahan"
    );
    for kind in ["DISPUTE_SELLER_DEADLINE", "DISPUTE_ADMIN_SLA_ALERT"] {
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE payload->>'order_id' = $1 AND job_type = $2 AND status = 'PENDING'")
                .bind(o.to_string()).bind(kind).fetch_one(&pool).await.unwrap(),
            1,
            "{kind}"
        );
    }
    assert!(
        n(&pool, "SELECT count(*) FROM notification_outbox WHERE order_id = $1 AND template = 'komplain_baru_penjual'", o).await >= 1
    );
    // seller_deadline_at = now + 24 jam, admin_sla_at = now + 72 jam
    let (sd, sla): (i64, i64) = sqlx::query_as("SELECT EXTRACT(EPOCH FROM seller_deadline_at - created_at)::bigint, EXTRACT(EPOCH FROM admin_sla_at - created_at)::bigint FROM disputes")
        .fetch_one(&pool).await.unwrap();
    assert_eq!((sd / 3600, sla / 3600), (24, 72));
    // riwayat status ditulis
    assert_eq!(
        n(&pool, "SELECT count(*) FROM order_status_history WHERE order_id = $1 AND to_status = 'DISPUTED' AND actor = 'BUYER'", o).await,
        1
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn t14_pembeli_menolak_saat_diantar_dan_penjual_ditolak_403(pool: PgPool) {
    let c = ctx(&pool).await;
    let o = order(&pool, &c.w, &c.bu, c.prod, "OUT_FOR_DELIVERY", false).await;
    // R1: penjual tidak boleh memicu T14
    let (st, v) = open(&c.r, &c.bu, o, json!({"reason": "WRONG_ITEM", "description": "Barang tidak sesuai pesanan", "requested_amount": 39000, "media_ids": [verified_media(&pool, c.bu.id, "DISPUTE_PHOTO").await]})).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(status(&pool, o).await.0, "DISPUTED");
    // PIN tidak lagi dapat diverifikasi penjual
    let (st, v) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/orders/{o}/deliver"),
        Some(json!({"pin": "123456", "gps": gps(LAT, LNG, false)})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{v}");

    let o2 = order(&pool, &c.w, &c.bu, c.prod, "OUT_FOR_DELIVERY", false).await;
    let (st, _, v) = call(
        &c.r,
        "POST",
        &format!("/buyer/orders/{o2}/disputes"),
        &c.w.seller.token,
        SELLER_APP,
        Some(form(&[])),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    assert_eq!(v["error"]["message"], "Anda tidak berhak mengakses ini.");
    assert_eq!(status(&pool, o2).await.0, "OUT_FOR_DELIVERY");
}

#[sqlx::test(migrations = "../../migrations")]
async fn jendela_komplain_habis_422_dan_status_lain_ditolak(pool: PgPool) {
    let c = ctx(&pool).await;
    let o = delivered(&pool, &c, 25).await;
    let p = photos(&pool, c.bu.id, 1).await;
    let (st, v) = open(&c.r, &c.bu, o, form(&p)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "COMPLAINT_WINDOW_CLOSED"),
        "{v}"
    );
    assert_eq!(
        v["error"]["message"],
        "Batas waktu komplain sudah berakhir."
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM disputes").await, 0);
    assert_eq!(status(&pool, o).await.0, "DELIVERED_PAID");
    let pending = order(&pool, &c.w, &c.bu, c.prod, "PREPARING", false).await;
    let (st, v) = open(&c.r, &c.bu, pending, form(&p)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION"),
        "{v}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn form_tidak_valid_400_tanpa_sengketa(pool: PgPool) {
    let c = ctx(&pool).await;
    let o = delivered(&pool, &c, 2).await;
    let p1 = photos(&pool, c.bu.id, 1).await;
    let six = photos(&pool, c.bu.id, 6).await;
    let cases = [
        json!({"reason":"DAMAGED","description":"pendek","requested_amount":1000,"media_ids":p1}),
        json!({"reason":"DAMAGED","description":"Telur pecah 4 butir","requested_amount":1000}),
        json!({"reason":"DAMAGED","description":"Telur pecah 4 butir","requested_amount":1000,"media_ids":six}),
        json!({"reason":"DAMAGED","description":"Telur pecah 4 butir","requested_amount":39001,"media_ids":p1}),
        json!({"reason":"DAMAGED","description":"Telur pecah 4 butir","requested_amount":0,"media_ids":p1}),
        json!({"reason":"BAD","description":"Telur pecah 4 butir","requested_amount":1000,"media_ids":p1}),
        json!({"description":"Telur pecah 4 butir","requested_amount":1000,"media_ids":p1}),
        json!({"reason":"DAMAGED","description":"x".repeat(1001),"requested_amount":1000,"media_ids":p1}),
        json!({"reason":"DAMAGED","description":"Telur pecah 4 butir","requested_amount":1000,"media_ids":p1,"items":[{"order_item_id":uid(),"qty":1}]}),
        json!({"reason":"DAMAGED","description":"Telur pecah 4 butir","requested_amount":1000,"media_ids":p1,"extra":1}),
    ];
    for (i, body) in cases.into_iter().enumerate() {
        let (st, v) = open(&c.r, &c.bu, o, body).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            "kasus {i}: {v}"
        );
    }
    assert_eq!(count(&pool, "SELECT count(*) FROM disputes").await, 0);
    // NOT_RECEIVED dan OVERCHARGED tanpa foto diterima
    let (st, v) = open(&c.r, &c.bu, o, json!({"reason":"NOT_RECEIVED","description":"Barang tidak pernah sampai","requested_amount":39000})).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn video_dan_item_valid_diterima_dan_dua_video_ditolak(pool: PgPool) {
    let c = ctx(&pool).await;
    let o = delivered(&pool, &c, 2).await;
    let item: Uuid = sqlx::query_scalar("SELECT id FROM order_items WHERE order_id = $1")
        .bind(o)
        .fetch_one(&pool)
        .await
        .unwrap();
    let p = photos(&pool, c.bu.id, 1).await;
    let v1 = verified_media(&pool, c.bu.id, "DISPUTE_VIDEO").await;
    let v2 = verified_media(&pool, c.bu.id, "DISPUTE_VIDEO").await;
    let mut ids: Vec<String> = p.iter().map(Uuid::to_string).collect();
    ids.extend([v1.to_string(), v2.to_string()]);
    let body = json!({"reason":"DAMAGED","description":"Telur pecah 4 butir","requested_amount":12000,"media_ids":ids,"items":[{"order_item_id":item,"qty":1}]});
    let (st, v) = open(&c.r, &c.bu, o, body).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "{v}"
    );
    let body = json!({"reason":"DAMAGED","description":"Telur pecah 4 butir","requested_amount":12000,"media_ids":[p[0], v1],"items":[{"order_item_id":item,"qty":1}]});
    let (st, v) = open(&c.r, &c.bu, o, body).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(v["data"]["items"][0]["qty"], 1.0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn bukti_palsu_atau_milik_orang_lain_ditolak(pool: PgPool) {
    let c = ctx(&pool).await;
    let o = delivered(&pool, &c, 2).await;
    // magic-bytes salah = tidak pernah terverifikasi
    let bad = Uuid::new_v4();
    sqlx::query("INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes, is_private) VALUES ($1,$2,'DISPUTE_PHOTO',$3,'image/jpeg',10,true)")
        .bind(bad).bind(c.bu.id).bind(format!("k/{bad}")).execute(&pool).await.unwrap();
    let (st, v) = open(&c.r, &c.bu, o, form(&[bad])).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "{v}"
    );
    // purpose salah
    let wrong = verified_media(&pool, c.bu.id, "AVATAR").await;
    let (st, v) = open(&c.r, &c.bu, o, form(&[wrong])).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "{v}"
    );
    // milik pembeli lain
    let other = buyer(&c.r, &pool).await;
    let theirs = verified_media(&pool, other.id, "DISPUTE_PHOTO").await;
    let (st, v) = open(&c.r, &c.bu, o, form(&[theirs])).await;
    assert_eq!((st, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"), "{v}");
    assert_eq!(count(&pool, "SELECT count(*) FROM disputes").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn idempotency_key_wajib_replay_dan_payload_beda(pool: PgPool) {
    let c = ctx(&pool).await;
    let o = delivered(&pool, &c, 2).await;
    let p = photos(&pool, c.bu.id, 2).await;
    let (st, _, v) = open_with(&c.r, &c.bu, o, None, form(&p)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "{v}"
    );
    let key = uid();
    let (st, _, v1) = open_with(&c.r, &c.bu, o, Some(&key), form(&p)).await;
    assert_eq!(st, StatusCode::CREATED, "{v1}");
    let (st, h, v2) = open_with(&c.r, &c.bu, o, Some(&key), form(&p)).await;
    assert_eq!(st, StatusCode::OK, "{v2}");
    assert_eq!(
        h.get("idempotent-replay").map(|x| x.to_str().unwrap()),
        Some("true")
    );
    assert_eq!(v1["data"]["id"], v2["data"]["id"]);
    let mut other = form(&p);
    other["description"] = json!("Deskripsi lain yang berbeda");
    let (st, _, v) = open_with(&c.r, &c.bu, o, Some(&key), other).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "IDEMPOTENCY_KEY_REUSED"),
        "{v}"
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM disputes").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn sengketa_ganda_409_dan_dua_request_bersamaan_satu_sukses(pool: PgPool) {
    let c = ctx(&pool).await;
    let (o, _) = open_dispute(&pool, &c).await;
    let p = photos(&pool, c.bu.id, 1).await;
    let (st, v) = open(&c.r, &c.bu, o, form(&p)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "ALREADY_EXISTS"),
        "{v}"
    );
    assert_eq!(
        v["error"]["message"],
        "Sudah ada komplain aktif untuk pesanan ini."
    );

    let o2 = delivered(&pool, &c, 2).await;
    let (a, b2) = tokio::join!(
        open(&c.r, &c.bu, o2, form(&p)),
        open(&c.r, &c.bu, o2, form(&p))
    );
    let mut sts = [a.0, b2.0];
    sts.sort();
    assert_eq!(
        sts,
        [StatusCode::CREATED, StatusCode::CONFLICT],
        "{a:?} {b2:?}"
    );
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM disputes WHERE order_id = $1",
            o2
        )
        .await,
        1
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn t21_sanggah_dalam_jendela_t19_dan_final(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let o = failed(&pool, &c, 10).await;
    let (st, v) = open(
        &c.r,
        &c.bu,
        o,
        json!({"description": "Saya ada di rumah sepanjang hari", "requested_amount": 0}),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(v["data"]["reason"], "DELIVERY_FAILED_CONTEST");
    let d: Uuid = v["data"]["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(status(&pool, o).await.0, "DISPUTED");
    // tidak ada job tenggat penjual untuk sanggahan
    assert_eq!(n(&pool, "SELECT count(*) FROM jobs WHERE payload->>'order_id' = $1::text AND job_type = 'DISPUTE_SELLER_DEADLINE'", o).await, 0);
    // keputusan refund tidak berlaku pada sanggahan
    let path = format!("/admin/disputes/{d}/decision");
    let (st, v) = a_call(
        &c.r,
        &md,
        "POST",
        &path,
        Some(json!({"decision": "REFUND_FULL", "note": "x"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "{v}"
    );
    // penjual tidak dapat menyetujui sanggahan
    let (st, v) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/disputes/{d}/respond"),
        Some(json!({"action": "ACCEPT"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "{v}"
    );
    let (st, v) = a_call(&c.r, &md, "POST", &path, Some(json!({"decision": "DELIVERY_FAILED_UPHELD", "note": "Penjual menunggu 20 menit, bukti foto valid"}))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(status(&pool, o).await.0, "DELIVERY_FAILED");
    assert_eq!(dispute_status(&pool, d).await, "RESOLVED_DELIVERY_FAILED");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM orders WHERE id = $1 AND delivery_failed_final_at IS NOT NULL",
            o
        )
        .await,
        1
    );
    let (_, v) = b(&c.r, &c.bu, "GET", &format!("/buyer/orders/{o}"), None).await;
    assert_eq!(v["data"]["is_final"], true);
    // sanggah kedua ditolak
    let (st, v) = open(
        &c.r,
        &c.bu,
        o,
        json!({"description": "Saya ingin menyanggah lagi", "requested_amount": 0}),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "COMPLAINT_WINDOW_CLOSED"),
        "{v}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn t21_di_luar_jendela_422_dan_job_finalisasi(pool: PgPool) {
    let c = ctx(&pool).await;
    let o = failed(&pool, &c, 25).await;
    let (st, v) = open(
        &c.r,
        &c.bu,
        o,
        json!({"description": "Saya ada di rumah sepanjang hari", "requested_amount": 0}),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "COMPLAINT_WINDOW_CLOSED"),
        "{v}"
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM disputes").await, 0);
    // job final menutup jendela; sebelum waktunya tidak melakukan apa-apa
    let o2 = failed(&pool, &c, 10).await;
    let mut conn = pool.acquire().await.unwrap();
    let now = chrono::Utc::now();
    assert!(
        !db::dispute_flow::finalize_delivery_failed(&mut conn, o2, 24, now)
            .await
            .unwrap()
    );
    assert!(db::dispute_flow::finalize_delivery_failed(
        &mut conn,
        o2,
        24,
        now + chrono::Duration::hours(15)
    )
    .await
    .unwrap());
    assert!(
        !db::dispute_flow::finalize_delivery_failed(
            &mut conn,
            o2,
            24,
            now + chrono::Duration::hours(16)
        )
        .await
        .unwrap(),
        "idempoten"
    );
    drop(conn);
    let (st, v) = open(
        &c.r,
        &c.bu,
        o2,
        json!({"description": "Saya ada di rumah sepanjang hari", "requested_amount": 0}),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "COMPLAINT_WINDOW_CLOSED"),
        "{v}"
    );
}

// ======================================================================== tanggapan penjual

#[sqlx::test(migrations = "../../migrations")]
async fn penjual_setuju_menjalankan_t17_dan_membuat_ledger_dan_strike(pool: PgPool) {
    let c = ctx(&pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let (st, v) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/disputes/{d}/respond"),
        Some(json!({"action": "ACCEPT"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(status(&pool, o).await.0, "REFUNDED");
    assert_eq!(dispute_status(&pool, d).await, "RESOLVED_REFUND");
    let (amount, st2, due): (i64, String, i64) = sqlx::query_as("SELECT amount, status::text, EXTRACT(EPOCH FROM due_at - created_at)::bigint FROM refund_ledger WHERE dispute_id = $1").bind(d).fetch_one(&pool).await.unwrap();
    assert_eq!((amount, st2.as_str(), due / 3600), (12000, "PENDING", 48));
    assert_eq!(
        n(&pool, "SELECT count(*) FROM strikes WHERE order_id = $1 AND code = 'SELLER_DISPUTE_LOST' AND target = 'SELLER'", o).await,
        1
    );
    assert_eq!(n(&pool, "SELECT count(*) FROM jobs WHERE payload->>'order_id' = $1::text AND job_type = 'REFUND_SETTLEMENT_CHECK' AND status = 'PENDING'", o).await, 1);
    // tanggapan kedua ditolak
    let (st, v) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/disputes/{d}/respond"),
        Some(json!({"action": "ACCEPT"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION"),
        "{v}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn penjual_membantah_dengan_bukti_dan_validasi_tanggapan(pool: PgPool) {
    let c = ctx(&pool).await;
    let (_, d) = open_dispute(&pool, &c).await;
    let path = format!("/seller/disputes/{d}/respond");
    for body in [
        json!({"action": "NOPE"}),
        json!({"action": "CONTEST"}),
        json!({"action": "CONTEST", "message": "x".repeat(1001)}),
        json!({"action": "CONTEST", "message": "Foto tidak cocok", "media_ids": [uid()]}),
    ] {
        let (st, v) = s(&c.r, &c.w.seller, "POST", &path, Some(body)).await;
        assert!(
            st == StatusCode::BAD_REQUEST || st == StatusCode::NOT_FOUND,
            "{st} {v}"
        );
    }
    assert_eq!(dispute_status(&pool, d).await, "OPEN");
    let photo = verified_media(&pool, c.w.seller.id, "DISPUTE_PHOTO").await;
    let (st, v) = s(&c.r, &c.w.seller, "POST", &path, Some(json!({"action": "CONTEST", "message": "Telur dikirim utuh, foto tidak cocok", "media_ids": [photo]}))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "SELLER_RESPONDED");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM dispute_evidence WHERE dispute_id = $1 AND side = 'SELLER'",
            d
        )
        .await,
        1
    );
    let (st, v) = s(
        &c.r,
        &c.w.seller,
        "GET",
        &format!("/seller/disputes/{d}"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "SELLER_RESPONDED");
    assert!(v["data"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["role"] == "SELLER"));
    // bukti susulan hanya setelah menanggapi
    let (st, _) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/disputes/{d}/messages"),
        Some(json!({"body": "Bukti tambahan"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn tanggapan_setelah_tenggat_ditolak_dan_job_menganggap_setuju(pool: PgPool) {
    let c = ctx(&pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let cfg = cfg(&pool).await;
    let now = chrono::Utc::now();
    // belum jatuh tempo -> lewati
    let mut tx = pool.begin().await.unwrap();
    assert!(
        db::dispute_flow::seller_deadline(&mut tx, o, &cfg, now + chrono::Duration::hours(23))
            .await
            .unwrap()
            .is_none()
    );
    // 24 jam + 1 detik -> setuju otomatis
    let p = db::dispute_flow::seller_deadline(
        &mut tx,
        o,
        &cfg,
        now + chrono::Duration::hours(24) + chrono::Duration::seconds(1),
    )
    .await
    .unwrap();
    assert!(p.is_some());
    tx.commit().await.unwrap();
    assert_eq!(status(&pool, o).await.0, "REFUNDED");
    assert_eq!(dispute_status(&pool, d).await, "RESOLVED_REFUND");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM refund_ledger WHERE dispute_id = $1 AND status = 'PENDING'",
            d
        )
        .await,
        1
    );
    // idempoten
    let mut tx = pool.begin().await.unwrap();
    assert!(
        db::dispute_flow::seller_deadline(&mut tx, o, &cfg, now + chrono::Duration::hours(30))
            .await
            .unwrap()
            .is_none()
    );
    tx.rollback().await.unwrap();

    // sudah membantah -> job dilewati
    let (o2, d2) = open_dispute(&pool, &c).await;
    let (st, _) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/disputes/{d2}/respond"),
        Some(json!({"action": "CONTEST", "message": "Barang utuh"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let mut tx = pool.begin().await.unwrap();
    assert!(db::dispute_flow::seller_deadline(
        &mut tx,
        o2,
        &cfg,
        now + chrono::Duration::hours(30)
    )
    .await
    .unwrap()
    .is_none());
    tx.rollback().await.unwrap();

    // lewat tenggat tetapi job belum jalan -> penjual tidak bisa lagi menanggapi
    let (_, d3) = open_dispute(&pool, &c).await;
    sqlx::query(
        "UPDATE disputes SET seller_deadline_at = now() - interval '1 minute' WHERE id = $1",
    )
    .bind(d3)
    .execute(&pool)
    .await
    .unwrap();
    let (st, v) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/disputes/{d3}/respond"),
        Some(json!({"action": "CONTEST", "message": "Terlambat"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION"),
        "{v}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn runner_menjalankan_handler_tenggat_penjual_lewat_antrean_job(pool: PgPool) {
    let c = ctx(&pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    sqlx::query(
        "UPDATE disputes SET seller_deadline_at = now() - interval '1 second' WHERE id = $1",
    )
    .bind(d)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE jobs SET run_at = now() - interval '1 second' WHERE payload->>'order_id' = $1 AND job_type = 'DISPUTE_SELLER_DEADLINE'").bind(o.to_string()).execute(&pool).await.unwrap();
    let mut runner = worker::Runner::new(pool.clone());
    worker::handlers::disputes::register(
        &mut runner,
        std::sync::Arc::new(worker::handlers::orders::OrderCtx {
            pool: pool.clone(),
            clock: std::sync::Arc::new(domain::clock::SystemClock),
            app_url: "https://app.test".into(),
            redis: None,
        }),
    );
    let rep = runner.run_once().await.unwrap();
    assert_eq!(rep.failed, 0);
    assert_eq!(status(&pool, o).await.0, "REFUNDED");
}

// ======================================================================== keputusan mediator

#[sqlx::test(migrations = "../../migrations")]
async fn mediator_refund_parsial_ledger_audit_dan_notifikasi(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let path = format!("/admin/disputes/{d}/decision");
    // tanpa catatan / tanpa nominal / nominal salah
    for (body, msg) in [
        (
            json!({"decision": "REFUND_PARTIAL", "amount": 9000}),
            "Catatan keputusan wajib diisi.",
        ),
        (
            json!({"decision": "REFUND_PARTIAL", "amount": 9000, "note": "   "}),
            "Catatan keputusan wajib diisi.",
        ),
        (
            json!({"decision": "REFUND_PARTIAL", "note": "Sebagian rusak"}),
            "Nominal wajib diisi.",
        ),
        (
            json!({"decision": "REFUND_PARTIAL", "amount": 39001, "note": "Terlalu besar"}),
            "Nominal melebihi total pesanan.",
        ),
        (
            json!({"decision": "REFUND_PARTIAL", "amount": 0, "note": "Nol"}),
            "Nominal harus lebih dari nol.",
        ),
    ] {
        let (st, v) = a_call(&c.r, &md, "POST", &path, Some(body)).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            "{v}"
        );
        assert_eq!(v["error"]["message"], msg);
    }
    assert_eq!(dispute_status(&pool, d).await, "OPEN");
    assert_eq!(count(&pool, "SELECT count(*) FROM refund_ledger").await, 0);
    let audit_before = count(&pool, "SELECT count(*) FROM admin_audit_logs").await;
    let (st, v) = a_call(&c.r, &md, "POST", &path, Some(json!({"decision": "REFUND_PARTIAL", "amount": 9000, "note": "Foto menunjukkan 3 butir pecah"}))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "RESOLVED_REFUND");
    assert_eq!(status(&pool, o).await.0, "REFUNDED");
    let (amount, by): (i64, Option<Uuid>) =
        sqlx::query_as("SELECT decision_amount, decided_by FROM disputes WHERE id = $1")
            .bind(d)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(amount, 9000);
    assert!(by.is_some());
    assert_eq!(
        n(
            &pool,
            "SELECT amount FROM refund_ledger WHERE dispute_id = $1",
            d
        )
        .await,
        9000
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM admin_audit_logs").await,
        audit_before + 1
    );
    assert!(n(&pool, "SELECT count(*) FROM notification_outbox WHERE order_id = $1 AND template = 'keputusan_sengketa'", o).await >= 1);
    // order REFUNDED final: UPDATE langsung ditolak trigger
    let r = sqlx::query("UPDATE orders SET status = 'COMPLETED' WHERE id = $1")
        .bind(o)
        .execute(&pool)
        .await;
    assert!(r.is_err());
}

#[sqlx::test(migrations = "../../migrations")]
async fn refund_penuh_memakai_total_dan_reject_bisa_menandai_klaim_fiktif(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let (st, v) = a_call(
        &c.r,
        &md,
        "POST",
        &format!("/admin/disputes/{d}/decision"),
        Some(json!({"decision": "REFUND_FULL", "amount": 5, "note": "Barang rusak total"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["amount"], 39000);
    assert_eq!(
        n(
            &pool,
            "SELECT amount FROM refund_ledger WHERE order_id = $1",
            o
        )
        .await,
        39000
    );

    let (o2, d2) = open_dispute(&pool, &c).await;
    let (st, v) = a_call(&c.r, &md, "POST", &format!("/admin/disputes/{d2}/decision"), Some(json!({"decision": "REJECT_COMPLAINT", "false_claim": true, "note": "Log PIN dan GPS valid, foto tidak cocok"}))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(status(&pool, o2).await.0, "COMPLETED");
    assert_eq!(dispute_status(&pool, d2).await, "RESOLVED_REJECTED");
    assert_eq!(n(&pool, "SELECT count(*) FROM strikes WHERE order_id = $1 AND code = 'BUYER_FALSE_CLAIM' AND target = 'BUYER'", o2).await, 1);
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM refund_ledger WHERE order_id = $1",
            o2
        )
        .await,
        0
    );

    let (o3, d3) = open_dispute(&pool, &c).await;
    let (st, _) = a_call(
        &c.r,
        &md,
        "POST",
        &format!("/admin/disputes/{d3}/decision"),
        Some(json!({"decision": "REJECT_COMPLAINT", "note": "Tidak terbukti"})),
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
        0,
        "tanpa tanda fiktif tidak ada strike"
    );
    // keputusan tak dikenal
    let (_, d4) = open_dispute(&pool, &c).await;
    let (st, _) = a_call(
        &c.r,
        &md,
        "POST",
        &format!("/admin/disputes/{d4}/decision"),
        Some(json!({"decision": "MINTA_BUKTI", "note": "x"})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../../migrations")]
async fn keputusan_ganda_dan_bersamaan_hanya_satu_ledger(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let md2 = mediator(&c.r, &pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let path = format!("/admin/disputes/{d}/decision");
    let body = json!({"decision": "REFUND_FULL", "note": "Barang rusak"});
    let (a, b2) = tokio::join!(
        a_call(&c.r, &md, "POST", &path, Some(body.clone())),
        a_call(&c.r, &md2, "POST", &path, Some(body.clone()))
    );
    let mut sts = [a.0, b2.0];
    sts.sort();
    assert_eq!(sts, [StatusCode::OK, StatusCode::CONFLICT], "{a:?} {b2:?}");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM refund_ledger WHERE order_id = $1",
            o
        )
        .await,
        1
    );
    let (st, v) = a_call(
        &c.r,
        &md,
        "POST",
        &path,
        Some(json!({"decision": "REJECT_COMPLAINT", "note": "Ubah pikiran"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION"),
        "{v}"
    );
    assert_eq!(status(&pool, o).await.0, "REFUNDED");
}

#[sqlx::test(migrations = "../../migrations")]
async fn peran_admin_dan_reauth_pada_keputusan(pool: PgPool) {
    let c = ctx(&pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let ops = admin(&c.r, &pool, "OPS_ADMIN").await;
    let viewer = admin(&c.r, &pool, "SUPPORT_VIEWER").await;
    let body = json!({"decision": "REFUND_FULL", "note": "Barang rusak"});
    let path = format!("/admin/disputes/{d}/decision");
    for a in [&ops, &viewer] {
        let (st, v) = a_call(&c.r, a, "POST", &path, Some(body.clone())).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
            "{v}"
        );
        let (st, v) = a_call(
            &c.r,
            a,
            "POST",
            &format!("/admin/disputes/{d}/request-evidence"),
            Some(json!({"to": "SELLER", "message": "Mohon bukti"})),
        )
        .await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
            "{v}"
        );
        let (st, _) = a_call(&c.r, a, "GET", &format!("/admin/disputes/{d}"), None).await;
        assert_eq!(st, StatusCode::OK, "semua sub-peran admin boleh membaca");
    }
    assert_eq!(status(&pool, o).await.0, "DISPUTED");
    // mediator tanpa re-auth dalam jendela ditolak
    let md = admin(&c.r, &pool, "DISPUTE_MEDIATOR").await;
    sqlx::query("UPDATE users SET reauth_at = now() - interval '1 hour' WHERE id = (SELECT id FROM users WHERE admin_role = 'DISPUTE_MEDIATOR')").execute(&pool).await.unwrap();
    let (st, _) = a_call(&c.r, &md, "POST", &path, Some(body.clone())).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(status(&pool, o).await.0, "DISPUTED");
    sqlx::query("UPDATE users SET reauth_at = now() WHERE admin_role = 'DISPUTE_MEDIATOR'")
        .execute(&pool)
        .await
        .unwrap();
    let (st, v) = a_call(&c.r, &md, "POST", &path, Some(body)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn antrean_admin_urut_sla_dan_detail_memuat_log_pin_gps(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let (o1, d1) = open_dispute(&pool, &c).await;
    let (_, d2) = open_dispute(&pool, &c).await;
    sqlx::query("UPDATE disputes SET admin_sla_at = now() - interval '1 hour' WHERE id = $1")
        .bind(d2)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO order_handovers (order_id, pin_hash, pin_encrypted, expires_at, verified_at, seller_distance_m, seller_gps) VALUES ($1,'h','\\x00'::bytea, now() + interval '1 hour', now() - interval '3 hours', 42, ST_SetSRID(ST_MakePoint($2,$3),4326)::geography)")
        .bind(o1).bind(LNG).bind(LAT).execute(&pool).await.unwrap();
    let (st, v) = a_call(&c.r, &md, "GET", "/admin/disputes?queue=true", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let ids: Vec<&str> = v["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids[0], d2.to_string(), "SLA terlama di atas");
    assert_eq!(v["data"][0]["sla_overdue"], true);
    assert_eq!(v["data"][1]["sla_overdue"], false);
    let (st, v) = a_call(&c.r, &md, "GET", &format!("/admin/disputes/{d1}"), None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["handover"]["seller_distance_m"], 42);
    assert!(v["data"]["handover"]["verified_at"].is_string());
    assert!(v["data"]["handover"]["seller_gps"]["lat"].is_f64());
    assert!(!v.to_string().contains("pin_hash"));
    // NOT_RECEIVED tanpa foto tetap diterima dan muncul di panel
    let (st, v) = a_call(&c.r, &md, "GET", "/admin/disputes?status=BAD", None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
}

// ======================================================================== pesan, bukti, retur

#[sqlx::test(migrations = "../../migrations")]
async fn pesan_pembeli_maksimal_sepuluh_dan_minta_bukti(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let path = format!("/buyer/disputes/{d}/messages");
    for i in 0..10 {
        let (st, v) = b(
            &c.r,
            &c.bu,
            "POST",
            &path,
            Some(json!({"body": format!("Pesan {i}")})),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{i}: {v}");
    }
    let (st, v) = b(
        &c.r,
        &c.bu,
        "POST",
        &path,
        Some(json!({"body": "Pesan ke-11"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "DISPUTE_MESSAGE_LIMIT"),
        "{v}"
    );
    assert_eq!(v["error"]["message"], "Batas 10 pesan tercapai.");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM dispute_messages WHERE dispute_id = $1 AND sender_role = 'BUYER'",
            d
        )
        .await,
        10
    );
    // validasi pesan
    let (st, _) = b(&c.r, &c.bu, "POST", &path, Some(json!({"body": " "}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    // minta bukti oleh mediator (tidak dihitung batas pembeli)
    let (st, v) = a_call(
        &c.r,
        &md,
        "POST",
        &format!("/admin/disputes/{d}/request-evidence"),
        Some(json!({"to": "SELLER", "message": "Mohon foto kemasan"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(dispute_status(&pool, d).await, "UNDER_REVIEW");
    assert_eq!(n(&pool, "SELECT count(*) FROM dispute_messages WHERE dispute_id = $1 AND sender_role = 'ADMIN' AND to_role = 'SELLER'", d).await, 1);
    let (st, _) = a_call(
        &c.r,
        &md,
        "POST",
        &format!("/admin/disputes/{d}/request-evidence"),
        Some(json!({"to": "ADMIN", "message": "x"})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    // penjual masih bisa menanggapi? tidak (bukan OPEN) tetapi bisa memberi bukti susulan
    let (st, _) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/disputes/{d}/messages"),
        Some(json!({"body": "Ini foto kemasan"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let (_, v) = b(&c.r, &c.bu, "GET", &format!("/buyer/disputes/{d}"), None).await;
    assert!(v["data"]["messages"].as_array().unwrap().len() >= 12);
    let _ = o;
}

#[sqlx::test(migrations = "../../migrations")]
async fn retur_dua_sisi_dan_status_ledger(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let (_, d) = open_dispute(&pool, &c).await;
    // retur sebelum keputusan ditolak
    let (st, _) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/disputes/{d}/return-picked-up"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    let (st, v) = a_call(&c.r, &md, "POST", &format!("/admin/disputes/{d}/decision"), Some(json!({"decision": "REFUND_FULL", "return_required": true, "note": "Barang harus dikembalikan"}))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    // pembeli tidak bisa mengonfirmasi sebelum penjual mengambil
    let (st, _) = b(
        &c.r,
        &c.bu,
        "POST",
        &format!("/buyer/disputes/{d}/return/confirm"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    let (st, v) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/disputes/{d}/return-picked-up"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (_, v) = b(&c.r, &c.bu, "GET", &format!("/buyer/disputes/{d}"), None).await;
    assert_eq!(v["data"]["return_status"], "PICKED_UP");
    let (st, _) = b(
        &c.r,
        &c.bu,
        "POST",
        &format!("/buyer/disputes/{d}/return/confirm"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, v) = s(
        &c.r,
        &c.w.seller,
        "GET",
        &format!("/seller/disputes/{d}"),
        None,
    )
    .await;
    assert_eq!(v["data"]["return_status"], "CONFIRMED");
}

// ======================================================================== ledger refund

async fn refunded(pool: &PgPool, c: &Ctx, md: &Admin) -> (Uuid, Uuid, Uuid) {
    let (o, d) = open_dispute(pool, c).await;
    let (st, v) = a_call(
        &c.r,
        md,
        "POST",
        &format!("/admin/disputes/{d}/decision"),
        Some(json!({"decision": "REFUND_FULL", "note": "Barang rusak"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    (
        o,
        d,
        v["data"]["refund_id"].as_str().unwrap().parse().unwrap(),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn ledger_mark_paid_lalu_pembeli_konfirmasi(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let (o, d, l) = refunded(&pool, &c, &md).await;
    // IDOR/RBAC mark-paid
    let other = world(&c.r, &pool).await;
    let (st, v) = s(
        &c.r,
        &other.seller,
        "POST",
        &format!("/seller/refunds/{l}/mark-paid"),
        Some(json!({"note": "Sudah"})),
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"), "{v}");
    let (st, _, v) = call(
        &c.r,
        "POST",
        &format!("/seller/refunds/{l}/mark-paid"),
        &c.bu.token,
        BUYER_APP,
        Some(json!({"note": "Sudah"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM refund_ledger WHERE id = $1 AND status = 'PENDING'",
            l
        )
        .await,
        1
    );
    // catatan wajib
    let (st, _) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/refunds/{l}/mark-paid"),
        Some(json!({"note": ""})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let proof = verified_media(&pool, c.w.seller.id, "DISPUTE_PHOTO").await;
    let (st, v) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/refunds/{l}/mark-paid"),
        Some(json!({"note": "Tunai diserahkan", "proof_media_id": proof})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "SELLER_CLAIMS_PAID");
    let (st, _) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/refunds/{l}/mark-paid"),
        Some(json!({"note": "Lagi"})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "tidak bisa dua kali");
    // pembeli konfirmasi
    let (st, v) = b(
        &c.r,
        &c.bu,
        "POST",
        &format!("/buyer/disputes/{d}/refund/confirm"),
        Some(json!({"received": true})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "CONFIRMED_BY_BUYER");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM refund_ledger WHERE id = $1 AND settled_at IS NOT NULL",
            l
        )
        .await,
        1
    );
    assert_eq!(status(&pool, o).await.0, "REFUNDED");
    let (st, _) = b(
        &c.r,
        &c.bu,
        "POST",
        &format!("/buyer/disputes/{d}/refund/confirm"),
        Some(json!({"received": false})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "ledger final");
}

#[sqlx::test(migrations = "../../migrations")]
async fn belum_diterima_lalu_wanprestasi_menangguhkan_toko(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let ops = admin(&c.r, &pool, "OPS_ADMIN").await;
    let (o, d, l) = refunded(&pool, &c, &md).await;
    let (st, _) = s(
        &c.r,
        &c.w.seller,
        "POST",
        &format!("/seller/refunds/{l}/mark-paid"),
        Some(json!({"note": "Tunai diserahkan"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    // pembeli melaporkan belum menerima
    let (st, v) = b(
        &c.r,
        &c.bu,
        "POST",
        &format!("/buyer/disputes/{d}/refund/confirm"),
        Some(json!({"received": false, "note": "Uang belum diterima"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "SELLER_CLAIMS_PAID", "tidak final");
    assert_eq!(v["data"]["buyer_reported_not_received"], true);
    let (_, v) = a_call(&c.r, &md, "GET", "/admin/disputes?queue=true", None).await;
    assert_eq!(
        v["data"][0]["refund"]["buyer_reported_not_received"], true,
        "muncul di antrean admin"
    );
    // sebelum due_at: belum bisa wanprestasi
    let path = format!("/admin/refunds/{l}/mark-defaulted");
    let (st, v) = a_call(
        &c.r,
        &md,
        "POST",
        &path,
        Some(json!({"note": "Terbukti tidak dibayar"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION"),
        "{v}"
    );
    // OPS tidak berhak
    let (st, v) = a_call(&c.r, &ops, "POST", &path, Some(json!({"note": "x"}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    sqlx::query("UPDATE refund_ledger SET due_at = now() - interval '1 hour' WHERE id = $1")
        .bind(l)
        .execute(&pool)
        .await
        .unwrap();
    let (st, v) = a_call(&c.r, &md, "POST", &path, Some(json!({}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "catatan wajib: {v}"
    );
    let (st, v) = a_call(
        &c.r,
        &md,
        "POST",
        &path,
        Some(json!({"note": "Terbukti tidak dibayar"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "DEFAULTED");
    let store_status: String = sqlx::query_scalar("SELECT status::text FROM stores WHERE id = $1")
        .bind(c.w.store)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(store_status, "SUSPENDED");
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM strikes WHERE order_id = $1 AND code = 'SELLER_REFUND_DEFAULT'",
            o
        )
        .await,
        1
    );
    assert_eq!(
        status(&pool, o).await.0,
        "REFUNDED",
        "T20: order tetap REFUNDED"
    );
    assert!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'REFUND_DEFAULTED'"
        )
        .await
            >= 1
    );
    let (st, _) = a_call(&c.r, &md, "POST", &path, Some(json!({"note": "Lagi"}))).await;
    assert_eq!(st, StatusCode::CONFLICT);
}

#[sqlx::test(migrations = "../../migrations")]
async fn wanprestasi_tanpa_laporan_pembeli_ditolak_dan_cek_menandai_sekali(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let (o, _, l) = refunded(&pool, &c, &md).await;
    sqlx::query("UPDATE refund_ledger SET due_at = now() - interval '1 hour' WHERE id = $1")
        .bind(l)
        .execute(&pool)
        .await
        .unwrap();
    let (st, v) = a_call(
        &c.r,
        &md,
        "POST",
        &format!("/admin/refunds/{l}/mark-defaulted"),
        Some(json!({"note": "Coba"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION"),
        "tanpa DEFAULTED otomatis: {v}"
    );
    let mut conn = pool.acquire().await.unwrap();
    assert!(
        db::dispute_flow::settlement_check(&mut conn, o, chrono::Utc::now())
            .await
            .unwrap()
    );
    assert!(
        !db::dispute_flow::settlement_check(&mut conn, o, chrono::Utc::now())
            .await
            .unwrap(),
        "sekali"
    );
    drop(conn);
    assert_eq!(n(&pool, "SELECT count(*) FROM refund_ledger WHERE id = $1 AND due_flagged_at IS NOT NULL AND status = 'PENDING'", l).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn paksa_refund_oleh_mediator_dengan_audit_dan_ops_403(pool: PgPool) {
    let c = ctx(&pool).await;
    let md = mediator(&c.r, &pool).await;
    let ops = admin(&c.r, &pool, "OPS_ADMIN").await;
    let (_, _, l) = refunded(&pool, &c, &md).await;
    let path = format!("/admin/refunds/{l}/force");
    let (st, v) = a_call(
        &c.r,
        &ops,
        "POST",
        &path,
        Some(json!({"note": "Bukti valid"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM refund_ledger WHERE id = $1 AND status = 'PENDING'",
            l
        )
        .await,
        1
    );
    let audit = count(&pool, "SELECT count(*) FROM admin_audit_logs").await;
    let (st, v) = a_call(
        &c.r,
        &md,
        "POST",
        &path,
        Some(json!({"note": "Bukti transfer valid"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "FORCED_BY_ADMIN");
    assert_eq!(
        count(&pool, "SELECT count(*) FROM admin_audit_logs").await,
        audit + 1
    );
    assert_eq!(
        n(
            &pool,
            "SELECT count(*) FROM refund_ledger WHERE id = $1 AND settled_at IS NOT NULL",
            l
        )
        .await,
        1
    );
    let (st, _) = a_call(&c.r, &md, "POST", &path, Some(json!({"note": "Lagi"}))).await;
    assert_eq!(st, StatusCode::CONFLICT);
}

// ======================================================================== SLA

#[sqlx::test(migrations = "../../migrations")]
async fn sla_alert_sekali_dan_hanya_untuk_sengketa_aktif(pool: PgPool) {
    let c = ctx(&pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let mut conn = pool.acquire().await.unwrap();
    let now = chrono::Utc::now();
    assert!(
        db::dispute_flow::sla_alert(&mut conn, o, now + chrono::Duration::hours(71))
            .await
            .unwrap()
            .is_none()
    );
    let at = now + chrono::Duration::hours(72) + chrono::Duration::seconds(1);
    assert_eq!(
        db::dispute_flow::sla_alert(&mut conn, o, at).await.unwrap(),
        Some(d)
    );
    assert!(
        db::dispute_flow::sla_alert(&mut conn, o, at)
            .await
            .unwrap()
            .is_none(),
        "sekali"
    );
}

// ======================================================================== IDOR / RBAC

#[sqlx::test(migrations = "../../migrations")]
async fn idor_pembeli_dan_penjual_lain_mendapat_404_tanpa_perubahan(pool: PgPool) {
    let c = ctx(&pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let eve = buyer(&c.r, &pool).await;
    for (m, path, body) in [
        ("GET", format!("/buyer/disputes/{d}"), None),
        (
            "POST",
            format!("/buyer/disputes/{d}/messages"),
            Some(json!({"body": "halo"})),
        ),
        (
            "POST",
            format!("/buyer/disputes/{d}/refund/confirm"),
            Some(json!({"received": true})),
        ),
        ("POST", format!("/buyer/disputes/{d}/return/confirm"), None),
    ] {
        let (st, v) = b(&c.r, &eve, m, &path, body).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::NOT_FOUND, "NOT_FOUND"),
            "{m} {path}: {v}"
        );
    }
    let p = photos(&pool, eve.id, 1).await;
    let (st, v) = open(&c.r, &eve, o, form(&p)).await;
    assert_eq!((st, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"), "{v}");
    let (_, v) = b(&c.r, &eve, "GET", "/buyer/disputes", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 0);
    let other = world(&c.r, &pool).await;
    for (m, path, body) in [
        ("GET", format!("/seller/disputes/{d}"), None),
        (
            "POST",
            format!("/seller/disputes/{d}/respond"),
            Some(json!({"action": "ACCEPT"})),
        ),
        (
            "POST",
            format!("/seller/disputes/{d}/messages"),
            Some(json!({"body": "halo"})),
        ),
        (
            "POST",
            format!("/seller/disputes/{d}/return-picked-up"),
            None,
        ),
    ] {
        let (st, v) = s(&c.r, &other.seller, m, &path, body).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::NOT_FOUND, "NOT_FOUND"),
            "{m} {path}: {v}"
        );
    }
    let (_, v) = s(&c.r, &other.seller, "GET", "/seller/disputes", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 0);
    assert_eq!(dispute_status(&pool, d).await, "OPEN");
    // peran salah: token penjual ke /buyer/disputes dan sebaliknya
    let (st, _, v) = call(
        &c.r,
        "GET",
        "/buyer/disputes",
        &c.w.seller.token,
        SELLER_APP,
        None,
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    let (st, _, v) = call(
        &c.r,
        "GET",
        "/seller/disputes",
        &c.bu.token,
        BUYER_APP,
        None,
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    // tanpa kredensial
    let (st, _, _) = call(
        &c.r,
        "GET",
        "/buyer/disputes",
        "bukan-token",
        BUYER_APP,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn daftar_pembeli_dan_penjual_menyaring_status_dan_pesanan(pool: PgPool) {
    let c = ctx(&pool).await;
    let (o, d) = open_dispute(&pool, &c).await;
    let (_, _) = open_dispute(&pool, &c).await;
    let (st, v) = b(
        &c.r,
        &c.bu,
        "GET",
        &format!("/buyer/disputes?order_id={o}"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    assert_eq!(v["data"][0]["id"], d.to_string());
    let (_, v) = b(&c.r, &c.bu, "GET", "/buyer/disputes?limit=1", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    assert!(v["meta"]["next_cursor"].is_string());
    let (_, v) = s(
        &c.r,
        &c.w.seller,
        "GET",
        "/seller/disputes?status=OPEN",
        None,
    )
    .await;
    assert_eq!(v["data"].as_array().unwrap().len(), 2);
    assert_eq!(v["data"][0]["seller_awaiting"], true);
    assert!(
        !v.to_string().contains("+628123456789"),
        "nomor pembeli tidak bocor"
    );
    let (st, _) = b(&c.r, &c.bu, "GET", "/buyer/disputes?status=ZZ", None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}
