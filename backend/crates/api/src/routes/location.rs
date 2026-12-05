//! gps-integrity: `POST /buyer/location/check` dan extractor `GpsGuard` (SEC-14) untuk titik kritis
//! (order, titik toko, dispatch, deliver, delivery-failed). Posisi hanya parameter permintaan.

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::extract::{AuthBuyer, Authenticated};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{FromRequest, Request, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use services::gps::{GpsInput, GpsOutcome, GpsReject};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

const MOCK_MESSAGE: &str = "Matikan aplikasi lokasi palsu.";
const BODY_LIMIT: usize = 8 * 1024;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LocationCheckBody {
    pub lat: f64,
    pub lng: f64,
    pub accuracy_m: f64,
    pub captured_at: DateTime<Utc>,
    pub is_mock: bool,
    #[allow(dead_code)]
    pub provider: Option<String>,
    /// Sinyal informatif klien (emulator, root, hook); bukan dasar blokir tunggal (SEC-11).
    #[allow(dead_code)]
    pub client_signals: Option<Value>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LocationCheckResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

fn parse_body(bytes: &[u8]) -> Result<LocationCheckBody, AppError> {
    serde_json::from_slice(bytes).map_err(|e| {
        let text = e.to_string();
        match text
            .split("unknown field `")
            .nth(1)
            .and_then(|r| r.split('`').next())
        {
            Some(field) => AppError::validation(field, "UNKNOWN_FIELD"),
            None => AppError::validation("body", "INVALID_BODY"),
        }
    })
}

fn map_reject(r: GpsReject) -> AppError {
    match r {
        GpsReject::Validation(problems) => {
            let mut e =
                AppError::new(ErrorKind::VALIDATION_ERROR).with_message("Data lokasi tidak valid.");
            for (f, i) in problems {
                e = e.with_detail(f, i);
            }
            e
        }
        GpsReject::Mock(issues) => {
            let mut e = AppError::new(ErrorKind::MOCK_LOCATION_DETECTED);
            for i in issues {
                e = e.with_detail("fix", i);
            }
            e
        }
        GpsReject::Integrity => AppError::new(ErrorKind::INTEGRITY_FAILED),
        GpsReject::Internal(m) => AppError::internal(m),
    }
}

/// Pemeriksaan penuh untuk satu permintaan; dipakai endpoint check dan `GpsGuard`.
pub async fn run_check(
    state: &AppState,
    claims: &services::tokens::Claims,
    headers: &HeaderMap,
    bytes: &[u8],
) -> Result<GpsOutcome, AppError> {
    run_check_hashed(state, claims, headers, bytes, bytes).await
}

/// Seperti `run_check` untuk body bisnis yang memuat fix sebagai sub-objek: `fix_bytes` = sub-objek,
/// `hash_bytes` = seluruh body permintaan (dasar nonce integritas).
pub async fn run_check_hashed(
    state: &AppState,
    claims: &services::tokens::Claims,
    headers: &HeaderMap,
    fix_bytes: &[u8],
    hash_bytes: &[u8],
) -> Result<GpsOutcome, AppError> {
    let body = parse_body(fix_bytes)?;
    let hash: String = Sha256::digest(hash_bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let token = headers
        .get("x-integrity-token")
        .and_then(|v| v.to_str().ok());
    let input = GpsInput {
        user_id: Uuid::parse_str(&claims.sub).unwrap_or_default(),
        device_id: Uuid::parse_str(&claims.did).ok(),
        app_pkg: &claims.app_pkg,
        fix: domain::geo::GpsFix {
            lat: body.lat,
            lng: body.lng,
            accuracy_m: body.accuracy_m,
            captured_at: body.captured_at,
            is_mock: body.is_mock,
        },
        integrity_token: token,
        request_hash: &hash,
    };
    state.gps.check(&input).await.map_err(|r| {
        let e = map_reject(r);
        if e.kind == ErrorKind::MOCK_LOCATION_DETECTED {
            e.with_message(MOCK_MESSAGE)
        } else {
            e
        }
    })
}

#[utoipa::path(
    post, path = "/api/v1/buyer/location/check", tag = "gps-integrity", request_body = LocationCheckBody,
    params(("X-Integrity-Token" = Option<String>, Header, description = "Token Play Integrity (dev: token uji)")),
    responses(
        (status = 200, description = "ok true, atau ok false dengan reason ACCURACY_LOW / ok true MOCK_WARN", body = LocationCheckResult),
        (status = 400, description = "VALIDATION_ERROR: Data lokasi tidak valid. (STALE_FIX, FUTURE_FIX, OUT_OF_RANGE)", body = dto::ApiError),
        (status = 403, description = "MOCK_LOCATION_DETECTED, INTEGRITY_FAILED, AUDIENCE_MISMATCH", body = dto::ApiError)
    ),
    security(("bearer" = []))
)]
pub async fn check(
    State(state): State<AppState>,
    auth: AuthBuyer,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    if body.len() > BODY_LIMIT {
        return Err(AppError::validation("body", "BODY_TOO_LARGE"));
    }
    let out = run_check(&state, &auth.0, &headers, &body).await?;
    Ok(ok(LocationCheckResult {
        ok: out.ok,
        reason: out.reason.map(str::to_owned),
    }))
}

/// Extractor untuk titik kritis: pembeli atau penjual wajib lolos fix + integritas. Body JSON = `GpsFix`
/// (field tambahan ditolak); handler bisnis yang punya body sendiri memanggil `run_check` dengan sub-objek.
pub struct GpsGuard {
    pub claims: services::tokens::Claims,
    pub outcome: GpsOutcome,
    /// Titik yang baru saja lolos pemeriksaan (untuk handler yang menyimpan lokasi).
    pub lat: f64,
    pub lng: f64,
}

async fn guard(
    req: Request,
    state: &AppState,
    allowed: &[services::tokens::Audience],
) -> Result<GpsGuard, AppError> {
    let (mut parts, body) = req.into_parts();
    let auth = <Authenticated as axum::extract::FromRequestParts<AppState>>::from_request_parts(
        &mut parts, state,
    )
    .await?;
    auth.require_one_of(allowed)?;
    let bytes = axum::body::to_bytes(body, BODY_LIMIT)
        .await
        .map_err(|_| AppError::validation("body", "BODY_TOO_LARGE"))?;
    let outcome = run_check(state, &auth.0, &parts.headers, &bytes).await?;
    let b = parse_body(&bytes)?;
    Ok(GpsGuard {
        claims: auth.0,
        outcome,
        lat: b.lat,
        lng: b.lng,
    })
}

impl FromRequest<AppState> for GpsGuard {
    type Rejection = AppError;

    async fn from_request(req: Request, state: &AppState) -> Result<Self, Self::Rejection> {
        guard(
            req,
            state,
            &[
                services::tokens::Audience::Buyer,
                services::tokens::Audience::Seller,
                services::tokens::Audience::SellerWeb,
            ],
        )
        .await
    }
}

/// Seperti `GpsGuard` tetapi hanya penjual; pembeli mendapat `FORBIDDEN_ROLE` sebelum body dibaca.
pub struct SellerGpsGuard(pub GpsGuard);

impl FromRequest<AppState> for SellerGpsGuard {
    type Rejection = AppError;

    async fn from_request(req: Request, state: &AppState) -> Result<Self, Self::Rejection> {
        guard(
            req,
            state,
            &[
                services::tokens::Audience::Seller,
                services::tokens::Audience::SellerWeb,
            ],
        )
        .await
        .map(Self)
        .map_err(|e| {
            if e.kind == ErrorKind::AUDIENCE_MISMATCH {
                AppError::new(ErrorKind::FORBIDDEN_ROLE).with_message("Anda tidak memiliki akses.")
            } else {
                e
            }
        })
    }
}

/// Rute uji `GpsGuard` (hanya `ENABLE_TEST_ROUTES`); tidak ada di OpenAPI.
pub async fn guarded(g: GpsGuard) -> impl IntoResponse {
    ok(LocationCheckResult {
        ok: g.outcome.ok,
        reason: g.outcome.reason.map(str::to_owned),
    })
}
