//! admin-console ADM-AUD-01: audit log read-only dengan filter dan ekspor CSV (SUPER_ADMIN saja).
//! Tidak ada rute ubah/hapus; tabelnya append-only (REVOKE UPDATE/DELETE, migrasi 0009).

use super::admin_common::{audit, csv_response, limit_of, time_param, Params};
use super::ok_page;
use super::seller_store::db_err;
use crate::error::AppError;
use crate::extract::{AuthAdmin, ClientMeta};
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use domain::csv::{row, Cell};
use domain::permissions::Permission;
use serde_json::{json, Value};
use sqlx::Row;

const CSV_MAX_ROWS: i64 = 50_000;

#[utoipa::path(get, path = "/api/v1/admin/audit-logs", tag = "admin-console",
    params(("action" = Option<String>, Query, description = "aksi persis"), ("admin_id" = Option<uuid::Uuid>, Query, description = "pelaku"),
           ("target_type" = Option<String>, Query, description = "jenis target"), ("from" = Option<String>, Query, description = "RFC 3339"),
           ("to" = Option<String>, Query, description = "RFC 3339"), ("limit" = Option<u32>, Query, description = "1-100"),
           ("cursor" = Option<String>, Query, description = "kursor buram"), ("format" = Option<String>, Query, description = "`csv` untuk ekspor")),
    responses((status = 200, description = "Baris audit terbaru dulu, atau CSV"), (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthAdmin,
    meta: ClientMeta,
    Query(q): Query<Params>,
) -> Result<Response, AppError> {
    auth.require(Permission::ViewAuditLog)?;
    let csv = match q.get("format").map(String::as_str) {
        None | Some("") => false,
        Some("csv") => true,
        Some(_) => return Err(AppError::validation("format", "INVALID")),
    };
    let admin = match q.get("admin_id") {
        None => None,
        Some(s) => Some(
            uuid::Uuid::parse_str(s)
                .map_err(|_| AppError::validation("admin_id", "INVALID_UUID"))?,
        ),
    };
    let (from, to) = (time_param(&q, "from")?, time_param(&q, "to")?);
    let limit = if csv { CSV_MAX_ROWS } else { limit_of(&q)? };
    let after: Option<i64> = match q.get("cursor") {
        None => None,
        Some(c) => Some(
            c.parse()
                .map_err(|_| AppError::validation("cursor", "INVALID"))?,
        ),
    };
    let rows = sqlx::query(
        "SELECT l.id, l.created_at, l.admin_id, u.email::text AS admin_email, l.action, l.target_type, l.target_id, \
                l.before, l.after, l.reason, host(l.ip) AS ip \
         FROM admin_audit_logs l JOIN users u ON u.id = l.admin_id \
         WHERE ($1::text IS NULL OR l.action = $1) AND ($2::uuid IS NULL OR l.admin_id = $2) \
           AND ($3::text IS NULL OR l.target_type = $3) AND ($4::timestamptz IS NULL OR l.created_at >= $4) \
           AND ($5::timestamptz IS NULL OR l.created_at < $5) AND ($6::bigint IS NULL OR l.id < $6) \
         ORDER BY l.id DESC LIMIT $7",
    )
    .bind(q.get("action").filter(|s| !s.is_empty()))
    .bind(admin)
    .bind(q.get("target_type").filter(|s| !s.is_empty()))
    .bind(from)
    .bind(to)
    .bind(after)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let more = rows.len() as i64 > limit;
    let page = &rows[..rows.len().min(limit as usize)];
    if csv {
        let mut out = row(&[
            "id",
            "waktu",
            "admin",
            "aksi",
            "target_tipe",
            "target_id",
            "alasan",
            "ip",
        ]
        .map(Cell::text));
        for r in page {
            out.push_str(&row(&[
                Cell::Int(r.get("id")),
                Cell::text(r.get::<DateTime<Utc>, _>("created_at").to_rfc3339()),
                Cell::opt(r.get::<Option<String>, _>("admin_email")),
                Cell::text(r.get::<String, _>("action")),
                Cell::text(r.get::<String, _>("target_type")),
                Cell::text(r.get::<String, _>("target_id")),
                Cell::opt(r.get::<Option<String>, _>("reason")),
                Cell::opt(r.get::<Option<String>, _>("ip")),
            ]));
        }
        let mut tx = state.pool.begin().await.map_err(db_err)?;
        audit(
            &mut tx,
            &auth,
            &meta,
            "AUDIT_EXPORT",
            "AUDIT",
            "csv",
            None,
            Some(json!({"rows": page.len()})),
            None,
        )
        .await?;
        tx.commit().await.map_err(db_err)?;
        return Ok(csv_response(out, "audit-log.csv"));
    }
    let items: Vec<Value> = page
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<i64, _>("id"), "created_at": r.get::<DateTime<Utc>, _>("created_at"),
                "admin_id": r.get::<uuid::Uuid, _>("admin_id"), "admin_email": r.get::<Option<String>, _>("admin_email"),
                "action": r.get::<String, _>("action"), "target_type": r.get::<String, _>("target_type"),
                "target_id": r.get::<String, _>("target_id"), "before": r.get::<Option<Value>, _>("before"),
                "after": r.get::<Option<Value>, _>("after"), "reason": r.get::<Option<String>, _>("reason"),
                "ip": r.get::<Option<String>, _>("ip"),
            })
        })
        .collect();
    let next = more
        .then(|| page.last().map(|r| r.get::<i64, _>("id").to_string()))
        .flatten();
    Ok(ok_page(items, next).into_response())
}
