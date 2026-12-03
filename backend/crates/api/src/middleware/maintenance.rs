//! `maintenance_mode=true` -> 503 MAINTENANCE + Retry-After, kecuali /healthz, /readyz, /public/config.

use crate::error::{AppError, ErrorKind};
use crate::state::AppState;
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Saran waktu tunggu klien selama pemeliharaan (detik).
const RETRY_AFTER_SECS: u64 = 60;

fn exempt(path: &str) -> bool {
    matches!(
        path,
        "/healthz" | "/readyz" | "/metrics" | "/openapi.json" | "/api/v1/public/config"
    )
}

pub async fn layer(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if !exempt(req.uri().path()) {
        match state.settings.get("maintenance_mode").await {
            Ok(v) if v.as_bool() == Some(true) => {
                return AppError::new(ErrorKind::MAINTENANCE)
                    .retry_after(RETRY_AFTER_SECS)
                    .into_response();
            }
            Ok(_) => {}
            Err(e) => return AppError::internal(e).into_response(),
        }
    }
    next.run(req).await
}
