//! hardening-release E09 (NFR-05): /metrics memuat order per status, histogram latensi, error, antrean outbox,
//! job lag, rasio gagal WA, dan sengketa lewat SLA.

#[path = "common/privacy_rig.rs"]
mod rig;

use axum::body::Body;
use axum::http::{header, Request};
use http_body_util::BodyExt;
use rig::*;
use sqlx::PgPool;
use tower::ServiceExt;

async fn scrape(pool: &PgPool) -> (Rig, String) {
    let mut config = rig(pool).await.state.config.clone();
    config.metrics_basic_auth = Some("metrics:rahasia-uji".into());
    let state = api::state::Inner::new(config, pool.clone(), None);
    let router = api::app::router(state.clone());
    let auth = format!("Basic {}", base64_encode("metrics:rahasia-uji"));
    // satu permintaan biasa agar histogram latensi berisi
    let _ = router
        .clone()
        .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let res = router
        .clone()
        .oneshot(
            Request::get("/metrics")
                .header(header::AUTHORIZATION, auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        Rig { router, state },
        String::from_utf8(bytes.to_vec()).unwrap(),
    )
}

fn base64_encode(s: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(s)
}

#[sqlx::test(migrations = "../../migrations")]
async fn metrics_expose_required_series(pool: PgPool) {
    let r = rig(&pool).await;
    let buyer = buyer(&r, &pool).await;
    let (store, _) = new_store(&r, &pool).await;
    new_order(&pool, buyer.id, store, "PENDING_SELLER").await;
    new_order(&pool, buyer.id, store, "PENDING_SELLER").await;
    new_order(&pool, buyer.id, store, "ACCEPTED").await;

    let (_, body) = scrape(&pool).await;
    for series in [
        "http_requests_total",
        "http_responses_total{class=\"5xx\"}",
        "http_request_duration_seconds_bucket{le=\"0.2\"}",
        "http_request_duration_seconds_bucket{le=\"+Inf\"}",
        "http_request_duration_seconds_count",
        "orders_by_status{status=\"PENDING_SELLER\"} 2",
        "orders_by_status{status=\"ACCEPTED\"} 1",
        "orders_by_status{status=\"COMPLETED\"} 0",
        "outbox_queue_depth",
        "job_lag_seconds",
        "wa_failure_ratio",
        "disputes_sla_overdue 0",
    ] {
        assert!(body.contains(series), "seri hilang: {series}\n{body}");
    }
}
