//! store-onboarding-kyc: wizard + KYC, area layanan, pengaturan toko, heartbeat, dan keputusan admin
//! lewat router sungguhan (tanpa soket, tanpa Redis; DB sumber kebenaran).

mod common;

use api::config::{AuthSettings, Config, NotifySettings};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use services::tokens::{hash_refresh_token, Audience};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const NIK: &str = "3173014107900001";
const NIK2: &str = "3573010101900002";

struct Rig {
    router: axum::Router,
    state: api::state::AppState,
}

struct Seller {
    id: Uuid,
    token: String,
}

/// Redis bersama (db 15) untuk nonce integritas titik toko; kunci per pengguna unik sehingga tes paralel aman.
async fn rig(pool: &PgPool) -> Rig {
    let redis = cache::redis::RedisCache::connect(&common::redis_url(15))
        .await
        .expect("redis lokal");
    rig_full(pool, None, Some(redis))
}

async fn rig_with(pool: &PgPool, s3: Option<integrations::s3::S3Config>) -> Rig {
    let redis = cache::redis::RedisCache::connect(&common::redis_url(15))
        .await
        .expect("redis lokal");
    rig_full(pool, s3, Some(redis))
}

fn rig_full(
    pool: &PgPool,
    s3: Option<integrations::s3::S3Config>,
    redis: Option<cache::redis::RedisCache>,
) -> Rig {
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
    let state = api::state::Inner::new_with_s3(config, pool.clone(), redis, s3);
    Rig {
        router: api::app::router(state.clone()),
        state,
    }
}

async fn user(r: &Rig, pool: &PgPool, role: &str, aud: Audience, pkg: &str) -> Seller {
    let tokens = services::tokens::TokenService::from_spec(
        &r.state.config.auth.jwt_signing_keys,
        &r.state.config.auth.jwt_current_kid,
        &r.state.config.auth.jwt_issuer,
    )
    .unwrap();
    let (uid, did) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query(
        "INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) \
         VALUES ($1, $2::user_role, $3, 'argon2id$x', 'Uji', 'ACTIVE')",
    )
    .bind(uid)
    .bind(role)
    .bind(format!("+62812{:08}", uid.as_u128() % 100_000_000))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, session_valid_after) \
         VALUES ($1, $2, $3, 'android', $4, now() - interval '1 hour')",
    )
    .bind(did)
    .bind(uid)
    .bind(format!("fp-{did}"))
    .bind(pkg)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) \
         VALUES (gen_random_uuid(), $1, $2, gen_random_uuid(), $3, $4, now() + interval '1 day')",
    )
    .bind(uid)
    .bind(did)
    .bind(hash_refresh_token(&Uuid::new_v4().to_string()))
    .bind(aud.as_str())
    .execute(pool)
    .await
    .unwrap();
    let (token, _) = tokens
        .issue(chrono::Utc::now().timestamp(), uid, aud, role, pkg, did)
        .unwrap();
    Seller { id: uid, token }
}

async fn seller(r: &Rig, p: &PgPool) -> Seller {
    user(r, p, "SELLER", Audience::Seller, "com.daridanke.seller").await
}

async fn media(pool: &PgPool, owner: Uuid, purpose: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes, verified_at) \
         VALUES ($1, $2, $3, $4, 'image/png', 1000, now())",
    )
    .bind(id)
    .bind(owner)
    .bind(purpose)
    .bind(format!("k/{id}"))
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn call(
    r: &Rig,
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header("x-app-id", "com.daridanke.seller")
        .header("x-app-version", "1.0.0")
        .header("x-integrity-token", "STUB-OK")
        .header("content-type", "application/json")
        .body(Body::from(body.map(|b| b.to_string()).unwrap_or_default()))
        .unwrap();
    send(r, req).await
}

async fn send(r: &Rig, req: Request<Body>) -> (StatusCode, Value) {
    let res = r.router.clone().oneshot(req).await.unwrap();
    let st = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or_default())
}

fn code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("")
}
fn msg(v: &Value) -> &str {
    v["error"]["message"].as_str().unwrap_or("")
}

/// Fix GPS segar untuk titik kritis (gps-integrity).
fn fix(lat: f64, lng: f64, is_mock: bool) -> Value {
    json!({
        "lat": lat, "lng": lng, "accuracy_m": 8.5, "is_mock": is_mock, "provider": "fused",
        "captured_at": chrono::Utc::now().to_rfc3339(),
    })
}

async fn payload(pool: &PgPool, s: &Seller, nik: &str) -> Value {
    json!({
        "name": "Warung Bu Sri", "description": "Sayur segar", "address_text": "Jl. Mawar 5",
        "location": fix(-6.1865, 106.8341, false), "radius_m": 1500, "ktp_nik": nik,
        "media": {
            "ktp": media(pool, s.id, "KTP").await,
            "selfie_ktp": media(pool, s.id, "SELFIE").await,
            "store_front": media(pool, s.id, "STORE").await,
        },
        "accept_partner_terms": true,
    })
}

async fn registered(r: &Rig, pool: &PgPool, nik: &str) -> (Seller, Uuid) {
    let s = seller(r, pool).await;
    let body = payload(pool, &s, nik).await;
    let (st, v) = call(r, "POST", "/seller/store/onboarding", &s.token, Some(body)).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let id: Uuid = v["data"]["store_id"].as_str().unwrap().parse().unwrap();
    (s, id)
}

#[sqlx::test(migrations = "../../migrations")]
async fn c01_c03_wizard_selesai_nik_terenkripsi(pool: PgPool) {
    let r = rig(&pool).await;
    let (_s, id) = registered(&r, &pool, NIK).await;
    let (status, last4, enc, hash): (String, String, Vec<u8>, Vec<u8>) = sqlx::query_as(
        "SELECT status::text, ktp_last4, ktp_enc, ktp_hash FROM stores WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (status.as_str(), last4.as_str()),
        ("PENDING_REVIEW", "0001")
    );
    assert!(
        !enc.windows(16).any(|w| w == NIK.as_bytes()),
        "ciphertext, bukan polos"
    );
    assert_eq!(hash, services::onboarding::ktp_hash(b"p", NIK));
    let docs: i64 = sqlx::query_scalar("SELECT count(*) FROM store_documents WHERE store_id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(docs, 3);

    // Admin hanya melihat 4 digit terakhir.
    let admin = admin(&r, &pool, "OPS_ADMIN").await;
    let (st, v) = send(
        &r,
        admin_req("GET", &format!("/admin/stores/{id}"), &admin, None),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["ktp_last4"], "0001");
    assert!(!v.to_string().contains(NIK));
}

#[sqlx::test(migrations = "../../migrations")]
async fn n01_radius_di_luar_batas_draft_tak_berubah(pool: PgPool) {
    let r = rig(&pool).await;
    let s = seller(&r, &pool).await;
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/onboarding/draft",
        &s.token,
        Some(json!({"step": 2, "data": {"name": "A"}})),
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    for radius in [1, 1_000_000] {
        let mut body = payload(&pool, &s, NIK).await;
        body["radius_m"] = json!(radius);
        let (st, v) = call(&r, "POST", "/seller/store/onboarding", &s.token, Some(body)).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
        );
        assert_eq!(msg(&v), "Radius harus antara batas minimum dan maksimum.");
    }
    let (_, v) = call(&r, "GET", "/seller/store/onboarding/draft", &s.token, None).await;
    assert_eq!(v["data"]["step"], 2);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM stores")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn n02_ktp_ganda_n03_dokumen_kurang_e01_draft(pool: PgPool) {
    let r = rig(&pool).await;
    registered(&r, &pool, NIK).await;
    let s2 = seller(&r, &pool).await;
    let body = payload(&pool, &s2, NIK).await;
    let (st, v) = call(
        &r,
        "POST",
        "/seller/store/onboarding",
        &s2.token,
        Some(body),
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::CONFLICT, "ALREADY_EXISTS"));
    assert_eq!(msg(&v), "KTP sudah terdaftar pada toko lain.");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM stores")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1, "tidak membuat toko kedua");

    // N03: tanpa selfie.
    let mut body = payload(&pool, &s2, NIK2).await;
    body["media"].as_object_mut().unwrap().remove("selfie_ktp");
    let (st, v) = call(
        &r,
        "POST",
        "/seller/store/onboarding",
        &s2.token,
        Some(body),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
    assert_eq!(msg(&v), "Lengkapi semua dokumen KYC.");

    // Media milik orang lain tidak berlaku.
    let other = seller(&r, &pool).await;
    let mut body = payload(&pool, &s2, NIK2).await;
    body["media"]["ktp"] = json!(media(&pool, other.id, "KTP").await);
    let (st, v) = call(
        &r,
        "POST",
        "/seller/store/onboarding",
        &s2.token,
        Some(body),
    )
    .await;
    assert_eq!(
        (st, msg(&v)),
        (StatusCode::BAD_REQUEST, "Lengkapi semua dokumen KYC.")
    );

    // E01: draft per langkah, NIK dan password ditolak.
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/onboarding/draft",
        &s2.token,
        Some(json!({"step": 3, "data": {"name": "Warung"}})),
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (_, v) = call(&r, "GET", "/seller/store/onboarding/draft", &s2.token, None).await;
    assert_eq!(
        (v["data"]["step"].clone(), v["data"]["data"]["name"].clone()),
        (json!(3), json!("Warung"))
    );
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/onboarding/draft",
        &s2.token,
        Some(json!({"step": 3, "data": {"ktp_nik": NIK}})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/onboarding/draft",
        &s2.token,
        Some(json!({"step": 5, "data": {}})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../../migrations")]
async fn n04_di_luar_area_layanan(pool: PgPool) {
    let r = rig(&pool).await;
    sqlx::query(
        "INSERT INTO service_areas (id, name, area) VALUES (gen_random_uuid(), 'Jakarta Pusat', \
         ST_GeogFromText('MULTIPOLYGON(((106.80 -6.22,106.87 -6.22,106.87 -6.15,106.80 -6.15,106.80 -6.22)))'))",
    )
    .execute(&pool)
    .await
    .unwrap();
    let s = seller(&r, &pool).await;
    let mut body = payload(&pool, &s, NIK).await;
    body["location"] = fix(-6.2210, 106.8400, false); // tepat di luar tepi selatan
    let (st, v) = call(&r, "POST", "/seller/store/onboarding", &s.token, Some(body)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "OUT_OF_SERVICE_AREA")
    );
    assert_eq!(msg(&v), "Lokasi toko di luar wilayah layanan.");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM stores")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
    let mut body = payload(&pool, &s, NIK).await; // titik di dalam poligon, dekat fix sebelumnya
    body["location"] = fix(-6.2195, 106.8400, false);
    let (st, _) = call(&r, "POST", "/seller/store/onboarding", &s.token, Some(body)).await;
    assert_eq!(st, StatusCode::CREATED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn m01_pembeli_dan_anonim_ditolak(pool: PgPool) {
    let r = rig(&pool).await;
    let buyer = user(&r, &pool, "BUYER", Audience::Buyer, "com.daridanke.buyer").await;
    for (m, p) in [
        ("POST", "/seller/store/onboarding"),
        ("PUT", "/seller/store/radius"),
        ("PUT", "/seller/store/location"),
        ("GET", "/seller/store/onboarding/draft"),
        ("POST", "/seller/heartbeat"),
    ] {
        let req = Request::builder()
            .method(m)
            .uri(format!("/api/v1{p}"))
            .header("authorization", format!("Bearer {}", buyer.token))
            .header("x-app-id", "com.daridanke.buyer")
            .header("x-app-version", "1.0.0")
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let (st, v) = send(&r, req).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
            "{m} {p}"
        );
        assert_eq!(msg(&v), "Anda tidak memiliki akses.");
    }
    let (st, v) = call(&r, "POST", "/seller/heartbeat", "", None).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNAUTHORIZED, "UNAUTHENTICATED")
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM stores")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn pengaturan_toko_radius_buka_jam_ongkir_heartbeat(pool: PgPool) {
    let r = rig(&pool).await;
    let (s, id) = registered(&r, &pool, NIK).await;
    let t = &s.token;
    let (st, v) = call(
        &r,
        "PUT",
        "/seller/store/radius",
        t,
        Some(json!({"radius_m": 99999999})),
    )
    .await;
    assert_eq!(
        (st, msg(&v)),
        (
            StatusCode::BAD_REQUEST,
            "Radius harus antara batas minimum dan maksimum."
        )
    );
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/radius",
        t,
        Some(json!({"radius_m": 2000})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/radius",
        t,
        Some(json!({"radius_m": 2000, "x": 1})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "field tak dikenal ditolak");

    let until = (chrono::Utc::now() + chrono::Duration::hours(2)).to_rfc3339();
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/open",
        t,
        Some(json!({"open": false, "closed_until": until})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/open",
        t,
        Some(json!({"open": true, "closed_until": until})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let ok_hours = json!({"hours": [
        {"weekday": 0, "open_time": "08:00", "close_time": "12:00"},
        {"weekday": 0, "open_time": "13:00", "close_time": "17:00"}]});
    let (st, _) = call(&r, "PUT", "/seller/store/hours", t, Some(ok_hours)).await;
    assert_eq!(st, StatusCode::OK);
    let overlap = json!({"hours": [
        {"weekday": 1, "open_time": "08:00", "close_time": "12:00"},
        {"weekday": 1, "open_time": "11:00", "close_time": "17:00"}]});
    let (st, v) = call(&r, "PUT", "/seller/store/hours", t, Some(overlap)).await;
    assert_eq!(
        (st, msg(&v)),
        (
            StatusCode::BAD_REQUEST,
            "Jam operasional tidak boleh tumpang tindih."
        )
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM store_hours WHERE store_id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 2, "jam lama utuh setelah penolakan");

    let tiers = json!({"fee_mode": "TIERED", "fee_tiers": [{"up_to_m": 1000, "fee": 0}, {"up_to_m": 3000, "fee": 5000}], "min_order_amount": 20000});
    let (st, _) = call(&r, "PUT", "/seller/store/delivery-fee", t, Some(tiers)).await;
    assert_eq!(st, StatusCode::OK);
    let bad = json!({"fee_mode": "TIERED", "fee_tiers": [{"up_to_m": 3000, "fee": 0}, {"up_to_m": 1000, "fee": 5}]});
    let (st, v) = call(&r, "PUT", "/seller/store/delivery-fee", t, Some(bad)).await;
    assert_eq!(
        (st, msg(&v)),
        (
            StatusCode::BAD_REQUEST,
            "Tarif ongkir bertingkat tidak valid."
        )
    );
    let (mode, min_order, radius): (String, i64, i32) = sqlx::query_as(
        "SELECT fee_mode::text, min_order_amount, delivery_radius_m FROM stores WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((mode.as_str(), min_order, radius), ("TIERED", 20000, 2000));

    let (st, _) = call(&r, "POST", "/seller/heartbeat", t, None).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let seen1: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT last_seen_at FROM stores WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    call(&r, "POST", "/seller/heartbeat", t, None).await;
    let seen2: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT last_seen_at FROM stores WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(seen1, seen2, "tulis DB dibatasi 5 menit");

    // Penjual lain tidak punya toko: 404 (IDOR), bukan toko orang lain.
    let other = seller(&r, &pool).await;
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/radius",
        &other.token,
        Some(json!({"radius_m": 2000})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

// ---------------- admin ----------------

struct Admin {
    token: String,
    csrf: String,
}

async fn admin(r: &Rig, pool: &PgPool, role: &str) -> Admin {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO users (id, role, admin_role, email, password_hash, full_name, status) \
         VALUES ($1, 'ADMIN', $2::admin_role, $3, 'x', 'Admin Uji', 'ACTIVE')",
    )
    .bind(id)
    .bind(role)
    .bind(format!("{id}@uji.test"))
    .execute(pool)
    .await
    .unwrap();
    let device = Uuid::new_v4();
    sqlx::query("INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg) VALUES ($1,$2,'fp-admin','web','web-admin')")
        .bind(device).bind(id).execute(pool).await.unwrap();
    let raw = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) \
         VALUES (gen_random_uuid(), $1, $2, gen_random_uuid(), $3, 'daridanke-admin-web', now() + interval '1 day')",
    )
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

fn admin_req(method: &str, path: &str, a: &Admin, body: Option<Value>) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("cookie", format!("ddk_admin={}", a.token))
        .header("x-app-id", "web-admin")
        .header("x-csrf-token", &a.csrf)
        .header("content-type", "application/json")
        .body(Body::from(
            body.map(|b| b.to_string()).unwrap_or_else(|| "{}".into()),
        ))
        .unwrap()
}

async fn status_of(pool: &PgPool, id: Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM stores WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn admin_approve_reject_suspend_activate_dengan_audit_dan_outbox(pool: PgPool) {
    let r = rig(&pool).await;
    let (_s, id) = registered(&r, &pool, NIK).await;
    let (_s2, id2) = registered(&r, &pool, NIK2).await;
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let viewer = admin(&r, &pool, "SUPPORT_VIEWER").await;
    let path = |a: &str, i: Uuid| format!("/admin/stores/{i}/{a}");

    // Izin: SUPPORT_VIEWER tidak boleh memutuskan; tidak ada perubahan.
    let (st, v) = send(
        &r,
        admin_req("POST", &path("approve", id), &viewer, Some(json!({}))),
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));
    assert_eq!(status_of(&pool, id).await, "PENDING_REVIEW");
    // Tanpa CSRF ditolak.
    let mut req = admin_req("POST", &path("approve", id), &ops, Some(json!({})));
    req.headers_mut().remove("x-csrf-token");
    assert_eq!(send(&r, req).await.0, StatusCode::FORBIDDEN);

    let (st, v) = send(
        &r,
        admin_req("POST", &path("approve", id), &ops, Some(json!({}))),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(status_of(&pool, id).await, "ACTIVE");
    let approved_by: Option<Uuid> =
        sqlx::query_scalar("SELECT approved_by FROM stores WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(approved_by.is_some());
    // Approve ulang: transisi tidak sah.
    let (st, v) = send(
        &r,
        admin_req("POST", &path("approve", id), &ops, Some(json!({}))),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION")
    );

    // Reject wajib alasan.
    let (st, v) = send(
        &r,
        admin_req("POST", &path("reject", id2), &ops, Some(json!({}))),
    )
    .await;
    assert_eq!(
        (st, msg(&v)),
        (StatusCode::BAD_REQUEST, "Alasan wajib diisi.")
    );
    assert_eq!(status_of(&pool, id2).await, "PENDING_REVIEW");
    let (st, _) = send(
        &r,
        admin_req(
            "POST",
            &path("reject", id2),
            &ops,
            Some(json!({"reason": "foto KTP tidak terbaca"})),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(status_of(&pool, id2).await, "REJECTED");

    let (st, _) = send(
        &r,
        admin_req(
            "POST",
            &path("suspend", id),
            &ops,
            Some(json!({"reason": "laporan"})),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(status_of(&pool, id).await, "SUSPENDED");
    let (st, _) = send(
        &r,
        admin_req("POST", &path("activate", id), &ops, Some(json!({}))),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(status_of(&pool, id).await, "ACTIVE");

    let audit: Vec<(String,)> = sqlx::query_as(
        "SELECT action FROM admin_audit_logs WHERE target_type = 'STORE' ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let actions: Vec<_> = audit.iter().map(|a| a.0.as_str()).collect();
    assert_eq!(
        actions,
        [
            "STORE_APPROVE",
            "STORE_REJECT",
            "STORE_SUSPEND",
            "STORE_ACTIVATE"
        ]
    );
    let outbox: Vec<(String,)> =
        sqlx::query_as("SELECT template FROM notification_outbox ORDER BY created_at")
            .fetch_all(&pool)
            .await
            .unwrap();
    let t: Vec<_> = outbox.iter().map(|a| a.0.as_str()).collect();
    assert_eq!(t, ["toko_disetujui", "toko_ditolak"]);
}

/// store-onboarding-kyc 4.3: admin ber-izin mendapat URL <= 60 detik dan akses tercatat; peran lain 403;
/// dokumen/jenis tak dikenal 404; tanpa storage 503.
#[sqlx::test(migrations = "../../migrations")]
async fn admin_dokumen_kyc_signed_url_dengan_audit(pool: PgPool) {
    let s3 = integrations::s3::S3Config {
        endpoint: "http://127.0.0.1:9".into(),
        region: "us-east-1".into(),
        bucket: "uji".into(),
        access_key: "ak".into(),
        secret_key: "sk".into(),
    };
    let r = rig_with(&pool, Some(s3)).await;
    let (_s, id) = registered(&r, &pool, NIK).await;
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let viewer = admin(&r, &pool, "SUPPORT_VIEWER").await;
    let path = format!("/admin/stores/{id}/documents/KTP/url");

    let (st, v) = send(&r, admin_req("GET", &path, &viewer, None)).await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));
    let logs = || async {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'STORE_KYC_VIEW'",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    assert_eq!(logs().await, 0, "ditolak = tidak ada jejak akses");

    let (st, v) = send(&r, admin_req("GET", &path, &ops, None)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(v["data"]["url"].as_str().unwrap().starts_with("http"));
    assert!(v["data"]["expires_in"].as_i64().unwrap() <= 60);
    assert_eq!(logs().await, 1);

    let bad = format!("/admin/stores/{id}/documents/LAIN/url");
    assert_eq!(
        send(&r, admin_req("GET", &bad, &ops, None)).await.0,
        StatusCode::NOT_FOUND
    );

    let no_s3 = rig(&pool).await;
    let ops2 = admin(&no_s3, &pool, "OPS_ADMIN").await;
    let (st, v) = send(&no_s3, admin_req("GET", &path, &ops2, None)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::SERVICE_UNAVAILABLE, "SERVICE_UNAVAILABLE")
    );
}

/// store-onboarding-kyc C07/N07/C10: ajukan lokasi, cooldown, setujui/tolak oleh admin.
#[sqlx::test(migrations = "../../migrations")]
async fn lokasi_diajukan_cooldown_disetujui_atau_ditolak(pool: PgPool) {
    let r = rig(&pool).await;
    let (s, id) = registered(&r, &pool, NIK).await;
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let viewer = admin(&r, &pool, "SUPPORT_VIEWER").await;
    let pending = || async {
        sqlx::query_scalar::<_, bool>(
            "SELECT pending_location IS NOT NULL FROM stores WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    let lng_of = |col: &'static str| {
        let pool = pool.clone();
        async move {
            let sql = match col {
                "location" => "SELECT ST_X(location::geometry) FROM stores WHERE id = $1",
                _ => "SELECT ST_X(pending_location::geometry) FROM stores WHERE id = $1",
            };
            sqlx::query_scalar::<_, f64>(sql)
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    let old_lng = lng_of("location").await;

    // C07: pending terisi, lokasi lama tetap.
    let new = fix(-6.1870, 106.8345, false);
    let (st, v) = call(
        &r,
        "PUT",
        "/seller/store/location",
        &s.token,
        Some(new.clone()),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(pending().await);
    assert_eq!(lng_of("location").await, old_lng);

    // Mock GPS ditolak di titik toko (SEC-14): 403 MOCK_LOCATION_DETECTED, pending tidak berubah.
    let (st, v) = call(
        &r,
        "PUT",
        "/seller/store/location",
        &s.token,
        Some(fix(-6.1870, 106.8345, true)),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "MOCK_LOCATION_DETECTED")
    );
    assert_eq!(msg(&v), "Matikan aplikasi lokasi palsu.");

    // N07: pengajuan kedua dalam 30 hari ditolak, pending tidak berubah.
    let (st, v) = call(
        &r,
        "PUT",
        "/seller/store/location",
        &s.token,
        Some(fix(-6.1871, 106.8346, false)),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "LOCATION_CHANGE_COOLDOWN")
    );
    assert_eq!(
        msg(&v),
        "Lokasi toko hanya dapat diubah sekali dalam 30 hari."
    );
    assert!((lng_of("pending_location").await - 106.8345).abs() < 1e-6);

    // Admin tanpa izin 403 (pembeli ditolak di m01).
    let path = |a: &str| format!("/admin/stores/{id}/location/{a}");
    let (st, _) = send(
        &r,
        admin_req("POST", &path("approve"), &viewer, Some(json!({}))),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert!(pending().await);

    // Tolak butuh alasan; setelah ditolak jatah cooldown dikembalikan.
    let (st, _) = send(
        &r,
        admin_req("POST", &path("reject"), &ops, Some(json!({}))),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send(
        &r,
        admin_req(
            "POST",
            &path("reject"),
            &ops,
            Some(json!({"reason": "Titik tidak sesuai"})),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(!pending().await);
    // Tanpa pending, keputusan lagi = transisi tidak sah.
    let (st, v) = send(
        &r,
        admin_req("POST", &path("approve"), &ops, Some(json!({}))),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION")
    );

    // Ajukan ulang (jatah kembali), lalu C10: setujui menyalin ke location.
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/location",
        &s.token,
        Some(fix(-6.1870, 106.8345, false)),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, v) = send(
        &r,
        admin_req("POST", &path("approve"), &ops, Some(json!({}))),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(!pending().await);
    assert!((lng_of("location").await - 106.8345).abs() < 1e-6);
    let changed: bool =
        sqlx::query_scalar("SELECT location_changed_at IS NOT NULL FROM stores WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(changed);
    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM admin_audit_logs WHERE action IN ('STORE_LOCATION_APPROVE','STORE_LOCATION_REJECT')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audits, 2);
    // Setelah disetujui, cooldown 30 hari berlaku lagi.
    let (st, v) = call(
        &r,
        "PUT",
        "/seller/store/location",
        &s.token,
        Some(fix(-6.1871, 106.8346, false)),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "LOCATION_CHANGE_COOLDOWN")
    );
}

/// store-onboarding-kyc 3.5: staf notifikasi maks 2, OTP ADD_STAFF_PHONE, IDOR pada hapus.
#[sqlx::test(migrations = "../../migrations")]
async fn staf_notifikasi_maks_dua_dengan_otp(pool: PgPool) {
    let redis = cache::redis::RedisCache::connect(&common::redis_url(14))
        .await
        .expect("redis lokal");
    redis.flush_db().await.ok();
    let r = rig_full(&pool, None, Some(redis));
    let (s, _id) = registered(&r, &pool, NIK).await;
    let t = &s.token;
    let add = |phone: &'static str, code: &'static str| json!({"phone": phone, "otp_code": code});

    // OTP salah: ditolak, tidak tersimpan.
    let (st, v) = call(
        &r,
        "POST",
        "/seller/store/staff/otp",
        t,
        Some(json!({"phone": "081311110001"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (st, v) = call(
        &r,
        "POST",
        "/seller/store/staff",
        t,
        Some(add("081311110001", "000000")),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "OTP_INVALID")
    );
    let (_, v) = call(&r, "GET", "/seller/store/staff", t, None).await;
    assert_eq!(v["data"]["staff"].as_array().unwrap().len(), 0);

    // Dua nomor berhasil; yang ketiga ditolak sebelum OTP dikirim.
    let mut first = String::new();
    for p in ["081311110001", "081311110002"] {
        if p.ends_with('2') {
            // nomor pertama masih punya OTP aktif; cooldown 60 detik per nomor berlaku untuk permintaan ulang
            let (st, v) = call(
                &r,
                "POST",
                "/seller/store/staff/otp",
                t,
                Some(json!({"phone": p})),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{v}");
        }
        let body = json!({"phone": p, "otp_code": "123456"});
        let (st, v) = call(&r, "POST", "/seller/store/staff", t, Some(body)).await;
        assert_eq!(st, StatusCode::CREATED, "{v}");
        if first.is_empty() {
            first = v["data"]["id"].as_str().unwrap().to_owned();
        }
    }
    let (st, v) = call(
        &r,
        "POST",
        "/seller/store/staff/otp",
        t,
        Some(json!({"phone": "081311110003"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
    assert_eq!(msg(&v), "Maksimal 2 nomor staf.");

    // IDOR: penjual lain tidak bisa menghapus nomor ini (404); pemilik bisa.
    let (other, _) = {
        let o = seller(&r, &pool).await;
        let body = payload(&pool, &o, NIK2).await;
        let (st, _) = call(&r, "POST", "/seller/store/onboarding", &o.token, Some(body)).await;
        assert_eq!(st, StatusCode::CREATED);
        (o, ())
    };
    let (st, _) = call(
        &r,
        "DELETE",
        &format!("/seller/store/staff/{first}"),
        &other.token,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = call(
        &r,
        "DELETE",
        &format!("/seller/store/staff/{first}"),
        t,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, v) = call(&r, "GET", "/seller/store/staff", t, None).await;
    assert_eq!(v["data"]["staff"].as_array().unwrap().len(), 1);
}

/// store-onboarding-kyc 3.2/3.6: GET /seller/store memuat buka efektif dan badge offline; hanya milik sendiri.
#[sqlx::test(migrations = "../../migrations")]
async fn status_toko_buka_efektif_dan_offline(pool: PgPool) {
    let r = rig(&pool).await;
    let (s, id) = registered(&r, &pool, NIK).await;
    let (st, v) = call(&r, "GET", "/seller/store", &s.token, None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["id"], json!(id));
    // mobile-maps C08: titik toko milik sendiri tersedia untuk pin di peta
    assert!(
        v["data"]["location"]["lat"].is_f64() && v["data"]["location"]["lng"].is_f64(),
        "{v}"
    );
    assert_eq!(v["data"]["open_effective"], json!(false)); // saklar manual belum nyala
    assert_eq!(v["data"]["offline"], json!(true)); // belum pernah terlihat
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/open",
        &s.token,
        Some(json!({"open": true})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, v) = call(&r, "GET", "/seller/store", &s.token, None).await;
    assert_eq!(v["data"]["open_effective"], json!(true)); // tanpa jam: manual menentukan
    let (st, _) = call(&r, "POST", "/seller/heartbeat", &s.token, Some(json!({}))).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (_, v) = call(&r, "GET", "/seller/store", &s.token, None).await;
    assert_eq!(v["data"]["offline"], json!(false));
    // Penjual tanpa toko: 404.
    let other = seller(&r, &pool).await;
    let (st, _) = call(&r, "GET", "/seller/store", &other.token, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

/// store-onboarding-kyc 4.2: matriks izin untuk setiap aksi admin atas toko (FRD §2.2 ManageStores).
#[sqlx::test(migrations = "../../migrations")]
async fn matriks_izin_admin_atas_toko(pool: PgPool) {
    let r = rig(&pool).await;
    let (_s, id) = registered(&r, &pool, NIK).await;
    let actions: [(&str, String, Option<Value>); 7] = [
        (
            "POST",
            format!("/admin/stores/{id}/approve"),
            Some(json!({})),
        ),
        (
            "POST",
            format!("/admin/stores/{id}/reject"),
            Some(json!({"reason": "x"})),
        ),
        (
            "POST",
            format!("/admin/stores/{id}/suspend"),
            Some(json!({"reason": "x"})),
        ),
        (
            "POST",
            format!("/admin/stores/{id}/activate"),
            Some(json!({})),
        ),
        (
            "POST",
            format!("/admin/stores/{id}/location/approve"),
            Some(json!({})),
        ),
        (
            "POST",
            format!("/admin/stores/{id}/location/reject"),
            Some(json!({"reason": "x"})),
        ),
        ("GET", format!("/admin/stores/{id}/documents/KTP/url"), None),
    ];
    for (role, allowed) in [
        ("SUPPORT_VIEWER", false),
        ("DISPUTE_MEDIATOR", false),
        ("OPS_ADMIN", true),
        ("SUPER_ADMIN", true),
    ] {
        let a = admin(&r, &pool, role).await;
        for (m, p, b) in &actions {
            let (st, v) = send(&r, admin_req(m, p, &a, b.clone())).await;
            if allowed {
                // lolos izin: hasilnya bukan 403 (bisa 409/404/503 sesuai keadaan toko)
                assert_ne!(st, StatusCode::FORBIDDEN, "{role} {m} {p}: {v}");
            } else {
                assert_eq!(
                    (st, code(&v)),
                    (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
                    "{role} {m} {p}"
                );
            }
        }
    }
    // OPS/SUPER di atas boleh memutuskan; yang penting peran tanpa izin tidak mengubah status:
    // diperiksa terpisah di admin_approve_reject_suspend_activate_dengan_audit_dan_outbox.
}

/// store-onboarding-kyc 5.3 (API): daftar toko untuk admin, filter status, tanpa data KTP.
#[sqlx::test(migrations = "../../migrations")]
async fn admin_daftar_toko_dengan_filter(pool: PgPool) {
    let r = rig(&pool).await;
    let (_s, id) = registered(&r, &pool, NIK).await;
    let (_s2, _id2) = registered(&r, &pool, NIK2).await;
    let viewer = admin(&r, &pool, "SUPPORT_VIEWER").await;
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let (st, v) = send(
        &r,
        admin_req(
            "POST",
            &format!("/admin/stores/{id}/approve"),
            &ops,
            Some(json!({})),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (st, v) = send(
        &r,
        admin_req("GET", "/admin/stores?status=PENDING_REVIEW", &viewer, None),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    let (_, v) = send(&r, admin_req("GET", "/admin/stores", &viewer, None)).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 2);
    assert!(!v.to_string().contains(NIK), "NIK tidak boleh muncul");
    let (st, v) = send(
        &r,
        admin_req("GET", "/admin/stores?status=LAIN", &viewer, None),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
}

/// store-onboarding-kyc E03 (sisi penjual): menutup otomatis tampil sebagai peringatan; membuka lagi menghapusnya.
#[sqlx::test(migrations = "../../migrations")]
async fn auto_tutup_tampil_sebagai_peringatan_sampai_dibuka_lagi(pool: PgPool) {
    let r = rig(&pool).await;
    let (s, id) = registered(&r, &pool, NIK).await;
    sqlx::query("UPDATE stores SET status = 'ACTIVE', is_open_manual = false, auto_closed_at = now(), consecutive_missed_orders = 1 WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (_, v) = call(&r, "GET", "/seller/store", &s.token, None).await;
    assert_eq!(v["data"]["auto_closed"], json!(true));
    let (st, _) = call(
        &r,
        "PUT",
        "/seller/store/open",
        &s.token,
        Some(json!({"open": true})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, v) = call(&r, "GET", "/seller/store", &s.token, None).await;
    assert_eq!(v["data"]["auto_closed"], json!(false));
    let n: i32 = sqlx::query_scalar("SELECT consecutive_missed_orders FROM stores WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

/// VERIFY-002: peran tanpa `ManageStores` (SUPPORT_VIEWER, DISPUTE_MEDIATOR) melihat toko, tetapi tanpa
/// data KYC (`ktp_last4`, daftar dokumen); OPS dan SUPER tetap melihatnya.
#[sqlx::test(migrations = "../../migrations")]
async fn detail_toko_menyembunyikan_data_kyc_dari_peran_tanpa_izin(pool: PgPool) {
    let r = rig(&pool).await;
    let (_s, id) = registered(&r, &pool, NIK).await;
    let path = format!("/admin/stores/{id}");
    for role in ["OPS_ADMIN", "SUPER_ADMIN"] {
        let a = admin(&r, &pool, role).await;
        let (st, v) = send(&r, admin_req("GET", &path, &a, None)).await;
        assert_eq!(st, StatusCode::OK, "{role}: {v}");
        assert!(v["data"]["ktp_last4"].is_string(), "{role} melihat 4 digit");
        assert!(
            !v["data"]["documents"].as_array().unwrap().is_empty(),
            "{role}"
        );
    }
    for role in ["SUPPORT_VIEWER", "DISPUTE_MEDIATOR"] {
        let a = admin(&r, &pool, role).await;
        let (st, v) = send(&r, admin_req("GET", &path, &a, None)).await;
        assert_eq!(st, StatusCode::OK, "{role} tetap bisa melihat toko: {v}");
        assert!(v["data"]["name"].is_string());
        assert!(v["data"]["ktp_last4"].is_null(), "{role}: {v}");
        assert!(
            v["data"]["documents"].as_array().unwrap().is_empty(),
            "{role}: {v}"
        );
    }
}
