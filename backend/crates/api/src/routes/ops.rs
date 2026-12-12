//! Endpoint operasional: /healthz, /readyz, /metrics (Basic Auth), /openapi.json.

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::openapi::ApiDoc;
use crate::state::AppState;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use dto::{Envelope, Readiness};
use serde_json::json;
use std::sync::atomic::Ordering;
use subtle::ConstantTimeEq;
use utoipa::OpenApi;

/// Jumlah migrasi yang dibawa binary (head).
pub fn embedded_migrations() -> i64 {
    sqlx::migrate!("../../migrations").iter().count() as i64
}

#[utoipa::path(get, path = "/healthz", tag = "ops", responses((status = 200, description = "Proses hidup")))]
pub async fn healthz() -> impl IntoResponse {
    ok(json!({ "status": "ok" }))
}

#[utoipa::path(
    get, path = "/readyz", tag = "ops",
    responses(
        (status = 200, description = "Siap melayani", body = Envelope<Readiness>),
        (status = 503, description = "DB tidak terjangkau atau migrasi belum head", body = dto::ApiError)
    )
)]
pub async fn readyz(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let not_ready = |why: &str| {
        tracing::warn!(why, "readyz gagal");
        AppError::new(ErrorKind::SERVICE_UNAVAILABLE)
    };
    db::public::ping(&state.pool)
        .await
        .map_err(|e| not_ready(&e.to_string()))?;
    let applied = db::public::applied_migrations(&state.pool)
        .await
        .map_err(|e| not_ready(&e.to_string()))?;
    if applied != embedded_migrations() {
        return Err(not_ready("migrasi belum head"));
    }
    Ok(ok(Readiness {
        database: "ok".into(),
        migrations: "ok".into(),
    }))
}

fn basic_auth_ok(headers: &HeaderMap, expected: &str) -> bool {
    let Some(raw) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "))
    else {
        return false;
    };
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(raw.trim()) else {
        return false;
    };
    decoded.ct_eq(expected.as_bytes()).into()
}

#[utoipa::path(
    get, path = "/metrics", tag = "ops",
    responses((status = 200, description = "Teks Prometheus", content_type = "text/plain"),
              (status = 401, description = "Tanpa Basic Auth", body = dto::ApiError))
)]
pub async fn metrics(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    match &state.config.metrics_basic_auth {
        Some(expected) if basic_auth_ok(&headers, expected) => {}
        // tanpa kredensial terkonfigurasi, /metrics tidak pernah terbuka
        _ => return Err(AppError::unauthenticated()),
    }
    let m = &state.metrics;
    let worker_metrics = worker::metrics::snapshot(&state.pool)
        .await
        .map(|s| s.render())
        .unwrap_or_default();
    let mut body = format!(
        "# TYPE http_requests_total counter\nhttp_requests_total {}\n\
         # TYPE http_responses_total counter\nhttp_responses_total{{class=\"4xx\"}} {}\nhttp_responses_total{{class=\"5xx\"}} {}\n\
         # TYPE rate_limited_total counter\nrate_limited_total {}\n\
         # TYPE disc_cache_hit_total counter\ndisc_cache_hit_total {}\n\
         # TYPE disc_cache_miss_total counter\ndisc_cache_miss_total {}\n",
        m.requests_total.load(Ordering::Relaxed),
        m.responses_4xx.load(Ordering::Relaxed),
        m.responses_5xx.load(Ordering::Relaxed),
        m.rate_limited.load(Ordering::Relaxed),
        m.disc_cache_hit.load(Ordering::Relaxed),
        m.disc_cache_miss.load(Ordering::Relaxed),
    );
    body.push_str(&m.render_latency());
    body.push_str(&worker_metrics);
    body.push_str(&business_metrics(&state.pool).await);
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; version=0.0.4")],
        body,
    )
        .into_response())
}

/// Gauge bisnis dari DB: order per status (13 status, nol bila kosong) dan sengketa terbuka yang lewat SLA admin.
/// Galat DB tidak menggagalkan scrape; seri bisnis dilewati.
async fn business_metrics(pool: &sqlx::PgPool) -> String {
    let mut out = String::new();
    let rows: Result<Vec<(String, i64)>, _> = sqlx::query_as(
        "SELECT s.status::text, count(o.id) FROM unnest(enum_range(NULL::order_status)) AS s(status) \
         LEFT JOIN orders o ON o.status = s.status GROUP BY s.status ORDER BY s.status::text",
    )
    .fetch_all(pool)
    .await;
    if let Ok(rows) = rows {
        out.push_str("# TYPE orders_by_status gauge\n");
        for (status, n) in rows {
            out.push_str(&format!("orders_by_status{{status=\"{status}\"}} {n}\n"));
        }
    }
    let overdue: Result<i64, _> = sqlx::query_scalar(
        "SELECT count(*) FROM disputes WHERE status IN ('OPEN','SELLER_RESPONDED','UNDER_REVIEW') \
         AND admin_sla_at IS NOT NULL AND admin_sla_at < now()",
    )
    .fetch_one(pool)
    .await;
    if let Ok(n) = overdue {
        out.push_str(&format!(
            "# TYPE disputes_sla_overdue gauge\ndisputes_sla_overdue {n}\n"
        ));
    }
    out
}

#[utoipa::path(get, path = "/openapi.json", tag = "ops", responses((status = 200, description = "Kontrak OpenAPI")))]
pub async fn openapi() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/json")],
        ApiDoc::openapi().to_pretty_json().unwrap_or_default(),
    )
}
