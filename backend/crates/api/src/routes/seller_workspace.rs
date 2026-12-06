//! seller-landing-dashboard: dashboard penjual (SEL-DASH-01) dan pusat notifikasi (SEL-NTF-01).
//! Data selalu dibatasi pada pemilik dalam token; parameter `store_id`/`user_id` dari klien diabaikan.

use super::buyer_cart::bad;
use super::dispute_common::forbid;
use super::order_common::{int_setting, now};
use super::seller_store::{db_err, owner_id};
use super::{ok, ok_page};
use crate::error::AppError;
use crate::extract::AuthSeller;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::HashMap;
use uuid::Uuid;

fn q_map(uri: &axum::http::Uri) -> HashMap<String, String> {
    url_pairs(uri.query().unwrap_or(""))
}

fn url_pairs(q: &str) -> HashMap<String, String> {
    q.split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

/// Jumlah hari jendela untuk `period` (enum [DERIVED]): today=1, 7d=7, 30d=30.
fn period_days(q: &HashMap<String, String>) -> Result<i32, AppError> {
    match q.get("period").map(String::as_str) {
        None | Some("today") => Ok(1),
        Some("7d") => Ok(7),
        Some("30d") => Ok(30),
        _ => Err(bad("Input tidak valid.", "period", "INVALID")),
    }
}

#[utoipa::path(get, path = "/api/v1/seller/dashboard", tag = "seller-landing-dashboard",
    params(("period" = Option<String>, Query, description = "today (default), 7d, 30d")),
    responses((status = 200, description = "Metrik toko sendiri; toko belum ACTIVE hanya status verifikasi (metrik 0)"),
              (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn dashboard(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let days = period_days(&q_map(&uri))?;
    let me = owner_id(&a);
    let n = now(&state);
    let store = sqlx::query(
        "SELECT id, status::text AS status, name, timezone, accept_rate_30d::float8 AS accept_rate, \
                rating_avg::float8 AS rating FROM stores WHERE owner_id = $1",
    )
    .bind(me)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    let window = int_setting(&state, "strike_window_days").await?;
    let warn = int_setting(&state, "seller_strike_warn_threshold").await?;
    let active_strikes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM strikes WHERE user_id = $1 AND target = 'SELLER' AND cancelled_at IS NULL AND expires_at > $2",
    )
    .bind(me)
    .bind(n)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    let in_window: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM strikes WHERE user_id = $1 AND target = 'SELLER' AND cancelled_at IS NULL \
         AND expires_at > $2 AND created_at >= $2 - make_interval(days => $3::int)",
    )
    .bind(me)
    .bind(n)
    .bind(window as i32)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    let mut warnings: Vec<Value> = vec![];
    if in_window >= warn {
        warnings.push(
            json!({"code": "STRIKE_WARNING", "message": "Satu strike lagi menangguhkan toko Anda"}),
        );
    }
    let Some(s) = store else {
        return Ok(ok(json!({
            "store_status": "NONE", "orders_today": 0, "cash_today": 0, "accept_rate": null,
            "rating": null, "active_strikes": active_strikes, "warnings": warnings, "period": "today",
        })));
    };
    let status: String = s.get("status");
    let store_id: Uuid = s.get("id");
    let tz: String = s.get("timezone");
    if status == "SUSPENDED" {
        warnings.push(json!({"code": "STORE_SUSPENDED", "message": "Toko Anda ditangguhkan."}));
    }
    let (orders, cash) = if status == "ACTIVE" {
        // Awal hari di zona toko, mundur (days-1) hari; `cash` = DELIVERED_PAID/COMPLETED menurut delivered_at.
        sqlx::query_as::<_, (i64, i64)>(
            "WITH w AS (SELECT (date_trunc('day', $2 AT TIME ZONE $3) - make_interval(days => $4::int - 1)) AT TIME ZONE $3 AS start) \
             SELECT (SELECT count(*) FROM orders o, w WHERE o.store_id = $1 AND o.created_at >= w.start), \
                    (SELECT COALESCE(SUM(o.total_amount), 0)::bigint FROM orders o, w \
                      WHERE o.store_id = $1 AND o.status IN ('DELIVERED_PAID','COMPLETED') AND o.delivered_at >= w.start)",
        )
        .bind(store_id)
        .bind(n)
        .bind(&tz)
        .bind(days)
        .fetch_one(&state.pool)
        .await
        .map_err(db_err)?
    } else {
        (0, 0)
    };
    let period = match days {
        1 => "today",
        7 => "7d",
        _ => "30d",
    };
    Ok(ok(json!({
        "store_status": status,
        "store_name": s.get::<String, _>("name"),
        "orders_today": orders,
        "cash_today": cash,
        "accept_rate": if status == "ACTIVE" { s.get::<Option<f64>, _>("accept_rate") } else { None },
        "rating": if status == "ACTIVE" { s.get::<Option<f64>, _>("rating") } else { None },
        "active_strikes": active_strikes,
        "warnings": warnings,
        "period": period,
    })))
}

fn title_of(template: &str) -> &'static str {
    match template {
        "order_baru_penjual" => "Pesanan baru",
        "pengingat_pesanan" => "Pengingat: pesanan menunggu",
        "komplain_baru_penjual" => "Komplain baru",
        "pesanan_dibatalkan_penjual" => "Pesanan dibatalkan",
        "peringatan_strike_penjual" => "Peringatan strike",
        "keputusan_sengketa_penjual" => "Keputusan sengketa",
        _ => "Notifikasi",
    }
}

#[utoipa::path(get, path = "/api/v1/seller/notifications", tag = "seller-landing-dashboard",
    params(("cursor" = Option<String>, Query, description = "kursor keyset"), ("limit" = Option<i64>, Query, description = "1-50, default 30")),
    responses((status = 200, description = "Notifikasi milik penjual (kanal FCM, satu baris per kejadian), terbaru dulu"),
              (status = 400, body = dto::ApiError), (status = 403, body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn notifications(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    uri: axum::http::Uri,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let q = q_map(&uri);
    let limit: i64 = match q.get("limit") {
        None => 30,
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| (1..=50).contains(n))
            .ok_or_else(|| bad("Input tidak valid.", "limit", "INVALID"))?,
    };
    let cursor = super::order_common::cursor_decode(q.get("cursor").map(String::as_str))?;
    let rows = sqlx::query(
        "SELECT * FROM (SELECT DISTINCT ON (o.order_id, o.template, date_trunc('minute', o.created_at)) \
                o.id, o.template, o.order_id, o.created_at, (r.outbox_id IS NOT NULL) AS read \
           FROM notification_outbox o LEFT JOIN notification_reads r ON r.outbox_id = o.id AND r.user_id = o.to_user_id \
          WHERE o.to_user_id = $1 AND o.channel = 'FCM' \
          ORDER BY o.order_id, o.template, date_trunc('minute', o.created_at), o.id) d \
         WHERE ($2::timestamptz IS NULL OR (d.created_at, d.id) < ($2::timestamptz, $3::uuid)) \
         ORDER BY d.created_at DESC, d.id DESC LIMIT $4",
    )
    .bind(owner_id(&a))
    .bind(cursor.map(|c| c.0))
    .bind(cursor.map(|c| c.1))
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;
    let mut next = None;
    let items: Vec<Value> = rows
        .iter()
        .take(limit as usize)
        .map(|r| {
            let t: String = r.get("template");
            json!({
                "id": r.get::<Uuid, _>("id"),
                "title": title_of(&t),
                "template": t,
                "order_id": r.get::<Option<Uuid>, _>("order_id"),
                "created_at": r.get::<DateTime<Utc>, _>("created_at"),
                "read": r.get::<bool, _>("read"),
            })
        })
        .collect();
    if rows.len() as i64 > limit {
        if let Some(last) = rows.get(limit as usize - 1) {
            next = Some(super::order_common::cursor_encode(
                last.get("created_at"),
                last.get("id"),
            ));
        }
    }
    Ok(ok_page(items, next))
}

#[utoipa::path(post, path = "/api/v1/seller/notifications/{id}/read", tag = "seller-landing-dashboard",
    params(("id" = Uuid, Path, description = "id notifikasi")),
    responses((status = 200, description = "Ditandai dibaca (idempoten)"), (status = 403, body = dto::ApiError),
              (status = 404, description = "bukan milik pemanggil", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn mark_read(
    State(state): State<AppState>,
    auth: Result<AuthSeller, AppError>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let a = forbid(auth)?;
    let me = owner_id(&a);
    let mine: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM notification_outbox WHERE id = $1 AND to_user_id = $2 AND channel = 'FCM')",
    )
    .bind(id)
    .bind(me)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    if !mine {
        return Err(AppError::not_found());
    }
    sqlx::query(
        "INSERT INTO notification_reads (user_id, outbox_id, read_at) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(me)
    .bind(id)
    .bind(now(&state))
    .execute(&state.pool)
    .await
    .map_err(db_err)?;
    Ok(ok(json!({"id": id, "read": true})))
}
