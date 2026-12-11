//! admin-console ADM-DASH-01: ringkasan KPI untuk semua sub-peran admin (`ViewOrders`). Hanya agregat, tanpa PII.

use super::ok;
use super::order_common::now;
use super::seller_store::db_err;
use crate::error::AppError;
use crate::extract::AuthAdmin;
use crate::state::AppState;
use axum::extract::State;
use axum::response::IntoResponse;
use chrono::{DateTime, Duration, Utc};
use domain::permissions::Permission;
use serde_json::json;

/// Awal hari ini di zona WIB (UTC+7, tanpa DST) dalam UTC.
fn start_of_day_wib(n: DateTime<Utc>) -> DateTime<Utc> {
    let wib = n + Duration::hours(7);
    let midnight = wib.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    DateTime::from_naive_utc_and_offset(midnight, Utc) - Duration::hours(7)
}

#[utoipa::path(get, path = "/api/v1/admin/dashboard/summary", tag = "admin-console",
    responses((status = 200, description = "KPI: pesanan hari ini/berjalan, GMV, tingkat batal 7 hari, rata-rata respons penjual, sengketa terbuka dan lewat SLA, toko menunggu approval, WA gagal 24 jam, insiden mock GPS 24 jam"),
              (status = 401, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn summary(
    State(state): State<AppState>,
    auth: AuthAdmin,
) -> Result<impl IntoResponse, AppError> {
    auth.require(Permission::ViewOrders)?;
    let n = now(&state);
    let today = start_of_day_wib(n);
    let week = n - Duration::days(7);
    let day = n - Duration::hours(24);
    let (orders_today, gmv_today, orders_7d, cancelled_7d, avg_resp): (i64, i64, i64, i64, Option<f64>) =
        sqlx::query_as(
            "SELECT count(*) FILTER (WHERE created_at >= $1), \
                    COALESCE(sum(total_amount) FILTER (WHERE status IN ('DELIVERED_PAID','COMPLETED') AND delivered_at >= $1), 0)::bigint, \
                    count(*), \
                    count(*) FILTER (WHERE status IN ('REJECTED_BY_SELLER','CANCELLED_BY_BUYER','CANCELLED_BY_SELLER','AUTO_CANCELLED')), \
                    (avg(extract(epoch FROM accepted_at - created_at)) FILTER (WHERE accepted_at IS NOT NULL))::float8 \
             FROM orders WHERE created_at >= $2",
        )
        .bind(today)
        .bind(week)
        .fetch_one(&state.pool)
        .await
        .map_err(db_err)?;
    let active: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM orders WHERE status IN ('PENDING_SELLER','ACCEPTED','PREPARING','OUT_FOR_DELIVERY')",
    )
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    let (disputes_open, disputes_late): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE admin_sla_at < $1) FROM disputes \
         WHERE status IN ('OPEN','SELLER_RESPONDED','UNDER_REVIEW')",
    )
    .bind(n)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    let stores_pending: i64 =
        sqlx::query_scalar("SELECT count(*) FROM stores WHERE status = 'PENDING_REVIEW'")
            .fetch_one(&state.pool)
            .await
            .map_err(db_err)?;
    let wa_failed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notification_outbox WHERE channel = 'WHATSAPP' AND status = 'FAILED' AND created_at >= $1",
    )
    .bind(day)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    let mock_gps: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM gps_integrity_events WHERE event = 'MOCK_FLAG' AND created_at >= $1",
    )
    .bind(day)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    let cancel_rate = if orders_7d == 0 {
        0.0
    } else {
        ((cancelled_7d as f64 / orders_7d as f64) * 1000.0).round() / 10.0
    };
    Ok(ok(json!({
        "orders_today": orders_today,
        "orders_active": active,
        "gmv_today": gmv_today,
        "cancel_rate_pct": cancel_rate,
        "avg_seller_response_sec": avg_resp.map(|s| s.round() as i64),
        "disputes_open": disputes_open,
        "disputes_sla_breached": disputes_late,
        "stores_pending": stores_pending,
        "wa_failed_24h": wa_failed,
        "gps_mock_incidents_24h": mock_gps,
    })))
}
