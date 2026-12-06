//! notifications-worker 2.7: hook jam E2E hanya ada saat `E2E_TEST_HOOKS=1`; selain itu 404.

use api::config::{Config, NotifySettings};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use domain::clock::{Clock, OffsetClock};
use tower::ServiceExt;

fn config(hooks: bool) -> Config {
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
        notify: NotifySettings {
            e2e_test_hooks: hooks,
            ..NotifySettings::default()
        },
    }
}

async fn advance(pool: &sqlx::PgPool, hooks: bool, body: &str) -> StatusCode {
    let app = api::app::router(api::state::Inner::new(config(hooks), pool.clone(), None));
    app.oneshot(
        Request::post("/__test__/clock/advance")
            .header("content-type", "application/json")
            .body(Body::from(body.to_owned()))
            .unwrap(),
    )
    .await
    .unwrap()
    .status()
}

#[sqlx::test(migrations = "../../migrations")]
async fn hook_is_404_without_flag_and_moves_the_clock_with_it(pool: sqlx::PgPool) {
    assert_eq!(
        advance(&pool, false, r#"{"seconds":300}"#).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        OffsetClock::offset_secs(),
        0,
        "tanpa flag jam tidak bergeser"
    );

    let before = OffsetClock.now();
    assert_eq!(
        advance(&pool, true, r#"{"seconds":300}"#).await,
        StatusCode::OK
    );
    assert_eq!(OffsetClock::offset_secs(), 300);
    assert!((OffsetClock.now() - before).num_seconds() >= 299);

    // Negatif (M04): jam mundur lalu dipulihkan; offset kembali ke 300.
    assert_eq!(
        advance(&pool, true, r#"{"seconds":-120}"#).await,
        StatusCode::OK
    );
    assert_eq!(OffsetClock::offset_secs(), 180);
    assert_eq!(
        advance(&pool, true, r#"{"seconds":120}"#).await,
        StatusCode::OK
    );
    assert_eq!(OffsetClock::offset_secs(), 300);
}
