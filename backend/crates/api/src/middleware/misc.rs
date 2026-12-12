//! Header keamanan, batas ukuran/waktu, rate limit IP default, dan penghitung metrik.

use crate::error::{AppError, ErrorKind};
use crate::state::AppState;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use cache::rate_limit::{policies, Decision};
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Timeout permintaan (FRD SEC-34).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// Batas body JSON 1 MB (FRD SEC-34).
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// HSTS, nosniff, Referrer-Policy, Permissions-Policy (geolocation hanya origin sendiri), CSP ketat.
pub async fn security_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    for (name, value) in [
        (
            "strict-transport-security",
            "max-age=63072000; includeSubDomains",
        ),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        (
            "permissions-policy",
            "geolocation=(self), camera=(), microphone=()",
        ),
        // API hanya menyajikan JSON: tidak ada sumber yang boleh dimuat. Nonce CSP milik aplikasi web.
        (
            "content-security-policy",
            "default-src 'none'; frame-ancestors 'none'",
        ),
        ("cache-control", "no-store"),
    ] {
        h.entry(header::HeaderName::from_static(name))
            .or_insert(HeaderValue::from_static(value));
    }
    res
}

/// Ubah 413 dari lapisan body-limit menjadi envelope `VALIDATION_ERROR BODY_TOO_LARGE`.
pub async fn body_too_large(req: Request, next: Next) -> Response {
    let res = next.run(req).await;
    if res.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return AppError::validation("body", "BODY_TOO_LARGE").into_response();
    }
    res
}

pub async fn timeout(req: Request, next: Next) -> Response {
    match tokio::time::timeout(REQUEST_TIMEOUT, next.run(req)).await {
        Ok(res) => res,
        Err(_) => AppError::new(ErrorKind::SERVICE_UNAVAILABLE).into_response(),
    }
}

pub async fn count_metrics(State(state): State<AppState>, req: Request, next: Next) -> Response {
    state.metrics.requests_total.fetch_add(1, Ordering::Relaxed);
    let started = std::time::Instant::now();
    let res = next.run(req).await;
    state.metrics.observe_latency(started.elapsed());
    let counter = match res.status().as_u16() {
        400..=499 => Some(&state.metrics.responses_4xx),
        500..=599 => Some(&state.metrics.responses_5xx),
        _ => None,
    };
    if let Some(c) = counter {
        c.fetch_add(1, Ordering::Relaxed);
    }
    res
}

/// IP klien: elemen TERAKHIR `X-Forwarded-For` bila `TRUST_PROXY` (proxy tepercaya menambahkan IP klien nyata
/// di ujung; elemen sebelumnya dikirim klien dan bisa dipalsukan), selain itu alamat soket.
pub fn client_ip(state: &AppState, req: &Request) -> String {
    ip_from(state, req.headers(), req.extensions())
}

pub fn ip_from(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    extensions: &axum::http::Extensions,
) -> String {
    if state.config.trust_proxy {
        if let Some(ip) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            return ip.to_owned();
        }
    }
    extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map_or_else(|| "unknown".into(), |c| c.0.ip().to_string())
}

fn is_ops(path: &str) -> bool {
    matches!(path, "/healthz" | "/readyz" | "/metrics")
}

/// Limit default per IP (300/mnt, §6.10) untuk semua rute selain operasional.
pub async fn ip_rate_limit(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if is_ops(req.uri().path()) {
        return next.run(req).await;
    }
    let ip = client_ip(&state, &req);
    let outcome = state.limiter.check(&policies::DEFAULT_IP, &ip).await;
    if let Decision::Limited { retry_after_secs } = outcome.decision {
        state.metrics.rate_limited.fetch_add(1, Ordering::Relaxed);
        return AppError::new(ErrorKind::RATE_LIMITED)
            .retry_after(retry_after_secs)
            .into_response();
    }
    next.run(req).await
}
