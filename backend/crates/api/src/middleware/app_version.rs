//! Versi minimum klien (FRD §6.1): `X-App-Version` < `min_app_version.<app>` -> 426.
//! Hanya untuk aplikasi mobile (`X-App-Id` buyer/seller); header hilang dianggap 0.0.0.

use crate::error::{AppError, ErrorKind};
use crate::state::AppState;
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// `major.minor.patch` (sufiks pra-rilis diabaikan); tidak valid -> None.
pub fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.');
    let p = (
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    );
    it.next().is_none().then_some(p)
}

fn setting_for(app_id: &str) -> Option<&'static str> {
    match app_id {
        "com.daridanke.buyer" => Some("min_app_version.buyer"),
        "com.daridanke.seller" => Some("min_app_version.seller"),
        _ => None,
    }
}

fn exempt(path: &str) -> bool {
    !path.starts_with("/api/v1/")
        || path.starts_with("/api/v1/public/")
        || path.starts_with("/api/v1/webhooks/")
}

pub async fn layer(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if !exempt(req.uri().path()) {
        let app = req.headers().get("x-app-id").and_then(|v| v.to_str().ok());
        if let Some(key) = app.and_then(setting_for) {
            let client = req
                .headers()
                .get("x-app-version")
                .and_then(|v| v.to_str().ok())
                .and_then(parse_semver)
                .unwrap_or((0, 0, 0));
            let min = match state.settings.get(key).await {
                Ok(v) => v.as_str().and_then(parse_semver),
                Err(e) => return AppError::internal(e).into_response(),
            };
            if let Some(min) = min {
                if client < min {
                    return AppError::new(ErrorKind::APP_UPGRADE_REQUIRED).into_response();
                }
            }
        }
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::parse_semver;

    #[test]
    fn semver_parsing_and_ordering() {
        assert_eq!(parse_semver("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("1.0.0-rc1"), Some((1, 0, 0)));
        assert_eq!(parse_semver("1.0"), None);
        assert_eq!(parse_semver("a.b.c"), None);
        assert!(parse_semver("0.9.0") < parse_semver("1.0.0"));
        assert!(parse_semver("1.10.0") > parse_semver("1.9.9"));
    }
}
