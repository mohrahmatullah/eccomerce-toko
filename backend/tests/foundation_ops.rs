//! platform-foundation-C08 (kasus DB mati): /readyz 503 dan /healthz tetap 200.
//! Router dipanggil langsung (tanpa soket); pool menunjuk ke port yang tidak melayani.

use api::config::Config;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

fn config() -> Config {
    Config {
        database_url: "postgres://x:x@127.0.0.1:1/x".into(),
        redis_url: None,
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        password_pepper: "p".into(),
        trust_proxy: false,
        cors_allowed_origins: vec![],
        metrics_basic_auth: None,
        enable_test_routes: false,
        tos_url: "https://example.test/tos".into(),
        auth: api::config::AuthSettings::insecure_for_tests(),
        notify: api::config::NotifySettings::default(),
    }
}

async fn get(path: &str) -> (StatusCode, serde_json::Value) {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(500))
        .connect_lazy("postgres://x:x@127.0.0.1:1/x")
        .unwrap();
    let app = api::app::router(api::state::Inner::new(config(), pool, None));
    let res = app
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

#[tokio::test]
async fn c08_db_down_readyz_503_but_healthz_200() {
    let (s, _) = get("/healthz").await;
    assert_eq!(s, StatusCode::OK);
    let (s, body) = get("/readyz").await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "SERVICE_UNAVAILABLE");
}

/// /metrics tanpa kredensial terkonfigurasi tidak pernah terbuka (M03).
#[tokio::test]
async fn m03_metrics_closed_when_no_credentials_configured() {
    let (s, body) = get("/metrics").await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");
}

/// Rute uji tidak terpasang saat ENABLE_TEST_ROUTES=false (produksi) dan terpasang saat true.
#[sqlx::test(migrations = "../../migrations")]
async fn test_routes_only_exist_when_enabled(pool: sqlx::PgPool) {
    for (enabled, expected) in [(false, StatusCode::NOT_FOUND), (true, StatusCode::OK)] {
        let mut cfg = config();
        cfg.enable_test_routes = enabled;
        let app = api::app::router(api::state::Inner::new(cfg, pool.clone(), None));
        let res = app
            .oneshot(
                Request::get("/api/v1/_test/items")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), expected, "enable_test_routes={enabled}");
    }
}
