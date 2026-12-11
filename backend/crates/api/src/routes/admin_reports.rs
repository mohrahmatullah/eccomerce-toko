//! admin-console ADM-REP-01: unduhan CSV `orders`, `stores`, `cancellations` [DERIVED] untuk SUPER dan OPS.
//! Tanpa telepon/alamat pembeli (privasi); sel teks dinetralkan dari injeksi formula (`domain::csv`);
//! angka Rupiah mentah (BIGINT) tanpa pemisah agar tetap numerik; waktu `DD/MM/YYYY HH:MM` WIB.

use super::admin_common::{audit, csv_response, time_param, Params};
use super::order_common::now;
use super::seller_store::db_err;
use crate::error::AppError;
use crate::extract::{AuthAdmin, ClientMeta};
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::response::Response;
use chrono::{DateTime, Duration, Utc};
use domain::csv::{row, Cell};
use domain::permissions::Permission;
use serde_json::json;
use sqlx::Row;

const MAX_ROWS: i64 = 100_000;
const DEFAULT_DAYS: i64 = 31;
const MAX_DAYS: i64 = 92;

fn wib(t: DateTime<Utc>) -> String {
    (t + Duration::hours(7))
        .format("%d/%m/%Y %H:%M")
        .to_string()
}

/// Rentang `[from, to)`; bawaan 31 hari terakhir, maksimal 92 hari.
fn range(q: &Params, n: DateTime<Utc>) -> Result<(DateTime<Utc>, DateTime<Utc>), AppError> {
    let to = time_param(q, "to")?.unwrap_or(n);
    let from = time_param(q, "from")?.unwrap_or(to - Duration::days(DEFAULT_DAYS));
    if from >= to {
        return Err(AppError::validation("from", "AFTER_TO"));
    }
    if to - from > Duration::days(MAX_DAYS) {
        return Err(AppError::validation("from", "RANGE_TOO_LONG"));
    }
    Ok((from, to))
}

async fn finish(
    state: &AppState,
    auth: &AuthAdmin,
    meta: &ClientMeta,
    report: &str,
    out: String,
    rows: usize,
) -> Result<Response, AppError> {
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    audit(
        &mut tx,
        auth,
        meta,
        "REPORT_EXPORT",
        "REPORT",
        report,
        None,
        Some(json!({"rows": rows})),
        None,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    Ok(csv_response(out, &format!("{report}.csv")))
}

#[utoipa::path(get, path = "/api/v1/admin/reports/orders.csv", tag = "admin-console",
    params(("from" = Option<String>, Query, description = "RFC 3339, bawaan 31 hari lalu"), ("to" = Option<String>, Query, description = "RFC 3339, bawaan sekarang")),
    responses((status = 200, description = "CSV pesanan", content_type = "text/csv"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn orders(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Query(q): Query<Params>,
) -> Result<Response, AppError> {
    auth.require(Permission::ExportReports)?;
    let (from, to) = range(&q, now(&state))?;
    let rows = sqlx::query(
        "SELECT o.order_code, o.created_at, o.status::text AS status, s.name AS store, u.full_name AS buyer, \
                o.subtotal_amount, o.delivery_fee, o.total_amount \
         FROM orders o JOIN stores s ON s.id = o.store_id JOIN users u ON u.id = o.buyer_id \
         WHERE o.created_at >= $1 AND o.created_at < $2 ORDER BY o.created_at, o.id LIMIT $3",
    )
    .bind(from)
    .bind(to)
    .bind(MAX_ROWS)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let mut out = row(&[
        "kode_pesanan",
        "dibuat",
        "status",
        "toko",
        "pembeli",
        "subtotal",
        "ongkir",
        "total",
    ]
    .map(Cell::text));
    for r in &rows {
        out.push_str(&row(&[
            Cell::text(r.get::<String, _>("order_code")),
            Cell::text(wib(r.get("created_at"))),
            Cell::text(r.get::<String, _>("status")),
            Cell::text(r.get::<String, _>("store")),
            Cell::text(r.get::<String, _>("buyer")),
            Cell::Int(r.get("subtotal_amount")),
            Cell::Int(r.get("delivery_fee")),
            Cell::Int(r.get("total_amount")),
        ]));
    }
    finish(&state, &auth, &meta, "orders", out, rows.len()).await
}

#[utoipa::path(get, path = "/api/v1/admin/reports/stores.csv", tag = "admin-console",
    params(("from" = Option<String>, Query, description = "RFC 3339, filter tanggal dibuat"), ("to" = Option<String>, Query, description = "RFC 3339")),
    responses((status = 200, description = "CSV toko", content_type = "text/csv"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn stores(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Query(q): Query<Params>,
) -> Result<Response, AppError> {
    auth.require(Permission::ExportReports)?;
    // Toko tidak dibatasi 31 hari: tanpa parameter, semua toko.
    let (from, to) = if q.contains_key("from") || q.contains_key("to") {
        range(&q, now(&state))?
    } else {
        (DateTime::<Utc>::UNIX_EPOCH, now(&state) + Duration::days(1))
    };
    let rows = sqlx::query(
        "SELECT s.name, s.status::text AS status, u.full_name AS owner, s.delivery_radius_m, s.created_at \
         FROM stores s JOIN users u ON u.id = s.owner_id WHERE s.created_at >= $1 AND s.created_at < $2 \
         ORDER BY s.created_at, s.id LIMIT $3",
    )
    .bind(from)
    .bind(to)
    .bind(MAX_ROWS)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let mut out = row(&["nama_toko", "status", "pemilik", "radius_m", "dibuat"].map(Cell::text));
    for r in &rows {
        out.push_str(&row(&[
            Cell::text(r.get::<String, _>("name")),
            Cell::text(r.get::<String, _>("status")),
            Cell::text(r.get::<String, _>("owner")),
            Cell::Int(i64::from(r.get::<i32, _>("delivery_radius_m"))),
            Cell::text(wib(r.get("created_at"))),
        ]));
    }
    finish(&state, &auth, &meta, "stores", out, rows.len()).await
}

#[utoipa::path(get, path = "/api/v1/admin/reports/cancellations.csv", tag = "admin-console",
    params(("from" = Option<String>, Query, description = "RFC 3339"), ("to" = Option<String>, Query, description = "RFC 3339")),
    responses((status = 200, description = "CSV pesanan dibatalkan/ditolak/otomatis batal", content_type = "text/csv"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn cancellations(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Query(q): Query<Params>,
) -> Result<Response, AppError> {
    auth.require(Permission::ExportReports)?;
    let (from, to) = range(&q, now(&state))?;
    let rows = sqlx::query(
        "SELECT o.order_code, o.created_at, o.cancelled_at, o.status::text AS status, o.cancelled_by::text AS cancelled_by, \
                o.cancel_reason, s.name AS store \
         FROM orders o JOIN stores s ON s.id = o.store_id \
         WHERE o.status IN ('REJECTED_BY_SELLER','CANCELLED_BY_BUYER','CANCELLED_BY_SELLER','AUTO_CANCELLED') \
           AND o.created_at >= $1 AND o.created_at < $2 ORDER BY o.created_at, o.id LIMIT $3",
    )
    .bind(from)
    .bind(to)
    .bind(MAX_ROWS)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let mut out = row(&[
        "kode_pesanan",
        "dibuat",
        "dibatalkan",
        "status",
        "dibatalkan_oleh",
        "alasan",
        "toko",
    ]
    .map(Cell::text));
    for r in &rows {
        out.push_str(&row(&[
            Cell::text(r.get::<String, _>("order_code")),
            Cell::text(wib(r.get("created_at"))),
            Cell::opt(r.get::<Option<DateTime<Utc>>, _>("cancelled_at").map(wib)),
            Cell::text(r.get::<String, _>("status")),
            Cell::opt(r.get::<Option<String>, _>("cancelled_by")),
            Cell::opt(r.get::<Option<String>, _>("cancel_reason")),
            Cell::text(r.get::<String, _>("store")),
        ]));
    }
    finish(&state, &auth, &meta, "cancellations", out, rows.len()).await
}
