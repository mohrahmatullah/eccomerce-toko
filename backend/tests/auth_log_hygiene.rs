//! auth-rbac-isolation-M06: registrasi, login, dan reset password tidak menulis password, OTP, token, atau NIK ke log.
//! Dua lapis: (1) alur nyata ditangkap pada level TRACE tanpa redaksi, lalu dipindai; (2) `api::redact` (jaring
//! pengaman di writer produksi) menyamarkan pola sensitif bila suatu hari ada yang lolos.

use api::config::Config;
use api::redact::{scrub, RedactingWriter};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use cache::redis::RedisCache;
use http_body_util::BodyExt;
use std::io::Write;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const PASSWORD: &str = "Rahasia-Uji-Log-77!";
const NEW_PASSWORD: &str = "Sandi-Baru-Uji-88?";
const OTP: &str = "739204";
const NIK: &str = "3171234567890001";

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);
impl Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Capture {
    type Writer = Capture;
    fn make_writer(&'a self) -> Capture {
        self.clone()
    }
}

fn config() -> Config {
    let mut auth = api::config::AuthSettings::insecure_for_tests();
    auth.otp_test_code = Some(OTP.into());
    Config {
        database_url: String::new(),
        redis_url: None,
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        password_pepper: "pepper-uji".into(),
        trust_proxy: true,
        cors_allowed_origins: vec![],
        metrics_basic_auth: None,
        enable_test_routes: false,
        tos_url: "https://example.test/tos".into(),
        auth,
        notify: api::config::NotifySettings::default(),
    }
}

async fn call(
    app: &axum::Router,
    method: &str,
    path: &str,
    device: &str,
    ip: &str,
    bearer: Option<&str>,
    body: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("content-type", "application/json")
        .header("x-app-id", "com.daridanke.buyer")
        .header("x-app-version", "1.0.0")
        .header("x-device-id", device)
        .header("x-forwarded-for", ip);
    if let Some(t) = bearer {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

/// Alur penuh pada satu IP/perangkat baru; mengembalikan token yang diterbitkan.
async fn run_flow(app: &axum::Router, phone: &str) -> Vec<String> {
    // Redis (db 5) bertahan antar-run: IP dan perangkat dibuat unik agar batas laju tidak terbawa.
    let n = uuid::Uuid::new_v4();
    let o = n.as_bytes();
    let ip = |k: u8| format!("10.{}.{}.{}", o[0], o[1], k.wrapping_add(o[2]));
    let (dev1, dev2, dev3) = (
        uuid::Uuid::new_v4().to_string(),
        uuid::Uuid::new_v4().to_string(),
        uuid::Uuid::new_v4().to_string(),
    );
    let (dev1, dev2, dev3) = (dev1.as_str(), dev2.as_str(), dev3.as_str());
    let (ip1, ip2, ip3) = (ip(1), ip(2), ip(3));
    let (ip1, ip2, ip3) = (ip1.as_str(), ip2.as_str(), ip3.as_str());
    let mut tokens = vec![];
    let (s, _) = call(
        app,
        "POST",
        "/auth/buyer/otp/request",
        dev1,
        ip1,
        None,
        serde_json::json!({"phone": phone, "purpose": "REGISTER"}),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, b) = call(app, "POST", "/auth/buyer/register", dev1, ip1, None,
        serde_json::json!({"phone": phone, "otp_code": OTP, "full_name": "Pembeli Log", "password": PASSWORD, "accept_tos": true})).await;
    assert_eq!(s, StatusCode::CREATED, "{b}");
    let access = b["data"]["access_token"].as_str().unwrap().to_owned();
    tokens.push(access.clone());
    tokens.push(b["data"]["refresh_token"].as_str().unwrap().to_owned());
    // panggilan ber-Authorization
    let (s, _) = call(
        app,
        "GET",
        "/me",
        dev1,
        ip1,
        Some(&access),
        serde_json::json!({}),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    // login salah, lalu login perangkat baru (202 -> 200)
    let (s, _) = call(
        app,
        "POST",
        "/auth/buyer/login",
        dev2,
        ip2,
        None,
        serde_json::json!({"phone": phone, "password": "salah-total-1"}),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = call(
        app,
        "POST",
        "/auth/buyer/login",
        dev2,
        ip2,
        None,
        serde_json::json!({"phone": phone, "password": PASSWORD}),
    )
    .await;
    assert_eq!(s, StatusCode::ACCEPTED);
    let (s, b) = call(
        app,
        "POST",
        "/auth/buyer/login",
        dev2,
        ip2,
        None,
        serde_json::json!({"phone": phone, "password": PASSWORD, "otp_code": OTP}),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    tokens.push(b["data"]["access_token"].as_str().unwrap().to_owned());
    tokens.push(b["data"]["refresh_token"].as_str().unwrap().to_owned());
    // reset password
    let (s, _) = call(
        app,
        "POST",
        "/auth/buyer/otp/request",
        dev3,
        ip3,
        None,
        serde_json::json!({"phone": phone, "purpose": "RESET_PASSWORD"}),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, b) = call(
        app,
        "POST",
        "/auth/buyer/password/reset",
        dev3,
        ip3,
        None,
        serde_json::json!({"phone": phone, "otp_code": OTP, "new_password": NEW_PASSWORD}),
    )
    .await;
    assert_eq!(s, StatusCode::NO_CONTENT, "{b}");
    tokens
}

#[sqlx::test(migrations = "../../migrations")]
async fn m06_register_login_reset_logs_hold_no_secrets(pool: sqlx::PgPool) {
    let redis = RedisCache::connect("redis://localhost:6379/5").await.ok();
    assert!(redis.is_some(), "Redis harus berjalan");
    let app = api::app::router(api::state::Inner::new(config(), pool, redis));
    let cap = Capture::default();
    let sub = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(cap.clone())
        .finish();
    let guard = tracing::subscriber::set_default(sub);
    let tokens = run_flow(
        &app,
        &format!("+62813{:08}", uuid::Uuid::new_v4().as_u128() % 100_000_000),
    )
    .await;
    drop(guard);

    let logs = String::from_utf8(cap.0.lock().unwrap().clone()).unwrap();
    assert!(
        !logs.is_empty(),
        "penangkap log tidak menerima apa pun (tes tidak bermakna)"
    );
    let mut secrets = vec![PASSWORD, NEW_PASSWORD, OTP, NIK, "salah-total-1"];
    secrets.extend(tokens.iter().map(String::as_str));
    for s in secrets {
        assert!(!logs.contains(s), "log memuat rahasia {s:?}:\n{logs}");
    }
    // potongan token (segmen payload JWT) pun tidak boleh muncul
    for t in &tokens {
        if let Some(mid) = t.split('.').nth(1) {
            assert!(!logs.contains(mid), "log memuat payload JWT");
        }
    }
}

#[test]
fn m06_scrub_masks_sensitive_patterns() {
    let jwt = "eyJhbGciOiJFZERTQSJ9.eyJzdWIiOiJ1MSJ9.c2lnbmF0dXJl"; // secret-scan:allow JWT palsu untuk uji penyamaran log
    let line = format!(
        r#"req Authorization: Bearer {jwt} body={{"password":"{PASSWORD}","new_password":"{NEW_PASSWORD}","otp_code":"{OTP}"}} refresh_token=abcDEF123 nik={NIK} ok=1"#
    );
    let out = scrub(&line);
    for s in [PASSWORD, NEW_PASSWORD, OTP, NIK, jwt, "abcDEF123"] {
        assert!(!out.contains(s), "masih ada {s:?} di: {out}");
    }
    assert!(out.contains("ok=1"), "teks biasa harus tetap utuh: {out}");
    assert_eq!(
        scrub("pesan biasa tanpa rahasia"),
        "pesan biasa tanpa rahasia"
    );
}

#[test]
fn m06_redacting_writer_scrubs_before_writing() {
    let cap = Capture::default();
    let mut w = RedactingWriter::new(cap.clone());
    writeln!(w, "login password={PASSWORD} token=xyz").unwrap();
    drop(w);
    let out = String::from_utf8(cap.0.lock().unwrap().clone()).unwrap();
    assert!(!out.contains(PASSWORD) && !out.contains("xyz"), "{out}");
    assert!(out.ends_with('\n'));
}
