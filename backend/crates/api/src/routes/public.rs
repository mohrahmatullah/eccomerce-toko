//! Endpoint publik tanpa autentikasi (FRD §6.4): config, stats, categories.

use super::ok;
use crate::error::{AppError, ErrorKind};
use crate::state::AppState;
use axum::extract::State;
use axum::response::IntoResponse;
use dto::{CategoryNode, Envelope, MinAppVersion, PublicConfig, PublicStats};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Cache statistik publik (FRD §6.4: 10 menit).
const STATS_TTL: Duration = Duration::from_secs(600);

async fn setting(state: &AppState, key: &str) -> Result<Value, AppError> {
    state.settings.get(key).await.map_err(AppError::internal)
}

#[utoipa::path(
    get, path = "/api/v1/public/config", tag = "public",
    responses((status = 200, description = "Konfigurasi publik", body = Envelope<PublicConfig>))
)]
pub async fn config(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let max = setting(&state, "radius_global_max_m")
        .await?
        .as_i64()
        .unwrap_or(i64::MAX);
    // Opsi di atas batas global disaring saat baca (settings tidak menolaknya saat tulis).
    let radius: Vec<i64> = setting(&state, "buyer_radius_options_m")
        .await?
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_i64)
                .filter(|r| *r <= max)
                .collect()
        })
        .unwrap_or_default();
    let ver = |v: Value| v.as_str().unwrap_or("0.0.0").to_owned();
    Ok(ok(PublicConfig {
        buyer_radius_options_m: radius,
        min_app_version: MinAppVersion {
            buyer: ver(setting(&state, "min_app_version.buyer").await?),
            seller: ver(setting(&state, "min_app_version.seller").await?),
        },
        maintenance_mode: setting(&state, "maintenance_mode")
            .await?
            .as_bool()
            .unwrap_or(false),
        tos_url: state.config.tos_url.clone(),
        tos_version: ver(setting(&state, "tos_version").await?),
        privacy_version: ver(setting(&state, "privacy_version").await?),
        dpo_contact: setting(&state, "dpo_contact")
            .await?
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    }))
}

#[utoipa::path(
    get, path = "/api/v1/public/stats", tag = "public",
    responses(
        (status = 200, description = "Statistik agregat", body = Envelope<PublicStats>),
        (status = 503, description = "Query statistik gagal", body = dto::ApiError)
    )
)]
pub async fn stats(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let unavailable = || AppError::new(ErrorKind::SERVICE_UNAVAILABLE);
    if state.config.enable_test_routes && state.fault_stats.load(Ordering::Relaxed) {
        return Err(unavailable());
    }
    if let Some((at, s)) = state.stats_cache.lock().expect("mutex stats").as_ref() {
        if at.elapsed() < STATS_TTL {
            return Ok(ok(s.clone()));
        }
    }
    let (stores, orders) = db::public::stats(&state.pool).await.map_err(|e| {
        tracing::error!(error = %e, "query statistik gagal");
        unavailable()
    })?;
    let s = PublicStats {
        active_stores: stores,
        completed_orders: orders,
    };
    *state.stats_cache.lock().expect("mutex stats") = Some((Instant::now(), s.clone()));
    Ok(ok(s))
}

#[utoipa::path(
    get, path = "/api/v1/public/categories", tag = "public",
    responses((status = 200, description = "Pohon kategori aktif", body = Envelope<Vec<CategoryNode>>))
)]
pub async fn categories(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let key = cache::keys::cat_tree();
    if let Some(redis) = &state.redis {
        if let Ok(Some(raw)) = redis.get(&key).await {
            if let Ok(tree) = serde_json::from_str::<Vec<CategoryNode>>(&raw) {
                return Ok(ok(tree));
            }
        }
    }
    let rows = db::public::active_categories(&state.pool).await?;
    let tree = build_tree(rows);
    if let Some(redis) = &state.redis {
        if let Ok(raw) = serde_json::to_string(&tree) {
            if let Err(e) = redis.set(&key, &raw).await {
                tracing::warn!(error = %e, "cache kategori gagal ditulis");
            }
        }
    }
    Ok(ok(tree))
}

fn build_tree(rows: Vec<db::public::CategoryRow>) -> Vec<CategoryNode> {
    let mut by_parent: HashMap<Option<Uuid>, Vec<db::public::CategoryRow>> = HashMap::new();
    for r in rows {
        by_parent.entry(r.parent_id).or_default().push(r);
    }
    fn nodes(
        parent: Option<Uuid>,
        by_parent: &HashMap<Option<Uuid>, Vec<db::public::CategoryRow>>,
    ) -> Vec<CategoryNode> {
        by_parent
            .get(&parent)
            .map(|rows| {
                rows.iter()
                    .map(|r| CategoryNode {
                        id: r.id,
                        name: r.name.clone(),
                        slug: r.slug.clone(),
                        icon: r.icon.clone(),
                        children: nodes(Some(r.id), by_parent),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    nodes(None, &by_parent)
}
