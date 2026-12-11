#![allow(dead_code)]
//! admin-console 1.1 dan 2.2-2.11: pengaturan global (riwayat, rollback, versi), matriks RBAC/CSRF,
//! dasbor, pembeli, akun admin, audit, pengumuman dan laporan CSV lewat router sungguhan.

use api::config::{AuthSettings, Config, NotifySettings};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use services::tokens::{hash_refresh_token, Audience};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

mod common;

struct Rig {
    router: axum::Router,
    state: api::state::AppState,
}

async fn rig(_pool: &PgPool) -> Rig {
    let url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into());
    let redis = cache::redis::RedisCache::connect(&format!("{}/11", url.trim_end_matches('/')))
        .await
        .unwrap();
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
    let state = api::state::Inner::new(config, _pool.clone(), Some(redis));
    Rig {
        router: api::app::router(state.clone()),
        state,
    }
}

struct Admin {
    id: Uuid,
    token: String,
    csrf: String,
}

async fn admin(r: &Rig, pool: &PgPool, role: &str) -> Admin {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, role, admin_role, email, password_hash, full_name, status) VALUES ($1, 'ADMIN', $2::admin_role, $3, 'x', 'Admin Uji', 'ACTIVE')")
        .bind(id).bind(role).bind(format!("{id}@uji.test")).execute(pool).await.unwrap();
    session(r, pool, id).await
}

async fn session(r: &Rig, pool: &PgPool, id: Uuid) -> Admin {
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

async fn reauth(pool: &PgPool, a: &Admin) {
    sqlx::query("UPDATE users SET reauth_at = now() WHERE id = $1")
        .bind(a.id)
        .execute(pool)
        .await
        .unwrap();
}

async fn raw_call(
    r: &Rig,
    a: Option<&Admin>,
    csrf: bool,
    m: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, String, Value) {
    let mut req = Request::builder()
        .method(m)
        .uri(format!("/api/v1{path}"))
        .header("x-app-id", "web-admin")
        .header("content-type", "application/json");
    if let Some(a) = a {
        req = req.header("cookie", format!("ddk_admin={}", a.token));
        if csrf {
            req = req.header("x-csrf-token", &a.csrf);
        }
    }
    let body = Body::from(body.map(|b| b.to_string()).unwrap_or_else(|| "{}".into()));
    let res = r
        .router
        .clone()
        .oneshot(req.body(body).unwrap())
        .await
        .unwrap();
    let st = res.status();
    let ctype = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let v = serde_json::from_str(&text).unwrap_or_default();
    let _ = ctype;
    (st, text, v)
}

async fn call(r: &Rig, a: &Admin, m: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    let (s, _, v) = raw_call(r, Some(a), true, m, path, body).await;
    (s, v)
}

fn code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("")
}

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn setting(pool: &PgPool, key: &str) -> Value {
    sqlx::query_scalar("SELECT value FROM system_settings WHERE key = $1")
        .bind(key)
        .fetch_one(pool)
        .await
        .unwrap()
}

const ROLES: [&str; 4] = [
    "SUPER_ADMIN",
    "OPS_ADMIN",
    "DISPUTE_MEDIATOR",
    "SUPPORT_VIEWER",
];

// ======================================================================== 1.1 migrasi

/// admin-console 1.1: tabel `announcements` memegang batas judul, isi, severity, audience dan rentang waktu.
#[sqlx::test(migrations = "../../migrations")]
async fn announcements_table_enforces_its_constraints(pool: PgPool) {
    let ok = "INSERT INTO announcements (title, body, severity, audience, starts_at, ends_at) \
              VALUES ('Judul', 'Isi', 'INFO', 'ALL', now(), now() + interval '1 day')";
    sqlx::query(ok).execute(&pool).await.unwrap();
    for bad in [
        "('Ab', 'Isi', 'INFO', 'ALL', now(), now() + interval '1 day')",
        "('Judul', 'Isi', 'CRITICAL', 'ALL', now(), now() + interval '1 day')",
        "('Judul', 'Isi', 'INFO', 'ADMIN', now(), now() + interval '1 day')",
        "('Judul', 'Isi', 'INFO', 'ALL', now(), now() - interval '1 day')",
    ] {
        let sql = format!("INSERT INTO announcements (title, body, severity, audience, starts_at, ends_at) VALUES {bad}");
        let err = sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&pool)
            .await
            .unwrap_err();
        assert_eq!(
            err.as_database_error()
                .and_then(|e| e.code().map(|c| c.to_string()))
                .as_deref(),
            Some("23514"),
            "{bad}"
        );
    }
    let long = "x".repeat(301);
    let err = sqlx::query("INSERT INTO announcements (title, body, severity, audience, starts_at, ends_at) VALUES ('Judul', $1, 'INFO', 'ALL', now(), now() + interval '1 day')")
        .bind(long).execute(&pool).await.unwrap_err();
    assert_eq!(
        err.as_database_error()
            .and_then(|e| e.code().map(|c| c.to_string()))
            .as_deref(),
        Some("23514")
    );
}

// ======================================================================== 2.2 / 2.3 pengaturan

#[sqlx::test(migrations = "../../migrations")]
async fn settings_list_exposes_rules_and_is_super_only(pool: PgPool) {
    let r = rig(&pool).await;
    let sa = admin(&r, &pool, "SUPER_ADMIN").await;
    let (st, v) = call(&r, &sa, "GET", "/admin/settings", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let items = v["data"]["items"].as_array().unwrap();
    assert!(items.len() >= 80);
    let row = items
        .iter()
        .find(|i| i["key"] == "radius_global_max_m")
        .unwrap();
    assert_eq!(row["value"], 10000);
    assert_eq!(row["rule"]["type"], "int");
    assert_eq!(row["rule"]["min"], 2000);
    assert_eq!(row["rule"]["max"], 25000);
    assert!(row["updated_at"].is_string());
    for role in &ROLES[1..] {
        let a = admin(&r, &pool, role).await;
        let (st, v) = call(&r, &a, "GET", "/admin/settings", None).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
            "{role}"
        );
        let (st, v) = call(
            &r,
            &a,
            "GET",
            "/admin/settings/radius_global_max_m/history",
            None,
        )
        .await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
            "{role}"
        );
    }
}

/// C04, N02, N03, E05: ubah dalam rentang, di luar rentang, tanpa re-auth, versi basi.
#[sqlx::test(migrations = "../../migrations")]
async fn put_setting_validates_checks_version_and_writes_history_and_audit(pool: PgPool) {
    let r = rig(&pool).await;
    let sa = admin(&r, &pool, "SUPER_ADMIN").await;
    let path = "/admin/settings/radius_global_max_m";
    // N03: tanpa re-auth
    let (st, v) = call(&r, &sa, "PUT", path, Some(json!({"value": 8000}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNAUTHORIZED, "UNAUTHENTICATED"),
        "{v}"
    );
    assert_eq!(setting(&pool, "radius_global_max_m").await, 10000);
    reauth(&pool, &sa).await;
    // N02: di luar rentang
    let (st, v) = call(&r, &sa, "PUT", path, Some(json!({"value": 25001}))).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "{v}"
    );
    assert_eq!(setting(&pool, "radius_global_max_m").await, 10000);
    // C04
    let (_, list) = call(&r, &sa, "GET", "/admin/settings", None).await;
    let stamp = list["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["key"] == "radius_global_max_m")
        .unwrap()["updated_at"]
        .clone();
    let (st, v) = call(
        &r,
        &sa,
        "PUT",
        path,
        Some(json!({"value": 8000, "expected_updated_at": stamp})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["value"], 8000);
    assert!(v["data"]["updated_at"].is_string());
    assert_eq!(setting(&pool, "radius_global_max_m").await, 8000);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM system_settings_history WHERE key = 'radius_global_max_m'"
        )
        .await,
        1
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM admin_audit_logs WHERE action = 'SETTING_UPDATE' AND target_id = 'radius_global_max_m'").await, 1);
    // cache `cfg:` dibuang: baca lewat servis memberi nilai baru
    assert_eq!(
        r.state.settings.get("radius_global_max_m").await.unwrap(),
        8000
    );
    // E05: stempel lama tidak lagi berlaku
    let (st, v) = call(
        &r,
        &sa,
        "PUT",
        path,
        Some(json!({"value": 9000, "expected_updated_at": stamp})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "VERSION_CONFLICT"),
        "{v}"
    );
    assert_eq!(setting(&pool, "radius_global_max_m").await, 8000);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM system_settings_history WHERE key = 'radius_global_max_m'"
        )
        .await,
        1
    );
    // key tidak dikenal
    let (st, v) = call(
        &r,
        &sa,
        "PUT",
        "/admin/settings/tidak_ada",
        Some(json!({"value": 1})),
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"), "{v}");
}

/// C05 dan E03: rollback ke `old_value` terakhir, key tanpa riwayat 404, rollback melewati validasi.
#[sqlx::test(migrations = "../../migrations")]
async fn rollback_restores_previous_value_and_refuses_without_history(pool: PgPool) {
    let r = rig(&pool).await;
    let sa = admin(&r, &pool, "SUPER_ADMIN").await;
    reauth(&pool, &sa).await;
    let rb = "/admin/settings/radius_global_max_m/rollback";
    // E03: belum pernah diubah
    let (st, v) = call(&r, &sa, "POST", rb, None).await;
    assert_eq!((st, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"), "{v}");
    let (st, v) = call(
        &r,
        &sa,
        "GET",
        "/admin/settings/radius_global_max_m/history",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["data"]["items"].as_array().unwrap().len(), 0);
    call(
        &r,
        &sa,
        "PUT",
        "/admin/settings/radius_global_max_m",
        Some(json!({"value": 8000})),
    )
    .await;
    // tanpa re-auth
    sqlx::query("UPDATE users SET reauth_at = now() - interval '1 hour'")
        .execute(&pool)
        .await
        .unwrap();
    let (st, _) = call(&r, &sa, "POST", rb, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(setting(&pool, "radius_global_max_m").await, 8000);
    reauth(&pool, &sa).await;
    // C05
    let (st, v) = call(&r, &sa, "POST", rb, None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["value"], 10000);
    assert_eq!(setting(&pool, "radius_global_max_m").await, 10000);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM system_settings_history WHERE key = 'radius_global_max_m'"
        )
        .await,
        2
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'SETTING_ROLLBACK'"
        )
        .await,
        1
    );
    let (_, v) = call(
        &r,
        &sa,
        "GET",
        "/admin/settings/radius_global_max_m/history",
        None,
    )
    .await;
    assert_eq!(v["data"]["items"][0]["new_value"], 10000, "terbaru dulu");
    // rollback tetap divalidasi: riwayat yang kini di luar rentang ditolak
    sqlx::query("INSERT INTO system_settings_history (key, old_value, new_value, changed_by) VALUES ('radius_global_max_m', '99999', '10000', $1)")
        .bind(sa.id).execute(&pool).await.unwrap();
    let (st, v) = call(&r, &sa, "POST", rb, None).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "{v}"
    );
    assert_eq!(setting(&pool, "radius_global_max_m").await, 10000);
    // peran lain
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    reauth(&pool, &ops).await;
    let (st, v) = call(&r, &ops, "POST", rb, None).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    let (st, v) = call(
        &r,
        &ops,
        "PUT",
        "/admin/settings/radius_global_max_m",
        Some(json!({"value": 5000})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    assert_eq!(setting(&pool, "radius_global_max_m").await, 10000);
}

// ======================================================================== 2.4 / 2.5 re-auth, CSRF, matriks

#[sqlx::test(migrations = "../../migrations")]
async fn csrf_audience_and_unauthenticated_are_refused_before_any_change(pool: PgPool) {
    let r = rig(&pool).await;
    let sa = admin(&r, &pool, "SUPER_ADMIN").await;
    reauth(&pool, &sa).await;
    // M06: tanpa X-CSRF-Token
    let (st, _, v) = raw_call(
        &r,
        Some(&sa),
        false,
        "PUT",
        "/admin/settings/radius_global_max_m",
        Some(json!({"value": 8000})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "CSRF_INVALID"),
        "{v}"
    );
    assert_eq!(setting(&pool, "radius_global_max_m").await, 10000);
    // tanpa sesi
    let (st, _, _) = raw_call(&r, None, false, "GET", "/admin/dashboard/summary", None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    // M05: token Bearer bukan admin
    let req = Request::builder()
        .uri("/api/v1/admin/dashboard/summary")
        .header("authorization", "Bearer bukan-token")
        .body(Body::empty())
        .unwrap();
    let res = r.router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

// ======================================================================== bantu pembeli dan order

async fn buyer_row(pool: &PgPool, name: &str, phone_tail: u32) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES ($1, 'BUYER', $2, 'argon2id$x', $3, 'ACTIVE')")
        .bind(id).bind(format!("+62813{phone_tail:08}")).bind(name).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO buyer_profiles (user_id) VALUES ($1)")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    let dev = Uuid::new_v4();
    sqlx::query("INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, session_valid_after) VALUES ($1, $2, $3, 'android', 'com.daridanke.buyer', now() - interval '1 hour')")
        .bind(dev).bind(id).bind(format!("fp-{dev}")).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) VALUES (gen_random_uuid(), $1, $2, gen_random_uuid(), $3, 'daridanke-buyer', now() + interval '1 day')")
        .bind(id).bind(dev).bind(hash_refresh_token(&Uuid::new_v4().to_string())).execute(pool).await.unwrap();
    id
}

async fn buyer_bearer(r: &Rig, pool: &PgPool) -> String {
    let tokens = services::tokens::TokenService::from_spec(
        &r.state.config.auth.jwt_signing_keys,
        &r.state.config.auth.jwt_current_kid,
        &r.state.config.auth.jwt_issuer,
    )
    .unwrap();
    let id = buyer_row(pool, "Pembeli Token", 99_000_001).await;
    let dev: Uuid = sqlx::query_scalar("SELECT id FROM devices WHERE user_id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap();
    tokens
        .issue(
            chrono::Utc::now().timestamp(),
            id,
            Audience::Buyer,
            "BUYER",
            "com.daridanke.buyer",
            dev,
        )
        .unwrap()
        .0
}

// ======================================================================== 2.6 dasbor

/// C01 dan M05: KPI sesuai data uji; semua sub-peran admin boleh membaca; token pembeli ditolak.
#[sqlx::test(migrations = "../../migrations")]
async fn dashboard_summary_counts_match_seed_and_audience_is_checked(pool: PgPool) {
    let r = rig(&pool).await;
    common::seed_parties(&pool).await;
    for (n, st) in [
        (1, "COMPLETED"),
        (2, "PENDING_SELLER"),
        (3, "CANCELLED_BY_BUYER"),
        (4, "ACCEPTED"),
    ] {
        common::exec(&pool, &common::order_sql(n, st))
            .await
            .unwrap();
    }
    sqlx::query("UPDATE orders SET delivered_at = now() WHERE status = 'COMPLETED'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE orders SET accepted_at = created_at + interval '60 seconds' WHERE status IN ('ACCEPTED','COMPLETED')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO disputes (id, order_id, opened_by, reason, description, requested_amount, status, seller_deadline_at, admin_sla_at) VALUES (gen_random_uuid(), $1, $2, 'DAMAGED', 'Barang rusak saat diterima', 1000, 'UNDER_REVIEW', now(), now() - interval '1 hour')")
        .bind(uuid::Uuid::parse_str(&common::order_id(1)).unwrap()).bind(uuid::Uuid::parse_str(common::BUYER).unwrap())
        .execute(&pool).await.unwrap();
    sqlx::query("UPDATE stores SET status = 'PENDING_REVIEW'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO notification_outbox (id, channel, to_address, template, params, status) VALUES (gen_random_uuid(), 'WHATSAPP', '+6281200000001', 't', '{}', 'FAILED')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO gps_integrity_events (user_id, event) VALUES ($1, 'MOCK_FLAG')")
        .bind(uuid::Uuid::parse_str(common::BUYER).unwrap())
        .execute(&pool)
        .await
        .unwrap();
    for role in ROLES {
        let a = admin(&r, &pool, role).await;
        let (st, v) = call(&r, &a, "GET", "/admin/dashboard/summary", None).await;
        assert_eq!(st, StatusCode::OK, "{role} {v}");
        let d = &v["data"];
        assert_eq!(d["orders_today"], 4, "{d}");
        assert_eq!(d["orders_active"], 2);
        assert_eq!(d["gmv_today"], 110000);
        assert_eq!(d["cancel_rate_pct"], 25.0);
        assert_eq!(d["avg_seller_response_sec"], 60);
        assert_eq!(d["disputes_open"], 1);
        assert_eq!(d["disputes_sla_breached"], 1);
        assert_eq!(d["stores_pending"], 1);
        assert_eq!(d["wa_failed_24h"], 1);
        assert_eq!(d["gps_mock_incidents_24h"], 1);
    }
    // M05
    let bearer = buyer_bearer(&r, &pool).await;
    let req = Request::builder()
        .uri("/api/v1/admin/dashboard/summary")
        .header("authorization", format!("Bearer {bearer}"))
        .header("x-app-id", "com.daridanke.buyer")
        .header("x-app-version", "1.0.0")
        .body(Body::empty())
        .unwrap();
    let res = r.router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    let v: Value =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(code(&v), "AUDIENCE_MISMATCH");
}

// ======================================================================== 2.7 pembeli

/// C03, N01, E01, M04: daftar/cari, detail, suspend (alasan wajib), aktifkan, blokir perangkat, audit.
#[sqlx::test(migrations = "../../migrations")]
async fn buyers_list_detail_and_status_actions_are_audited(pool: PgPool) {
    let r = rig(&pool).await;
    let b1 = buyer_row(&pool, "Budi Santoso", 11_111_111).await;
    let _b2 = buyer_row(&pool, "Siti Aminah", 22_222_222).await;
    let seller = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES ($1, 'SELLER', '+6281399999999', 'x', 'Penjual Uji', 'ACTIVE')").bind(seller).execute(&pool).await.unwrap();
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let viewer = admin(&r, &pool, "SUPPORT_VIEWER").await;
    // daftar dan pencarian (nama atau nomor); penjual tidak ikut
    let (st, v) = call(&r, &viewer, "GET", "/admin/buyers", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"].as_array().unwrap().len(), 2);
    let (_, v) = call(&r, &viewer, "GET", "/admin/buyers?q=budi", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    assert_eq!(v["data"][0]["full_name"], "Budi Santoso");
    let (_, v) = call(&r, &viewer, "GET", "/admin/buyers?q=22222222", None).await;
    assert_eq!(v["data"][0]["full_name"], "Siti Aminah");
    // E01: tidak ada hasil, bukan galat; karakter LIKE diperlakukan literal
    for q in ["tidak-ada-xyz", "%25", "_"] {
        let (st, v) = call(&r, &viewer, "GET", &format!("/admin/buyers?q={q}"), None).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(v["data"].as_array().unwrap().len(), 0, "{q}");
    }
    // detail
    let (st, v) = call(&r, &viewer, "GET", &format!("/admin/buyers/{b1}"), None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["status"], "ACTIVE");
    assert_eq!(v["data"]["blacklisted"], false);
    assert!(v["data"]["devices"].as_array().unwrap().len() == 1);
    assert!(v["data"]["devices"][0].get("device_fingerprint").is_none());
    let (st, _) = call(&r, &viewer, "GET", &format!("/admin/buyers/{seller}"), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "penjual bukan pembeli");
    // M04: SUPPORT_VIEWER tidak boleh mengubah
    let (st, v) = call(
        &r,
        &viewer,
        "POST",
        &format!("/admin/users/{b1}/suspend"),
        Some(json!({"reason": "uji"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    // N01: alasan wajib
    for body in [
        json!({}),
        json!({"reason": "   "}),
        json!({"reason": "x".repeat(1001)}),
    ] {
        let (st, v) = call(
            &r,
            &ops,
            "POST",
            &format!("/admin/users/{b1}/suspend"),
            Some(body),
        )
        .await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            "{v}"
        );
    }
    assert_eq!(
        count(
            &pool,
            &format!("SELECT count(*) FROM users WHERE id = '{b1}' AND status = 'ACTIVE'")
        )
        .await,
        1
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM admin_audit_logs").await,
        0
    );
    // C03
    let (st, v) = call(
        &r,
        &ops,
        "POST",
        &format!("/admin/users/{b1}/suspend"),
        Some(json!({"reason": "Banyak laporan penipuan"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(count(&pool, &format!("SELECT count(*) FROM users WHERE id = '{b1}' AND status = 'SUSPENDED' AND status_reason = 'Banyak laporan penipuan'")).await, 1);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'USER_SUSPEND'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            &format!(
                "SELECT count(*) FROM refresh_tokens WHERE user_id = '{b1}' AND revoked_at IS NULL"
            )
        )
        .await,
        0,
        "sesi dicabut"
    );
    // dua kali: tidak dalam status ACTIVE
    let (st, v) = call(
        &r,
        &ops,
        "POST",
        &format!("/admin/users/{b1}/suspend"),
        Some(json!({"reason": "lagi"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION"),
        "{v}"
    );
    // aktifkan
    let (st, v) = call(
        &r,
        &ops,
        "POST",
        &format!("/admin/users/{b1}/activate"),
        Some(json!({"reason": "Banding diterima"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(count(&pool, &format!("SELECT count(*) FROM users WHERE id = '{b1}' AND status = 'ACTIVE' AND status_reason IS NULL")).await, 1);
    let (st, v) = call(
        &r,
        &ops,
        "POST",
        &format!("/admin/users/{b1}/activate"),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION"),
        "{v}"
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'USER_ACTIVATE'"
        )
        .await,
        1
    );
    // penjual / id asing -> 404
    for id in [seller, Uuid::new_v4()] {
        let (st, _) = call(
            &r,
            &ops,
            "POST",
            &format!("/admin/users/{id}/suspend"),
            Some(json!({"reason": "uji"})),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    }
    // blacklist lewat rute fraud-reputation memakai hash layanan yang sama; detail menampilkannya
    let (st, v) = call(
        &r,
        &ops,
        "POST",
        &format!("/admin/users/{b1}/blacklist"),
        Some(json!({"kind": "PHONE", "reason": "Penipuan"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let want = services::auth::blacklist_hash(b"p", "PHONE", "+6281311111111");
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM blacklists WHERE kind = 'PHONE'"
        )
        .await,
        1
    );
    let got: Vec<u8> = sqlx::query_scalar("SELECT value_hash FROM blacklists WHERE kind = 'PHONE'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(got, want);
    let (_, v) = call(&r, &viewer, "GET", &format!("/admin/buyers/{b1}"), None).await;
    assert_eq!(v["data"]["blacklisted"], true);
    // blokir perangkat
    let dev: Uuid = sqlx::query_scalar("SELECT id FROM devices WHERE user_id = $1")
        .bind(b1)
        .fetch_one(&pool)
        .await
        .unwrap();
    let (st, v) = call(
        &r,
        &viewer,
        "POST",
        &format!("/admin/users/{b1}/devices/{dev}/block"),
        Some(json!({"reason": "uji"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
        "{v}"
    );
    let (st, v) = call(
        &r,
        &ops,
        "POST",
        &format!("/admin/users/{b1}/devices/{dev}/block"),
        Some(json!({"reason": "Perangkat dipakai banyak akun"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        count(
            &pool,
            &format!("SELECT count(*) FROM devices WHERE id = '{dev}' AND is_blocked")
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM blacklists WHERE kind = 'DEVICE'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'DEVICE_BLOCK'"
        )
        .await,
        1
    );
    let (st, _) = call(
        &r,
        &ops,
        "POST",
        &format!("/admin/users/{b1}/devices/{}/block", Uuid::new_v4()),
        Some(json!({"reason": "uji"})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

// ======================================================================== 2.8 akun admin

/// C06, N05, E02: buat, nonaktifkan, email ganda, super admin terakhir, reset 2FA, ubah peran.
#[sqlx::test(migrations = "../../migrations")]
async fn admin_accounts_lifecycle_and_last_super_guard(pool: PgPool) {
    let r = rig(&pool).await;
    let sa = admin(&r, &pool, "SUPER_ADMIN").await;
    reauth(&pool, &sa).await;
    let new = json!({"email": "ops.baru@uji.test", "full_name": "Ops Baru", "admin_role": "OPS_ADMIN", "password": "Sandi-Panjang-123"});
    // tanpa re-auth
    sqlx::query("UPDATE users SET reauth_at = NULL")
        .execute(&pool)
        .await
        .unwrap();
    let (st, _) = call(&r, &sa, "POST", "/admin/admins", Some(new.clone())).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    reauth(&pool, &sa).await;
    // validasi
    for bad in [
        json!({"email": "bukan-email", "full_name": "Ops", "admin_role": "OPS_ADMIN", "password": "Sandi-Panjang-123"}),
        json!({"email": "a@uji.test", "full_name": "Ops", "admin_role": "ROOT", "password": "Sandi-Panjang-123"}),
        json!({"email": "a@uji.test", "full_name": "Ops", "admin_role": "OPS_ADMIN", "password": "pendek"}),
    ] {
        let (st, v) = call(&r, &sa, "POST", "/admin/admins", Some(bad)).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            "{v}"
        );
    }
    let (st, v) = call(&r, &sa, "POST", "/admin/admins", Some(new.clone())).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let id: Uuid = v["data"]["id"].as_str().unwrap().parse().unwrap();
    assert!(v["data"].get("password").is_none() && v["data"].get("password_hash").is_none());
    assert_eq!(count(&pool, &format!("SELECT count(*) FROM users WHERE id = '{id}' AND role = 'ADMIN' AND admin_role = 'OPS_ADMIN' AND status = 'ACTIVE' AND NOT totp_enabled")).await, 1);
    // N05
    let (st, v) = call(&r, &sa, "POST", "/admin/admins", Some(new.clone())).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "ALREADY_EXISTS"),
        "{v}"
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM users WHERE role = 'ADMIN'").await,
        2
    );
    // daftar
    let (_, v) = call(&r, &sa, "GET", "/admin/admins", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 2);
    assert!(v["data"][0].get("password_hash").is_none());
    // ubah peran
    let (st, v) = call(
        &r,
        &sa,
        "PUT",
        &format!("/admin/admins/{id}"),
        Some(json!({"admin_role": "DISPUTE_MEDIATOR"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        count(
            &pool,
            &format!(
                "SELECT count(*) FROM users WHERE id = '{id}' AND admin_role = 'DISPUTE_MEDIATOR'"
            )
        )
        .await,
        1
    );
    // reset 2FA
    sqlx::query("UPDATE users SET totp_enabled = true, totp_secret_enc = '\\x00' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (st, v) = call(
        &r,
        &sa,
        "POST",
        &format!("/admin/admins/{id}/reset-2fa"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(count(&pool, &format!("SELECT count(*) FROM users WHERE id = '{id}' AND NOT totp_enabled AND totp_secret_enc IS NULL")).await, 1);
    // nonaktifkan: sesi target mati seketika
    let target = session(&r, &pool, id).await;
    let (st, _) = call(&r, &target, "GET", "/admin/dashboard/summary", None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, v) = call(
        &r,
        &sa,
        "POST",
        &format!("/admin/admins/{id}/deactivate"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        count(
            &pool,
            &format!("SELECT count(*) FROM users WHERE id = '{id}' AND status = 'SUSPENDED'")
        )
        .await,
        1
    );
    let (st, _) = call(&r, &target, "GET", "/admin/dashboard/summary", None).await;
    assert_eq!(
        st,
        StatusCode::UNAUTHORIZED,
        "akun nonaktif tidak bisa memakai sesi"
    );
    let (_, v) = call(&r, &sa, "GET", "/admin/admins", None).await;
    assert!(v["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["id"] == id.to_string() && a["status"] == "SUSPENDED"));
    // E02: satu-satunya SUPER_ADMIN aktif tidak boleh dinonaktifkan atau diturunkan
    let (st, v) = call(
        &r,
        &sa,
        "POST",
        &format!("/admin/admins/{}/deactivate", sa.id),
        None,
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "LAST_SUPER_ADMIN"),
        "{v}"
    );
    let (st, v) = call(
        &r,
        &sa,
        "PUT",
        &format!("/admin/admins/{}", sa.id),
        Some(json!({"admin_role": "OPS_ADMIN"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "LAST_SUPER_ADMIN"),
        "{v}"
    );
    assert_eq!(count(&pool, &format!("SELECT count(*) FROM users WHERE id = '{}' AND status = 'ACTIVE' AND admin_role = 'SUPER_ADMIN'", sa.id)).await, 1);
    // dengan SUPER kedua, yang pertama boleh dinonaktifkan
    let sb = admin(&r, &pool, "SUPER_ADMIN").await;
    let (st, v) = call(
        &r,
        &sa,
        "POST",
        &format!("/admin/admins/{}/deactivate", sb.id),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(count(&pool, "SELECT count(*) FROM admin_audit_logs WHERE action IN ('ADMIN_CREATE','ADMIN_UPDATE','ADMIN_RESET_2FA','ADMIN_DEACTIVATE')").await, 5);
    // peran lain ditolak
    for role in &ROLES[1..] {
        let a = admin(&r, &pool, role).await;
        reauth(&pool, &a).await;
        for (m, p) in [
            ("GET", "/admin/admins".to_string()),
            ("POST", "/admin/admins".to_string()),
            ("POST", format!("/admin/admins/{id}/deactivate")),
        ] {
            let (st, v) = call(&r, &a, m, &p, Some(new.clone())).await;
            assert_eq!(
                (st, code(&v)),
                (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
                "{role} {p}"
            );
        }
    }
}

// ======================================================================== 2.9 audit

/// C07 dan M02: filter per aksi, ekspor CSV memuat baris yang sama, hanya SUPER_ADMIN.
#[sqlx::test(migrations = "../../migrations")]
async fn audit_log_list_filter_csv_and_super_only(pool: PgPool) {
    let r = rig(&pool).await;
    let sa = admin(&r, &pool, "SUPER_ADMIN").await;
    for (a, t) in [
        ("USER_SUSPEND", "u1"),
        ("USER_SUSPEND", "u2"),
        ("SETTING_UPDATE", "radius_global_max_m"),
    ] {
        sqlx::query("INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, reason) VALUES ($1, $2, 'X', $3, '=HYPERLINK(\"x\")')")
            .bind(sa.id).bind(a).bind(t).execute(&pool).await.unwrap();
    }
    let (st, v) = call(&r, &sa, "GET", "/admin/audit-logs", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"].as_array().unwrap().len(), 3);
    assert!(v["data"][0]["admin_email"].is_string());
    let (_, v) = call(
        &r,
        &sa,
        "GET",
        "/admin/audit-logs?action=USER_SUSPEND",
        None,
    )
    .await;
    assert_eq!(v["data"].as_array().unwrap().len(), 2);
    let (_, v) = call(&r, &sa, "GET", "/admin/audit-logs?limit=1", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    let cursor = v["meta"]["next_cursor"]
        .as_str()
        .expect("halaman berikut")
        .to_owned();
    let (_, v2) = call(
        &r,
        &sa,
        "GET",
        &format!("/admin/audit-logs?limit=5&cursor={cursor}"),
        None,
    )
    .await;
    assert_eq!(v2["data"].as_array().unwrap().len(), 2);
    let (st, v) = call(&r, &sa, "GET", "/admin/audit-logs?from=bukan-tanggal", None).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
    // CSV: baris sama dengan tabel, sel berawalan '=' di-escape
    let (st, text, _) = raw_call(
        &r,
        Some(&sa),
        true,
        "GET",
        "/admin/audit-logs?format=csv&action=USER_SUSPEND",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let lines: Vec<&str> = text.trim_end().lines().collect();
    assert_eq!(lines.len(), 3, "header + 2 baris: {text}");
    assert!(lines[0].starts_with("id,waktu,admin"), "{}", lines[0]);
    assert!(text.contains("'=HYPERLINK"), "{text}");
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'AUDIT_EXPORT'"
        )
        .await,
        1
    );
    for role in &ROLES[1..] {
        let a = admin(&r, &pool, role).await;
        for p in ["/admin/audit-logs", "/admin/audit-logs?format=csv"] {
            let (st, v) = call(&r, &a, "GET", p, None).await;
            assert_eq!(
                (st, code(&v)),
                (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
                "{role}"
            );
        }
    }
}

// ======================================================================== 2.10 pengumuman

/// C09, N06, M-matrix: CRUD oleh SUPER/OPS, endpoint publik hanya yang aktif pada waktu sekarang.
#[sqlx::test(migrations = "../../migrations")]
async fn announcements_crud_validation_and_public_active_filter(pool: PgPool) {
    let r = rig(&pool).await;
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let now = chrono::Utc::now();
    let body = |title: &str, aud: &str, from: i64, to: i64| {
        json!({"title": title, "body": "Isi pengumuman", "severity": "INFO", "audience": aud,
               "starts_at": now + chrono::Duration::hours(from), "ends_at": now + chrono::Duration::hours(to)})
    };
    // N06 dan validasi lain
    for bad in [
        body("Judul valid", "ALL", 2, 1),
        body("Judul valid", "ALL", 1, 1),
        body("Ab", "ALL", -1, 1),
        body("Judul valid", "ADMIN", -1, 1),
        json!({"title": "Judul valid", "body": "x".repeat(301), "severity": "INFO", "audience": "ALL", "starts_at": now, "ends_at": now + chrono::Duration::hours(1)}),
        json!({"title": "Judul valid", "body": "ok", "severity": "FATAL", "audience": "ALL", "starts_at": now, "ends_at": now + chrono::Duration::hours(1)}),
    ] {
        let (st, v) = call(&r, &ops, "POST", "/admin/announcements", Some(bad)).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            "{v}"
        );
    }
    assert_eq!(count(&pool, "SELECT count(*) FROM announcements").await, 0);
    // C09
    let (st, v) = call(
        &r,
        &ops,
        "POST",
        "/admin/announcements",
        Some(body("Promo aktif", "BUYER", -1, 1)),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let live: Uuid = v["data"]["id"].as_str().unwrap().parse().unwrap();
    call(
        &r,
        &ops,
        "POST",
        "/admin/announcements",
        Some(body("Belum mulai", "ALL", 1, 2)),
    )
    .await;
    call(
        &r,
        &ops,
        "POST",
        "/admin/announcements",
        Some(body("Sudah usai", "ALL", -3, -2)),
    )
    .await;
    call(
        &r,
        &ops,
        "POST",
        "/admin/announcements",
        Some(body("Khusus penjual", "SELLER", -1, 1)),
    )
    .await;
    let (_, v) = call(&r, &ops, "GET", "/admin/announcements", None).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 4);
    // publik tanpa autentikasi
    let public = |aud: &str| {
        let r = &r;
        let path = format!("/api/v1/public/announcements{aud}");
        async move {
            let res = r
                .router
                .clone()
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            let st = res.status();
            let v: Value =
                serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes())
                    .unwrap_or_default();
            (st, v)
        }
    };
    let (st, v) = public("").await;
    assert_eq!(st, StatusCode::OK);
    let titles: Vec<&str> = v["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles.len(), 2, "{titles:?}");
    assert!(titles.contains(&"Promo aktif") && titles.contains(&"Khusus penjual"));
    let (_, v) = public("?audience=BUYER").await;
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    assert_eq!(v["data"][0]["title"], "Promo aktif");
    assert!(v["data"][0].get("created_by").is_none());
    let (st, _) = public("?audience=ADMIN").await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    // ubah dan nonaktifkan
    let (st, v) = call(
        &r,
        &ops,
        "PUT",
        &format!("/admin/announcements/{live}"),
        Some(json!({"is_active": false})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (_, v) = public("?audience=BUYER").await;
    assert_eq!(
        v["data"].as_array().unwrap().len(),
        0,
        "nonaktif tidak tampil"
    );
    let (st, v) = call(
        &r,
        &ops,
        "PUT",
        &format!("/admin/announcements/{live}"),
        Some(json!({"ends_at": now - chrono::Duration::hours(5)})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
        "{v}"
    );
    let (st, _) = call(
        &r,
        &ops,
        "DELETE",
        &format!("/admin/announcements/{live}"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = call(
        &r,
        &ops,
        "DELETE",
        &format!("/admin/announcements/{live}"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(count(&pool, "SELECT count(*) FROM admin_audit_logs WHERE action IN ('ANNOUNCEMENT_CREATE','ANNOUNCEMENT_UPDATE','ANNOUNCEMENT_DELETE')").await, 6);
    // peran: SUPER boleh; MEDIATOR dan SUPPORT ditolak
    let sa = admin(&r, &pool, "SUPER_ADMIN").await;
    assert_eq!(
        call(&r, &sa, "GET", "/admin/announcements", None).await.0,
        StatusCode::OK
    );
    for role in ["DISPUTE_MEDIATOR", "SUPPORT_VIEWER"] {
        let a = admin(&r, &pool, role).await;
        for (m, p) in [
            ("GET", "/admin/announcements".to_string()),
            ("POST", "/admin/announcements".to_string()),
            ("DELETE", format!("/admin/announcements/{live}")),
        ] {
            let (st, v) = call(&r, &a, m, &p, Some(body("Judul valid", "ALL", -1, 1))).await;
            assert_eq!(
                (st, code(&v)),
                (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
                "{role} {p}"
            );
        }
    }
}

// ======================================================================== 2.11 laporan CSV

/// C08, E04, M03: unduhan CSV (SUPER/OPS), sel berbahaya di-escape tanpa mengubah data, peran lain 403.
#[sqlx::test(migrations = "../../migrations")]
async fn report_csv_downloads_escape_formulas_and_are_role_gated(pool: PgPool) {
    let r = rig(&pool).await;
    common::seed_parties(&pool).await;
    sqlx::query("UPDATE users SET full_name = '=HYPERLINK(\"http://x\")' WHERE id = $1")
        .bind(Uuid::parse_str(common::BUYER).unwrap())
        .execute(&pool)
        .await
        .unwrap();
    common::exec(&pool, &common::order_sql(1, "COMPLETED"))
        .await
        .unwrap();
    common::exec(&pool, &common::order_sql(2, "CANCELLED_BY_BUYER"))
        .await
        .unwrap();
    sqlx::query("UPDATE orders SET cancelled_at = now(), cancelled_by = 'BUYER', cancel_reason = 'Salah pesan, maaf' WHERE status = 'CANCELLED_BY_BUYER'").execute(&pool).await.unwrap();
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let (st, text, _) = raw_call(
        &r,
        Some(&ops),
        true,
        "GET",
        "/admin/reports/orders.csv",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let lines: Vec<&str> = text.trim_end().lines().collect();
    assert_eq!(
        lines[0],
        "kode_pesanan,dibuat,status,toko,pembeli,subtotal,ongkir,total"
    );
    assert_eq!(lines.len(), 3, "{text}");
    assert!(
        text.contains("DDK-20261203-0001")
            && text.contains("COMPLETED")
            && text.contains("Toko Uji")
    );
    assert!(
        text.contains(",100000,10000,110000"),
        "angka mentah tanpa pemisah: {text}"
    );
    // E04: sel berawalan = diberi '; data aslinya utuh
    assert!(text.contains("\"'=HYPERLINK(\"\"http://x\"\")\""), "{text}");
    let name: String = sqlx::query_scalar("SELECT full_name FROM users WHERE id = $1")
        .bind(Uuid::parse_str(common::BUYER).unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(name.starts_with("=HYPERLINK"));
    assert!(
        !text.contains("+6281200000001") && !text.contains("Jl. Mawar"),
        "tanpa telepon/alamat pembeli"
    );
    let (_, text, _) = raw_call(
        &r,
        Some(&ops),
        true,
        "GET",
        "/admin/reports/cancellations.csv",
        None,
    )
    .await;
    let lines: Vec<&str> = text.trim_end().lines().collect();
    assert_eq!(
        lines[0],
        "kode_pesanan,dibuat,dibatalkan,status,dibatalkan_oleh,alasan,toko"
    );
    assert_eq!(lines.len(), 2, "{text}");
    assert!(text.contains("CANCELLED_BY_BUYER") && text.contains("\"Salah pesan, maaf\""));
    let (_, text, _) = raw_call(
        &r,
        Some(&ops),
        true,
        "GET",
        "/admin/reports/stores.csv",
        None,
    )
    .await;
    assert!(
        text.starts_with("nama_toko,status,pemilik,radius_m,dibuat"),
        "{text}"
    );
    assert!(text.contains("Toko Uji"));
    // rentang tanggal
    let (_, text, _) = raw_call(
        &r,
        Some(&ops),
        true,
        "GET",
        "/admin/reports/orders.csv?from=2020-01-01T00:00:00Z&to=2020-01-02T00:00:00Z",
        None,
    )
    .await;
    assert_eq!(text.trim_end().lines().count(), 1, "hanya header");
    for bad in [
        "from=bukan",
        "from=2026-01-01T00:00:00Z&to=2025-01-01T00:00:00Z",
        "from=2020-01-01T00:00:00Z&to=2026-01-01T00:00:00Z",
    ] {
        let (st, _, v) = raw_call(
            &r,
            Some(&ops),
            true,
            "GET",
            &format!("/admin/reports/orders.csv?{bad}"),
            None,
        )
        .await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            "{bad}"
        );
    }
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'REPORT_EXPORT'"
        )
        .await,
        4
    );
    let sa = admin(&r, &pool, "SUPER_ADMIN").await;
    assert_eq!(
        raw_call(
            &r,
            Some(&sa),
            true,
            "GET",
            "/admin/reports/orders.csv",
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    // M03
    for role in ["DISPUTE_MEDIATOR", "SUPPORT_VIEWER"] {
        let a = admin(&r, &pool, role).await;
        for f in ["orders", "stores", "cancellations"] {
            let (st, text, v) = raw_call(
                &r,
                Some(&a),
                true,
                "GET",
                &format!("/admin/reports/{f}.csv"),
                None,
            )
            .await;
            assert_eq!(
                (st, code(&v)),
                (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
                "{role} {f}"
            );
            assert!(!text.contains("kode_pesanan"));
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn me_exposes_admin_role_only_for_admin_sessions(pool: PgPool) {
    let r = rig(&pool).await;
    for role in ["SUPER_ADMIN", "SUPPORT_VIEWER"] {
        let a = admin(&r, &pool, role).await;
        let (st, v) = call(&r, &a, "GET", "/me", None).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(v["data"]["admin_role"], role);
    }
}
