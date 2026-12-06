//! gps-integrity 1.3-1.7: endpoint `/buyer/location/check`, `GpsGuard`, integritas STUB, heuristik, ambang mock,
//! Redis mati, STUB dilarang di prod. Router sungguhan tanpa soket; Redis dan Postgres lokal.

mod common;

use api::config::{AuthSettings, Config, NotifySettings};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use cache::redis::RedisCache;
use chrono::{Duration, Utc};
use common::redis_url;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use services::tokens::{hash_refresh_token, Audience};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

struct Rig {
    router: axum::Router,
    buyer: String,
    seller: String,
    buyer_id: Uuid,
}

async fn rig(pool: &PgPool, redis_db: Option<u8>, redis: Option<RedisCache>) -> Rig {
    let redis = match (redis_db, redis) {
        (_, Some(r)) => Some(r),
        (Some(db), None) => Some(
            RedisCache::connect(&redis_url(db))
                .await
                .expect("redis lokal"),
        ),
        _ => None,
    };
    let config = Config {
        database_url: String::new(),
        redis_url: None,
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        password_pepper: "p".into(),
        trust_proxy: false,
        cors_allowed_origins: vec![],
        metrics_basic_auth: None,
        enable_test_routes: true,
        tos_url: "https://example.test/tos".into(),
        auth: AuthSettings::insecure_for_tests(),
        notify: NotifySettings::default(),
    };
    cache::keys::init_pepper(b"p");
    let state = api::state::Inner::new(config, pool.clone(), redis);
    let tokens = services::tokens::TokenService::from_spec(
        &state.config.auth.jwt_signing_keys,
        &state.config.auth.jwt_current_kid,
        &state.config.auth.jwt_issuer,
    )
    .unwrap();
    let mut out = vec![];
    let mut buyer_id = Uuid::nil();
    for (role, aud, pkg) in [
        ("BUYER", Audience::Buyer, "com.daridanke.buyer"),
        ("SELLER", Audience::Seller, "com.daridanke.seller"),
    ] {
        let uid = Uuid::new_v4();
        let did = Uuid::new_v4();
        if role == "BUYER" {
            buyer_id = uid;
        }
        let phone = format!("+62812{:08}", uid.as_u128() % 100_000_000);
        sqlx::query(
            "INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) \
             VALUES ($1, $2::user_role, $3, 'argon2id$x', 'Uji', 'ACTIVE')",
        )
        .bind(uid)
        .bind(role)
        .bind(phone)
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
            .issue(Utc::now().timestamp(), uid, aud, role, pkg, did)
            .unwrap();
        out.push(token);
    }
    Rig {
        router: api::app::router(state),
        seller: out.pop().unwrap(),
        buyer: out.pop().unwrap(),
        buyer_id,
    }
}

fn fix(lat: f64, lng: f64, acc: f64, age_secs: i64, mock: bool) -> Value {
    json!({
        "lat": lat, "lng": lng, "accuracy_m": acc, "is_mock": mock, "provider": "fused",
        "captured_at": (Utc::now() - Duration::seconds(age_secs)).to_rfc3339(),
    })
}
fn jakarta() -> Value {
    fix(-6.2001, 106.8166, 8.5, 5, false)
}

async fn post(
    r: &Rig,
    path: &str,
    token: &str,
    pkg: &str,
    integ: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut req = Request::post(path)
        .header("content-type", "application/json")
        .header("x-app-id", pkg)
        .header("x-app-version", "1.0.0");
    if !token.is_empty() {
        req = req.header("authorization", format!("Bearer {token}"));
    }
    if let Some(t) = integ {
        req = req.header("x-integrity-token", t);
    }
    let res = r
        .router
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let st = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or_default())
}

const CHECK: &str = "/api/v1/buyer/location/check";
const GUARDED: &str = "/api/v1/_test/gps-guarded";
const BUYER_PKG: &str = "com.daridanke.buyer";
const SELLER_PKG: &str = "com.daridanke.seller";

async fn check(r: &Rig, integ: Option<&str>, body: Value) -> (StatusCode, Value) {
    post(r, CHECK, &r.buyer, BUYER_PKG, integ, body).await
}

fn code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("")
}
fn issues(v: &Value) -> Vec<String> {
    v["error"]["details"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|d| d["issue"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

async fn events(pool: &PgPool, uid: Uuid, ev: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM gps_integrity_events WHERE user_id = $1 AND event = $2",
    )
    .bind(uid)
    .bind(ev)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn c02_c04_c06_fix_valid_ok_tanpa_lokasi_permanen(pool: PgPool) {
    let r = rig(&pool, Some(7), None).await;
    for _ in 0..5 {
        let (st, v) = check(&r, Some("STUB-OK"), jakarta()).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(v["data"]["ok"], true);
        assert!(v["data"].get("reason").is_none());
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM gps_integrity_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0, "tanpa insiden, tidak ada lokasi tersimpan");
    let redis = RedisCache::connect(&redis_url(7)).await.unwrap();
    let all = redis.scan_all().await.unwrap();
    let uid = cache::keys::Digest::of(&r.buyer_id.to_string());
    let last = all
        .iter()
        .find(|(k, _, _)| k == &format!("gps:last:{}", uid.as_str()))
        .expect("fix terakhir di Redis");
    assert!(
        last.1 > 0 && last.1 <= 600_000,
        "TTL <= 600 dtk: {}",
        last.1
    );
    let nonce = all.iter().filter(|(k, _, _)| k.starts_with("integ:nonce:"));
    assert!(nonce.clone().count() >= 5);
    assert!(nonce
        .into_iter()
        .all(|(_, ttl, _)| *ttl > 0 && *ttl <= 180_000));
}

#[sqlx::test(migrations = "../../migrations")]
async fn n01_mock_block_dan_c08_warn(pool: PgPool) {
    let r = rig(&pool, Some(8), None).await;
    // Sisa cache setting dari run sebelumnya (TTL 60 dtk) tidak boleh memengaruhi kebijakan awal.
    RedisCache::connect(&redis_url(8))
        .await
        .unwrap()
        .del(&cache::keys::cfg("mock_gps_policy"))
        .await
        .unwrap();
    let (st, v) = check(&r, Some("STUB-OK"), fix(-6.2, 106.8, 8.0, 3, true)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "MOCK_LOCATION_DETECTED")
    );
    assert_eq!(v["error"]["message"], "Matikan aplikasi lokasi palsu.");
    assert_eq!(issues(&v), vec!["MOCK_FLAG"]);
    assert_eq!(events(&pool, r.buyer_id, "MOCK_FLAG").await, 1);

    // Setting dibaca lewat cache 60 dtk: bersihkan lalu ubah kebijakan.
    sqlx::query("UPDATE system_settings SET value = '\"WARN\"' WHERE key = 'mock_gps_policy'")
        .execute(&pool)
        .await
        .unwrap();
    RedisCache::connect(&redis_url(8))
        .await
        .unwrap()
        .del(&cache::keys::cfg("mock_gps_policy"))
        .await
        .unwrap();
    let (st, v) = check(&r, Some("STUB-OK"), fix(-6.2, 106.8, 8.0, 3, true)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["data"]["ok"].clone(), v["data"]["reason"].clone()),
        (json!(true), json!("MOCK_WARN"))
    );
    assert_eq!(events(&pool, r.buyer_id, "MOCK_FLAG").await, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn integritas_n02_n03_n10_m01_m03_m04_m05(pool: PgPool) {
    let r = rig(&pool, Some(9), None).await;
    let (st, v) = check(&r, Some("STUB-FAIL-VERDICT"), jakarta()).await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "INTEGRITY_FAILED"));
    assert_eq!(v["error"]["message"], "Verifikasi perangkat gagal.");
    assert_eq!(events(&pool, r.buyer_id, "INTEGRITY_FAIL").await, 1); // N02, M01
    let (_, v) = check(&r, Some("STUB-REPLAY"), jakarta()).await;
    assert_eq!(v["data"]["ok"], true);
    let (st, v) = check(&r, Some("STUB-REPLAY"), jakarta()).await; // N03
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "INTEGRITY_FAILED"));
    let (st, v) = check(&r, None, jakarta()).await; // N10
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "INTEGRITY_FAILED"));
    for t in [
        "STUB-BAD-NONCE",
        "STUB-WRONG-PKG",
        "STUB-BAD-CERT",
        "ngawur",
    ] {
        let (st, v) = check(&r, Some(t), jakarta()).await; // M03-M05
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "INTEGRITY_FAILED"),
            "{t}"
        );
    }
    assert_eq!(events(&pool, r.buyer_id, "MOCK_FLAG").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn heuristik_n04_n05_e02_m02(pool: PgPool) {
    let r = rig(&pool, Some(10), None).await;
    let (_, v) = check(&r, Some("STUB-OK"), fix(-6.2001, 106.8166, 8.5, 60, false)).await;
    assert_eq!(v["data"]["ok"], true);
    // Surabaya 60 detik kemudian, is_mock=false: klien berbohong, server memblokir (M02, N04).
    let (st, v) = check(&r, Some("STUB-OK"), fix(-7.2575, 112.7521, 8.0, 0, false)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "MOCK_LOCATION_DETECTED")
    );
    assert_eq!(issues(&v), vec!["IMPOSSIBLE_SPEED"]);
    assert_eq!(events(&pool, r.buyer_id, "IMPOSSIBLE_SPEED").await, 1);
    // Fix lompat tidak menjadi baseline: kembali ke Jakarta tetap lolos.
    let (_, v) = check(&r, Some("STUB-OK"), jakarta()).await;
    assert_eq!(v["data"]["ok"], true, "{v}");

    let (st, v) = check(&r, Some("STUB-OK"), fix(-6.2001, 106.8166, 0.0, 1, false)).await; // N05
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "MOCK_LOCATION_DETECTED")
    );
    assert_eq!(issues(&v), vec!["ACCURACY_ANOMALY"]);
    assert_eq!(events(&pool, r.buyer_id, "ACCURACY_ANOMALY").await, 1);

    let (st, v) = check(&r, Some("STUB-OK"), fix(-6.2001, 106.8166, 150.0, 1, false)).await; // E02
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (v["data"]["ok"].clone(), v["data"]["reason"].clone()),
        (json!(false), json!("ACCURACY_LOW"))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn validasi_n06_e03_e07_tanpa_event(pool: PgPool) {
    let r = rig(&pool, Some(11), None).await;
    let (st, v) = check(&r, Some("STUB-OK"), fix(-6.2, 106.8, 8.0, 121, false)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
    assert_eq!(v["error"]["message"], "Data lokasi tidak valid.");
    assert_eq!(issues(&v), vec!["STALE_FIX"]);
    let (_, v) = check(&r, Some("STUB-OK"), fix(-6.2, 106.8, 8.0, -31, false)).await;
    assert_eq!(issues(&v), vec!["FUTURE_FIX"]);
    let (st, _) = check(&r, Some("STUB-OK"), fix(-6.2, 106.8, 8.0, -29, false)).await;
    assert_eq!(st, StatusCode::OK);
    let (_, v) = check(&r, Some("STUB-OK"), fix(91.0, 181.0, 8.0, 1, false)).await;
    assert_eq!(issues(&v), vec!["OUT_OF_RANGE", "OUT_OF_RANGE"]);
    let (_, v) = check(&r, Some("STUB-OK"), json!({"lat": 1, "extra": 2})).await;
    assert_eq!(code(&v), "VALIDATION_ERROR");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM gps_integrity_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn audience_n09_dan_guard_c05_m07(pool: PgPool) {
    let r = rig(&pool, Some(12), None).await;
    let (st, v) = post(&r, CHECK, &r.seller, SELLER_PKG, Some("STUB-OK"), jakarta()).await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "AUDIENCE_MISMATCH"));
    let (st, v) = post(&r, CHECK, "", BUYER_PKG, Some("STUB-OK"), jakarta()).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNAUTHORIZED, "UNAUTHENTICATED")
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM gps_integrity_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);

    let (st, v) = post(
        &r,
        GUARDED,
        &r.seller,
        SELLER_PKG,
        Some("STUB-OK"),
        jakarta(),
    )
    .await; // C05
    assert_eq!((st, v["data"]["ok"].clone()), (StatusCode::OK, json!(true)));
    let (st, v) = post(
        &r,
        GUARDED,
        &r.seller,
        SELLER_PKG,
        Some("STUB-OK"),
        fix(-6.2, 106.8, 8.0, 1, true),
    )
    .await; // M07
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "MOCK_LOCATION_DETECTED")
    );
    let (st, v) = post(&r, GUARDED, &r.seller, SELLER_PKG, None, jakarta()).await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "INTEGRITY_FAILED"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn e04_tiga_mock_dalam_24_jam_publish_sekali(pool: PgPool) {
    let r = rig(&pool, Some(13), None).await;
    let client = RedisCache::connect(&redis_url(13)).await.unwrap();
    let mut rx = cache::pubsub::subscribe(client.client(), "gps.mock_threshold_reached")
        .await
        .unwrap();
    for _ in 0..4 {
        let (st, _) = check(&r, Some("STUB-OK"), fix(-6.2, 106.8, 8.0, 1, true)).await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }
    assert_eq!(events(&pool, r.buyer_id, "MOCK_FLAG").await, 4);
    let msg = tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
        .await
        .expect("event terbit")
        .unwrap();
    let p: Value = serde_json::from_str(&msg).unwrap();
    assert_eq!(p["user_id"], r.buyer_id.to_string());
    assert_eq!(p["count"], 3);
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(400), rx.recv())
            .await
            .is_err(),
        "hanya sekali"
    );
    let flagged: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM gps_integrity_events WHERE user_id = $1 AND detail->>'flagged_for_review' = 'true'",
    )
    .bind(r.buyer_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(flagged, 2, "insiden ke-3 dan ke-4 ditandai untuk admin");
}

#[sqlx::test(migrations = "../../migrations")]
async fn e08_redis_mati_nonce_fail_closed(pool: PgPool) {
    let r = rig(&pool, None, Some(RedisCache::disconnected())).await;
    let (st, v) = check(&r, Some("STUB-OK"), jakarta()).await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "INTEGRITY_FAILED"));
}

#[test]
fn m06_stub_di_prod_menghentikan_boot() {
    let mut a = AuthSettings::insecure_for_tests();
    a.app_env = "prod".into();
    a.integrity_mode = "STUB".into();
    a.otp_test_code = None;
    let err = a.validate().unwrap_err();
    assert!(err.contains("INTEGRITY_MODE=STUB"), "{err}");
    a.integrity_mode = "REAL".into();
    assert!(a.validate().is_ok());
    a.integrity_mode = "LAINNYA".into();
    assert!(a.validate().is_err());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a43_audience_web_lewati_integritas_tapi_mock_tetap_ditolak(pool: PgPool) {
    use services::gps::{GpsInput, GpsReject};
    let state = {
        let redis = RedisCache::connect(&redis_url(13)).await.unwrap();
        let config = Config {
            database_url: String::new(),
            redis_url: None,
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            password_pepper: "p".into(),
            trust_proxy: false,
            cors_allowed_origins: vec![],
            metrics_basic_auth: None,
            enable_test_routes: true,
            tos_url: "https://example.test/tos".into(),
            auth: AuthSettings::insecure_for_tests(),
            notify: NotifySettings::default(),
        };
        api::state::Inner::new(config, pool.clone(), Some(redis))
    };
    let uid = Uuid::new_v4();
    let gps_fix = |mock: bool| domain::geo::GpsFix {
        lat: -6.2001,
        lng: 106.8166,
        accuracy_m: 8.5,
        captured_at: Utc::now() - Duration::seconds(5),
        is_mock: mock,
    };
    let input = |pkg, mock| GpsInput {
        user_id: uid,
        device_id: None,
        app_pkg: pkg,
        fix: gps_fix(mock),
        integrity_token: None,
        request_hash: "h",
    };
    let ok = state.gps.check(&input("web-seller", false)).await.unwrap();
    assert!(ok.ok);
    assert!(matches!(
        state.gps.check(&input("web-seller", true)).await,
        Err(GpsReject::Mock(_))
    ));
    assert!(matches!(
        state.gps.check(&input("com.daridanke.seller", false)).await,
        Err(GpsReject::Integrity)
    ));
}
