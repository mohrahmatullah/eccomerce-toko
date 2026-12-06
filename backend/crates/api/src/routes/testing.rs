//! Rute uji E2E, hanya terpasang bila `ENABLE_TEST_ROUTES=true`. Tidak ada di produksi dan tidak ada
//! di kontrak OpenAPI. Dipakai untuk memperagakan extractor dan idempotensi sebelum ada endpoint bisnis.

use super::{ok, ok_page};
use crate::error::AppError;
use crate::extract::{sanitize_text, IdempotencyKey, Page, Validate, ValidatedJson, VerifiedPhone};
use crate::idempotency;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use uuid::Uuid;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Echo {
    pub name: String,
}

impl Validate for Echo {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        self.name = sanitize_text(&self.name);
        let n = self.name.chars().count();
        if n < 1 {
            return vec![("name", "MIN_1")];
        }
        if n > 50 {
            return vec![("name", "MAX_50")];
        }
        vec![]
    }
}

pub async fn echo(ValidatedJson(body): ValidatedJson<Echo>) -> impl IntoResponse {
    ok(json!({ "name": body.name }))
}

/// Daftar kosong yang hanya memperagakan validasi paginasi (`limit` <= 50).
pub async fn items(_page: Page) -> impl IntoResponse {
    ok_page(Vec::<String>::new(), None)
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EffectReq {
    pub label: String,
}

impl Validate for EffectReq {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        self.label = sanitize_text(&self.label);
        if self.label.is_empty() {
            return vec![("label", "MIN_1")];
        }
        vec![]
    }
}

fn test_user(headers: &HeaderMap) -> Result<Uuid, AppError> {
    headers
        .get("x-test-user")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(|| AppError::validation("X-Test-User", "REQUIRED"))
}

/// Mutasi idempoten contoh: satu baris `jobs` TEST_EFFECT per permintaan yang benar-benar dieksekusi.
pub async fn create_effect(
    State(state): State<AppState>,
    headers: HeaderMap,
    IdempotencyKey(key): IdempotencyKey,
    ValidatedJson(body): ValidatedJson<EffectReq>,
) -> Result<Response, AppError> {
    let user = test_user(&headers)?;
    let pool = state.pool.clone();
    let label = body.label.clone();
    idempotency::run(
        &state.pool,
        user,
        "POST /_test/effects",
        key,
        &body,
        move || async move {
            let id = db::public::insert_test_effect(&pool, &label).await?;
            Ok((StatusCode::OK, json!({ "effect_id": id })))
        },
    )
    .await
}

pub async fn count_effects(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<impl IntoResponse, AppError> {
    let label = q
        .get("label")
        .ok_or_else(|| AppError::validation("label", "REQUIRED"))?;
    let count = db::public::count_test_effects(&state.pool, label).await?;
    Ok(ok(json!({ "count": count })))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Faults {
    pub stats_fail: bool,
}

impl Validate for Faults {
    fn validate(&mut self) -> Vec<(&'static str, &'static str)> {
        vec![]
    }
}

pub async fn set_faults(
    State(state): State<AppState>,
    ValidatedJson(f): ValidatedJson<Faults>,
) -> impl IntoResponse {
    state.fault_stats.store(f.stats_fail, Ordering::Relaxed);
    ok(json!({ "stats_fail": f.stats_fail }))
}

/// Discovery uji untuk anggaran k6 (C14): memanggil query spasial produksi `db::geo_queries::discover_stores`.
/// Rute discovery sebenarnya (auth, rate limit, filter) dimiliki change `discovery-radius`.
pub async fn discover(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<impl IntoResponse, AppError> {
    let num = |k: &str| -> Result<f64, AppError> {
        q.get(k)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .ok_or_else(|| AppError::validation(k, "INVALID_NUMBER"))
    };
    let (lng, lat) = (num("lng")?, num("lat")?);
    if !(-180.0..=180.0).contains(&lng) || !(-90.0..=90.0).contains(&lat) {
        return Err(AppError::validation("lat", "OUT_OF_RANGE"));
    }
    let radius = num("radius_m")? as i32;
    let global_max = state
        .settings
        .get("radius_global_max_m")
        .await
        .map_err(AppError::internal)?
        .as_i64()
        .unwrap_or(10_000) as i32;
    let hits =
        db::geo_queries::discover_stores(&state.pool, lng, lat, radius, global_max, None, 20)
            .await?;
    Ok(ok(hits
        .into_iter()
        .map(|h| json!({ "id": h.id, "name": h.name, "distance_m": h.distance_m }))
        .collect::<Vec<_>>()))
}

/// Memperagakan guard `VerifiedPhone` sebelum endpoint order ada (N13); tidak membuat apa pun.
pub async fn guard_order(_: VerifiedPhone) -> impl IntoResponse {
    ok(json!({ "allowed": true }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdvanceClock {
    pub seconds: i64,
}

/// Hook E2E (`E2E_TEST_HOOKS=1`): geser jam proses-lebar. Positif = timer worker jatuh tempo; negatif = tanda tangan
/// URL storage tampak dibuat di masa lalu, jadi storage (jam asli) menolaknya sebagai kedaluwarsa (store-onboarding-kyc M04).
pub async fn advance_clock(axum::Json(body): axum::Json<AdvanceClock>) -> impl IntoResponse {
    let total = domain::clock::OffsetClock::advance(body.seconds.clamp(-86_400, 86_400));
    ok(json!({ "offset_seconds": total }))
}
