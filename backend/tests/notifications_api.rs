//! notifications-worker 3.x, 4.x, 5.x: token perangkat, Web Push, preferensi, webhook WhatsApp,
//! deep link, dan log/template admin lewat router sungguhan (tanpa soket).

mod common;
#[path = "../crates/integrations/tests/support.rs"]
mod support;

use api::config::{Config, NotifySettings};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{
    order_id, seed_order_with_items, seed_parties, seed_seller_channels, BUYER, SELLER,
    SELLER_DEVICE,
};
use hmac::{Hmac, KeyInit, Mac};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use services::tokens::{hash_refresh_token, Audience};
use sha2::Sha256;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const SECRET: &str = "wa-app-secret";
const VERIFY: &str = "verify-me";

struct App {
    router: axum::Router,
    state: api::state::AppState,
}

fn build(pool: &PgPool, wa_base: Option<String>) -> App {
    let config = Config {
        database_url: String::new(),
        redis_url: None,
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        password_pepper: "p".into(),
        trust_proxy: false,
        cors_allowed_origins: vec![],
        metrics_basic_auth: Some("m:m".into()),
        enable_test_routes: false,
        tos_url: "https://example.test/tos".into(),
        auth: api::config::AuthSettings::insecure_for_tests(),
        notify: NotifySettings {
            wa_app_secret: Some(SECRET.into()),
            wa_verify_token: Some(VERIFY.into()),
            wa: wa_base.map(|base_url| integrations::whatsapp::WaConfig {
                base_url,
                phone_number_id: "PNID".into(),
                access_token: "t".into(),
            }),
            wa_admin_test_phone: Some("+6281299990000".into()),
            ..NotifySettings::default()
        },
    };
    let state = api::state::Inner::new(config, pool.clone(), None);
    App {
        router: api::app::router(state.clone()),
        state,
    }
}

async fn send(app: &App, req: Request<Body>) -> (StatusCode, Value, String) {
    let res = app.router.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let text =
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    (
        status,
        serde_json::from_str(&text).unwrap_or_default(),
        text,
    )
}

fn sign(body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(SECRET.as_bytes()).unwrap();
    mac.update(body.as_bytes());
    let hex: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256={hex}")
}

async fn webhook(app: &App, body: &Value, signature: Option<String>) -> StatusCode {
    let raw = body.to_string();
    let mut req = Request::post("/webhooks/whatsapp").header("content-type", "application/json");
    if let Some(s) = signature.or_else(|| Some(sign(&raw))) {
        req = req.header("x-hub-signature-256", s);
    }
    send(app, req.body(Body::from(raw)).unwrap()).await.0
}

/// Token penjual untuk `SELLER` dari `seed_parties`/`seed_seller_channels` plus sesi hidup.
async fn seller_token(app: &App, pool: &PgPool) -> String {
    let tokens = services::tokens::TokenService::from_spec(
        &app.state.config.auth.jwt_signing_keys,
        &app.state.config.auth.jwt_current_kid,
        &app.state.config.auth.jwt_issuer,
    )
    .unwrap();
    let now = chrono::Utc::now().timestamp();
    let (token, _) = tokens
        .issue(
            now,
            SELLER.parse().unwrap(),
            Audience::Seller,
            "SELLER",
            "com.daridanke.seller",
            SELLER_DEVICE.parse().unwrap(),
        )
        .unwrap();
    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) \
         VALUES (gen_random_uuid(), $1::uuid, $2::uuid, gen_random_uuid(), $3, 'daridanke-seller', now() + interval '1 day')",
    )
    .bind(SELLER)
    .bind(SELLER_DEVICE)
    .bind(hash_refresh_token(&Uuid::new_v4().to_string()))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("UPDATE users SET status = 'ACTIVE'")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("UPDATE devices SET session_valid_after = now() - interval '1 hour'")
        .execute(pool)
        .await
        .unwrap();
    token
}

fn seller_req(method: &str, path: &str, token: &str, body: Option<Value>) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header("x-app-id", "com.daridanke.seller")
        .header("x-app-version", "1.0.0")
        .header("content-type", "application/json")
        .body(Body::from(body.map(|b| b.to_string()).unwrap_or_default()))
        .unwrap()
}

struct Admin {
    token: String,
    csrf: String,
}

async fn admin(app: &App, pool: &PgPool, role: &str) -> Admin {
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
        .bind(device)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    let raw = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) \
         VALUES (gen_random_uuid(), $1, $2, gen_random_uuid(), $3, 'daridanke-admin-web', now() + interval '1 day')",
    )
    .bind(id)
    .bind(device)
    .bind(hash_refresh_token(&raw))
    .execute(pool)
    .await
    .unwrap();
    let ctx = app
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
        .body(Body::from(body.map(|b| b.to_string()).unwrap_or_default()))
        .unwrap()
}

async fn seed(pool: &PgPool) {
    seed_parties(pool).await;
    seed_seller_channels(pool).await;
    seed_order_with_items(pool, 1, "PENDING_SELLER", 1).await;
}

// ---------------- webhook ----------------

#[sqlx::test(migrations = "../../migrations")]
async fn n02_webhook_get_verifies_token(pool: PgPool) {
    let app = build(&pool, None);
    let get = |t: &str| {
        Request::get(format!(
            "/webhooks/whatsapp?hub.mode=subscribe&hub.verify_token={t}&hub.challenge=abc123"
        ))
        .body(Body::empty())
        .unwrap()
    };
    let (s, _, text) = send(&app, get(VERIFY)).await;
    assert_eq!((s, text.as_str()), (StatusCode::OK, "abc123"));
    let (s, body, text) = send(&app, get("salah")).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "FORBIDDEN_ROLE");
    assert_eq!(body["error"]["message"], "Verifikasi webhook gagal.");
    assert!(!text.contains("abc123"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn n01_e01_signature_required_and_delivered_status_is_idempotent(pool: PgPool) {
    seed(&pool).await;
    sqlx::query("INSERT INTO notification_outbox (id, channel, to_address, template, params, status, provider_message_id, sent_at) VALUES (gen_random_uuid(),'WHATSAPP','+6281200000002','order_baru_penjual','{}','SENT','wamid.X',now())")
        .execute(&pool)
        .await
        .unwrap();
    let app = build(&pool, None);
    let payload = json!({"entry":[{"changes":[{"value":{"statuses":[{"id":"wamid.X","status":"delivered"}]}}]}]});

    // tanpa/dengan tanda tangan salah -> 401 dan tidak ada perubahan
    for sig in [Some("sha256=00".to_owned()), Some("salah".to_owned())] {
        assert_eq!(webhook(&app, &payload, sig).await, StatusCode::UNAUTHORIZED);
    }
    let raw = payload.to_string();
    let (s, body, _) = send(
        &app,
        Request::post("/webhooks/whatsapp")
            .body(Body::from(raw))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["message"], "Tanda tangan tidak valid.");
    let st: String = sqlx::query_scalar("SELECT status::text FROM notification_outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(st, "SENT");

    assert_eq!(webhook(&app, &payload, None).await, StatusCode::OK);
    let wait = async {
        loop {
            let (st, at): (String, Option<chrono::DateTime<chrono::Utc>>) =
                sqlx::query_as("SELECT status::text, delivered_at FROM notification_outbox")
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            if st == "DELIVERED" {
                return at.unwrap();
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    let first = tokio::time::timeout(std::time::Duration::from_secs(3), wait)
        .await
        .expect("status DELIVERED");

    // replay: 200 lagi, delivered_at tidak berubah
    assert_eq!(webhook(&app, &payload, None).await, StatusCode::OK);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let again: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT delivered_at FROM notification_outbox")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(first, again);
}

#[sqlx::test(migrations = "../../migrations")]
async fn e04_n04_m02_stop_opts_out_and_text_never_runs_business_actions(pool: PgPool) {
    seed(&pool).await;
    let wa = support::spawn(|_| (200, r#"{"messages":[{"id":"wamid.H"}]}"#.into())).await;
    let app = build(&pool, Some(wa.base.clone()));
    let msg = |text: &str| json!({"entry":[{"changes":[{"value":{"messages":[{"from":"6281200000002","text":{"body":text}}]}}]}]});

    for text in ["1", "ACCEPT DDK-20261203-0001", "Terima"] {
        assert_eq!(webhook(&app, &msg(text), None).await, StatusCode::OK);
    }
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    let st: String = sqlx::query_scalar("SELECT status::text FROM orders")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(st, "PENDING_SELLER", "teks pesan tidak mengubah status");
    let reqs = wa.requests.lock().unwrap().clone();
    assert_eq!(reqs.len(), 3, "satu balasan bantuan per pesan");
    assert!(String::from_utf8_lossy(&reqs[0].body).contains("Buka aplikasi untuk menindaklanjuti"));

    assert_eq!(webhook(&app, &msg("stop"), None).await, StatusCode::OK);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let opted: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM wa_opt_outs WHERE phone_hash = sha256(convert_to('+6281200000002','UTF8')))")
        .fetch_one(&pool).await.unwrap();
    assert!(opted);
    assert_eq!(wa.requests.lock().unwrap().len(), 3, "STOP tidak dibalas");
}

// ---------------- seller / buyer ----------------

#[sqlx::test(migrations = "../../migrations")]
async fn n03_fcm_token_validation_and_storage(pool: PgPool) {
    seed(&pool).await;
    let app = build(&pool, None);
    let t = seller_token(&app, &pool).await;

    let (s, body, _) = send(
        &app,
        seller_req(
            "PUT",
            "/seller/devices/fcm",
            &t,
            Some(json!({"fcm_token": ""})),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    assert_eq!(body["error"]["message"], "Token FCM tidak valid.");
    let old: String = sqlx::query_scalar("SELECT fcm_token FROM devices WHERE id=$1::uuid")
        .bind(SELLER_DEVICE)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(old, common::SELLER_FCM, "token lama tidak berubah");

    let (s, _, _) = send(
        &app,
        seller_req(
            "PUT",
            "/seller/devices/fcm",
            &t,
            Some(json!({"fcm_token": "tok-baru-1"})),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let now: String = sqlx::query_scalar("SELECT fcm_token FROM devices WHERE id=$1::uuid")
        .bind(SELLER_DEVICE)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(now, "tok-baru-1");

    // pembeli tidak boleh memakai rute penjual
    let (s, body, _) = send(
        &app,
        seller_req(
            "PUT",
            "/buyer/devices/fcm",
            &t,
            Some(json!({"fcm_token": "x"})),
        ),
    )
    .await;
    assert_eq!(
        (s, body["error"]["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("AUDIENCE_MISMATCH"))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn web_push_subscription_is_stored_and_https_only(pool: PgPool) {
    seed(&pool).await;
    let app = build(&pool, None);
    let t = seller_token(&app, &pool).await;
    let sub = |ep: &str| json!({"endpoint": ep, "keys": {"p256dh": "BKey", "auth": "aKey"}});
    let (s, _, _) = send(
        &app,
        seller_req(
            "POST",
            "/seller/web-push/subscribe",
            &t,
            Some(sub("http://insecure.test/x")),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // host HTTPS di luar push service resmi ditolak (anti-SSRF)
    let (s, _, _) = send(
        &app,
        seller_req(
            "POST",
            "/seller/web-push/subscribe",
            &t,
            Some(sub("https://push.example.test/sub/new")),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    for _ in 0..2 {
        let (s, _, _) = send(
            &app,
            seller_req(
                "POST",
                "/seller/web-push/subscribe",
                &t,
                Some(sub("https://fcm.googleapis.com/fcm/send/new")),
            ),
        )
        .await;
        assert_eq!(s, StatusCode::NO_CONTENT);
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM web_push_subscriptions WHERE endpoint='https://fcm.googleapis.com/fcm/send/new'")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(n, 1, "upsert, bukan duplikat");
}

#[sqlx::test(migrations = "../../migrations")]
async fn m05_deep_link_resolves_only_own_store_orders(pool: PgPool) {
    seed(&pool).await;
    let app = build(&pool, None);
    let t = seller_token(&app, &pool).await;
    let (s, body, _) = send(
        &app,
        seller_req("GET", "/seller/orders/resolve/s0000001", &t, None),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(body["data"]["order_id"], order_id(1));
    // `?token=` diabaikan
    let (s, _, _) = send(
        &app,
        seller_req("GET", "/seller/orders/resolve/s0000001?token=abc", &t, None),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    // toko lain: pindahkan kepemilikan toko, lalu penjual ini mengakses tautan itu
    sqlx::query("UPDATE stores SET owner_id=$1::uuid")
        .bind(BUYER)
        .execute(&pool)
        .await
        .unwrap();
    let (s, body, _) = send(
        &app,
        seller_req("GET", "/seller/orders/resolve/s0000001", &t, None),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["message"], "Pesanan tidak ditemukan.");
    let (s, _, _) = send(
        &app,
        seller_req("GET", "/seller/orders/resolve/tidak-ada", &t, None),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

// ---------------- admin ----------------

async fn failed_row(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO notification_outbox (id, channel, to_address, order_id, template, params, status, attempts, error_code, error_detail) \
                 VALUES ($1,'WHATSAPP','+6281234567890',$2::uuid,'order_baru_penjual','{}','FAILED',8,'HTTP_500','boom')")
        .bind(id).bind(order_id(1)).execute(pool).await.unwrap();
    id
}

#[sqlx::test(migrations = "../../migrations")]
async fn admin_log_masks_addresses_filters_and_paginates(pool: PgPool) {
    seed(&pool).await;
    let app = build(&pool, None);
    let ops = admin(&app, &pool, "OPS_ADMIN").await;
    let id = failed_row(&pool).await;
    let mut conn = pool.acquire().await.unwrap();
    db::order_notify::order_created(
        &mut conn,
        order_id(1).parse().unwrap(),
        "https://app.daridanke.id",
    )
    .await
    .unwrap();
    drop(conn);

    let (s, body, text) = send(
        &app,
        admin_req("GET", "/admin/notifications?status=FAILED", &ops, None),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{text}");
    let items = body["data"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["id"], id.to_string());
    assert_eq!(items[0]["order_code"], "DDK-20261203-0001");
    assert_eq!(items[0]["to_address"], "+6281****890");
    assert!(!text.contains("+6281234567890"));

    // paginasi: 4 baris, halaman 3 + kursor
    let (_, p1, _) = send(
        &app,
        admin_req("GET", "/admin/notifications?limit=3", &ops, None),
    )
    .await;
    assert_eq!(p1["data"].as_array().unwrap().len(), 3);
    let cur = p1["meta"]["next_cursor"]
        .as_str()
        .expect("kursor")
        .to_owned();
    let (_, p2, _) = send(
        &app,
        admin_req(
            "GET",
            &format!("/admin/notifications?limit=3&cursor={cur}"),
            &ops,
            None,
        ),
    )
    .await;
    assert_eq!(p2["data"].as_array().unwrap().len(), 1);
    assert!(p2["meta"]["next_cursor"].is_null());

    let (s, _, _) = send(
        &app,
        admin_req("GET", "/admin/notifications?channel=PIGEON", &ops, None),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let (s, h, _) = send(
        &app,
        admin_req("GET", "/admin/notifications/health", &ops, None),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h["data"]["failed_count"], 1);
    assert_eq!(h["data"]["queue_depth"], 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn admin_retry_requires_role_state_and_writes_audit(pool: PgPool) {
    seed(&pool).await;
    let app = build(&pool, None);
    let id = failed_row(&pool).await;
    let path = format!("/admin/notifications/{id}/retry");

    let viewer = admin(&app, &pool, "SUPPORT_VIEWER").await;
    let (s, body, _) = send(&app, admin_req("POST", &path, &viewer, None)).await;
    assert_eq!(
        (s, body["error"]["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("FORBIDDEN_ROLE"))
    );
    let st: String = sqlx::query_scalar("SELECT status::text FROM notification_outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(st, "FAILED");

    let ops = admin(&app, &pool, "OPS_ADMIN").await;
    let (s, body, _) = send(&app, admin_req("POST", &path, &ops, None)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(body["data"]["status"], "QUEUED");
    let (st, attempts): (String, i32) =
        sqlx::query_as("SELECT status::text, attempts FROM notification_outbox")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((st.as_str(), attempts), ("QUEUED", 0));
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM admin_audit_logs WHERE action='NOTIFICATION_RETRY' AND target_id=$1",
    )
    .bind(id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);

    // sudah QUEUED -> 409; id acak -> 404; tanpa CSRF -> 403
    let (s, _, _) = send(&app, admin_req("POST", &path, &ops, None)).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, _, _) = send(
        &app,
        admin_req(
            "POST",
            &format!("/admin/notifications/{}/retry", Uuid::new_v4()),
            &ops,
            None,
        ),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let mut no_csrf = admin_req("POST", &path, &ops, None);
    no_csrf.headers_mut().remove("x-csrf-token");
    let (s, body, _) = send(&app, no_csrf).await;
    assert_eq!(
        (s, body["error"]["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("CSRF_INVALID"))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn admin_templates_validate_variables_audit_and_test_send(pool: PgPool) {
    let wa = support::spawn(|_| (200, r#"{"messages":[{"id":"wamid.T"}]}"#.into())).await;
    let app = build(&pool, Some(wa.base.clone()));
    let ops = admin(&app, &pool, "OPS_ADMIN").await;
    let viewer = admin(&app, &pool, "SUPPORT_VIEWER").await;

    let (s, body, _) = send(&app, admin_req("GET", "/admin/wa-templates", &viewer, None)).await;
    assert_eq!(s, StatusCode::OK);
    assert!(body["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "order_baru_penjual"));

    let put = |a: &Admin, body: Value| {
        admin_req(
            "PUT",
            "/admin/wa-templates/pengingat_pesanan",
            a,
            Some(body),
        )
    };
    let good = json!({"body_preview": "Pesanan {{1}} menunggu {{2}} menit lagi.", "variables": [{"name":"kode_pesanan","example":"DDK-1"},{"name":"sisa_menit","example":"3"}], "is_active": true});
    let (s, _, _) = send(&app, put(&viewer, good.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    let bad = json!({"body_preview": "Pesanan {{1}} dan {{3}}.", "variables": [{"name":"kode_pesanan","example":"DDK-1"}], "is_active": true});
    let (s, body, _) = send(&app, put(&ops, bad)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["message"], "Variabel template tidak sesuai.");

    let (s, body, _) = send(&app, put(&ops, good)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        body["data"]["body_preview"],
        "Pesanan {{1}} menunggu {{2}} menit lagi."
    );
    let audit: i64 = sqlx::query_scalar("SELECT count(*) FROM admin_audit_logs WHERE action='WA_TEMPLATE_UPDATE' AND target_id='pengingat_pesanan' AND before IS NOT NULL AND after IS NOT NULL")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(audit, 1);

    let (s, body, _) = send(
        &app,
        admin_req(
            "POST",
            "/admin/wa-templates/pengingat_pesanan/test",
            &ops,
            None,
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(body["data"]["message"], "Terkirim ke nomor admin");
    let sent = String::from_utf8_lossy(&wa.requests.lock().unwrap()[0].body).to_string();
    assert!(sent.contains("pengingat_pesanan") && sent.contains("6281299990000"));
    let (s, _, _) = send(
        &app,
        admin_req("POST", "/admin/wa-templates/tidak_ada/test", &ops, None),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn metrics_endpoint_includes_worker_metrics(pool: PgPool) {
    let app = build(&pool, None);
    use base64::Engine;
    let auth = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode("m:m")
    );
    let (s, _, text) = send(
        &app,
        Request::get("/metrics")
            .header("authorization", auth)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    for n in [
        "job_lag_seconds",
        "job_failed_total",
        "outbox_queue_depth",
        "wa_failure_ratio",
    ] {
        assert!(text.contains(n), "{n}");
    }
}

// ---------------- matriks RBAC/IDOR (5.4) ----------------

#[sqlx::test(migrations = "../../migrations")]
async fn rbac_matrix_for_notification_endpoints(pool: PgPool) {
    seed(&pool).await;
    let app = build(&pool, None);
    let id = failed_row(&pool).await;
    let seller = seller_token(&app, &pool).await;

    // tanpa kredensial -> 401 di semua rute admin; token penjual di rute admin -> 403 AUDIENCE_MISMATCH
    // (perilaku auth-rbac-isolation; spec menyebut FORBIDDEN_ROLE, dicatat sebagai deviasi di design.md)
    let admin_routes = [
        ("GET", "/admin/notifications".to_owned()),
        ("GET", "/admin/notifications/health".to_owned()),
        ("POST", format!("/admin/notifications/{id}/retry")),
        ("GET", "/admin/wa-templates".to_owned()),
        ("PUT", "/admin/wa-templates/pengingat_pesanan".to_owned()),
        (
            "POST",
            "/admin/wa-templates/pengingat_pesanan/test".to_owned(),
        ),
    ];
    for (m, p) in &admin_routes {
        let anon = Request::builder()
            .method(*m)
            .uri(format!("/api/v1{p}"))
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            send(&app, anon).await.0,
            StatusCode::UNAUTHORIZED,
            "{m} {p}"
        );
        let (s, body, _) = send(&app, seller_req(m, p, &seller, Some(json!({})))).await;
        assert_eq!(
            (s, body["error"]["code"].as_str()),
            (StatusCode::FORBIDDEN, Some("AUDIENCE_MISMATCH")),
            "{m} {p}"
        );
    }

    // peran admin: retry hanya Ops/Super; template hanya Ops/Super; baca untuk semua
    for (role, retry, template_write) in [
        ("SUPER_ADMIN", true, true),
        ("OPS_ADMIN", true, true),
        ("DISPUTE_MEDIATOR", false, false),
        ("SUPPORT_VIEWER", false, false),
    ] {
        let a = admin(&app, &pool, role).await;
        assert_eq!(
            send(&app, admin_req("GET", "/admin/notifications", &a, None))
                .await
                .0,
            StatusCode::OK,
            "{role}"
        );
        let r = send(
            &app,
            admin_req(
                "POST",
                &format!("/admin/notifications/{id}/retry"),
                &a,
                None,
            ),
        )
        .await
        .0;
        // setelah retry pertama baris menjadi QUEUED, jadi peran berizin berikutnya mendapat 409 (bukan 403)
        assert_eq!(r != StatusCode::FORBIDDEN, retry, "retry {role}: {r}");
        let w = send(
            &app,
            admin_req(
                "PUT",
                "/admin/wa-templates/pengingat_pesanan",
                &a,
                Some(json!({"body_preview":"x","variables":[],"is_active":true})),
            ),
        )
        .await
        .0;
        assert_eq!(
            w != StatusCode::FORBIDDEN,
            template_write,
            "template {role}: {w}"
        );
    }
}
