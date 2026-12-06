//! Handler order milik notifications-worker: pengingat penjual dan batal otomatis (T4), termasuk
//! pengecualian adil `PLATFORM_NOTIFY_FAILURE` (FRD §1.4). Semua idempoten: status bukan `PENDING_SELLER` -> `Skipped`.

use crate::registry::job_type;
use crate::runner::{Outcome, Runner};
use crate::timers::enqueue_conn;
use chrono::{DateTime, Duration, Utc};
use db::order_flow::{self, SystemKind};
use db::{order_notify, orders};
use domain::clock::Clock;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

pub struct OrderCtx {
    pub pool: PgPool,
    pub clock: Arc<dyn Clock>,
    pub app_url: String,
    /// Publikasi `ch:orders:*`; `None` = hanya polling.
    pub redis: Option<cache::redis::RedisCache>,
}

fn order_id(p: &Value) -> Result<Uuid, String> {
    p.get("order_id")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| "payload.order_id tidak valid".to_owned())
}

fn db_err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

async fn setting(pool: &PgPool, key: &str) -> Result<i64, String> {
    let v: serde_json::Value =
        sqlx::query_scalar("SELECT value FROM system_settings WHERE key = $1")
            .bind(key)
            .fetch_one(pool)
            .await
            .map_err(db_err)?;
    v.as_i64()
        .ok_or_else(|| format!("setting {key} bukan angka"))
}

pub fn register(runner: &mut Runner, ctx: Arc<OrderCtx>) {
    for (kind, which) in [
        (job_type::SELLER_REMINDER_1, 1),
        (job_type::SELLER_REMINDER_2, 2),
    ] {
        let c = ctx.clone();
        runner.register_outcome(kind, move |p| {
            let c = c.clone();
            async move { reminder(&c, &p, which).await }
        });
    }
    let c = ctx.clone();
    runner.register_outcome(job_type::AUTO_CANCEL_SELLER_TIMEOUT, move |p| {
        let c = c.clone();
        async move { auto_cancel(&c, &p).await }
    });
    for (kind, which) in [
        (
            job_type::AUTO_CANCEL_NOT_DISPATCHED,
            SystemKind::NotDispatched,
        ),
        (job_type::COMPLETE_ORDER, SystemKind::Complete),
    ] {
        let c = ctx.clone();
        runner.register_outcome(kind, move |p| {
            let c = c.clone();
            async move { system(&c, &p, which).await }
        });
    }
    let c = ctx;
    runner.register_outcome(job_type::OUT_FOR_DELIVERY_OVERDUE, move |p| {
        let c = c.clone();
        async move { overdue(&c, &p).await }
    });
}

/// T9 / T15 lewat `order_flow::apply_system_transition` (idempoten; status berubah -> `Skipped`).
async fn system(c: &OrderCtx, p: &Value, kind: SystemKind) -> Result<Outcome, String> {
    let id = order_id(p)?;
    let expiry = setting(&c.pool, "strike_expiry_days").await?;
    let mut tx = c.pool.begin().await.map_err(db_err)?;
    let r = order_flow::apply_system_transition(&mut tx, id, kind, expiry, c.clock.now())
        .await
        .map_err(|e| format!("{e:?}"))?;
    let Some(published) = r else {
        return Ok(Outcome::Skipped);
    };
    tx.commit().await.map_err(db_err)?;
    if let Some(r) = &c.redis {
        let msg = published.payload();
        let _ = r
            .publish(
                &cache::keys::ch_orders(&published.store_id.to_string()),
                &msg,
            )
            .await;
        let _ = r.publish(cache::keys::CH_ORDERS_ADMIN, &msg).await;
    }
    Ok(Outcome::Done)
}

/// PIN kedaluwarsa saat masih `OUT_FOR_DELIVERY`: tidak ada transisi otomatis (penjual menerbitkan ulang
/// PIN); admin melihat pesanan sebagai macet. Handler hanya mencatat peringatan.
async fn overdue(c: &OrderCtx, p: &Value) -> Result<Outcome, String> {
    let id = order_id(p)?;
    if status_of(&c.pool, id).await?.as_deref() != Some("OUT_FOR_DELIVERY") {
        return Ok(Outcome::Skipped);
    }
    tracing::warn!(order_id = %id, "OUT_FOR_DELIVERY_OVERDUE: pesanan melewati batas antar");
    Ok(Outcome::Done)
}

async fn status_of(pool: &PgPool, id: Uuid) -> Result<Option<String>, String> {
    sqlx::query_scalar("SELECT status::text FROM orders WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(db_err)
}

async fn reminder(c: &OrderCtx, p: &Value, _which: u8) -> Result<Outcome, String> {
    let id = order_id(p)?;
    if status_of(&c.pool, id).await?.as_deref() != Some("PENDING_SELLER") {
        return Ok(Outcome::Skipped);
    }
    let mut tx = c.pool.begin().await.map_err(db_err)?;
    order_notify::seller_reminder(&mut tx, id, &c.app_url, c.clock.now())
        .await
        .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(Outcome::Done)
}

struct Pending {
    extended: bool,
    expires_at: Option<DateTime<Utc>>,
    seller_id: Uuid,
    last_seen: Option<DateTime<Utc>>,
}

async fn load_pending(pool: &PgPool, id: Uuid) -> Result<Pending, String> {
    let r: (bool, Option<DateTime<Utc>>, Uuid, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT o.expiry_extended_at IS NOT NULL, o.expires_at, s.owner_id, s.last_seen_at \
         FROM orders o JOIN stores s ON s.id = o.store_id WHERE o.id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .map_err(db_err)?;
    Ok(Pending {
        extended: r.0,
        expires_at: r.1,
        seller_id: r.2,
        last_seen: r.3,
    })
}

/// Semua notifikasi pesanan-baru ke penjual gagal, seluruhnya karena sebab platform.
async fn all_new_order_failed_by_platform(pool: &PgPool, id: Uuid) -> Result<bool, String> {
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT status::text, error_code FROM notification_outbox \
         WHERE order_id = $1 AND template = 'order_baru_penjual'",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    Ok(!rows.is_empty()
        && rows.iter().all(|(st, code)| {
            st == "FAILED" && code.as_deref().is_some_and(integrations::is_platform_code)
        }))
}

async fn auto_cancel(c: &OrderCtx, p: &Value) -> Result<Outcome, String> {
    let id = order_id(p)?;
    if status_of(&c.pool, id).await?.as_deref() != Some("PENDING_SELLER") {
        return Ok(Outcome::Skipped);
    }
    let now = c.clock.now();
    let o = load_pending(&c.pool, id).await?;

    if o.extended {
        return cancel(
            c,
            id,
            now,
            "PLATFORM_NOTIFY_FAILURE",
            None,
            "Notifikasi ke penjual gagal dikirim",
        )
        .await;
    }
    let window = setting(&c.pool, "seller_notify_last_seen_sec").await?;
    let seen_recently = o
        .last_seen
        .is_some_and(|t| now - t <= Duration::seconds(window));
    if seen_recently && all_new_order_failed_by_platform(&c.pool, id).await? {
        let ext = Duration::seconds(setting(&c.pool, "seller_notify_extension_sec").await?);
        let new_expiry = o.expires_at.unwrap_or(now) + ext;
        let mut tx = c.pool.begin().await.map_err(db_err)?;
        let changed = sqlx::query(
            "UPDATE orders SET expires_at = $2, expiry_extended_at = $3 \
             WHERE id = $1 AND status = 'PENDING_SELLER' AND expiry_extended_at IS NULL",
        )
        .bind(id)
        .bind(new_expiry)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();
        if changed == 0 {
            return Ok(Outcome::Skipped);
        }
        enqueue_conn(
            &mut tx,
            job_type::AUTO_CANCEL_SELLER_TIMEOUT,
            id,
            new_expiry,
            ":ext",
        )
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        crate::metrics::inc_platform_notify_failure();
        tracing::warn!(order_id = %id, "PLATFORM_NOTIFY_FAILURE: batas respons diperpanjang sekali");
        return Ok(Outcome::Done);
    }
    cancel(
        c,
        id,
        now,
        "SELLER_TIMEOUT",
        Some(o.seller_id),
        "Penjual tidak merespons tepat waktu",
    )
    .await
}

/// Batalkan + riwayat + (opsional) strike + notifikasi dalam satu transaksi.
async fn cancel(
    c: &OrderCtx,
    id: Uuid,
    now: DateTime<Utc>,
    reason: &str,
    strike_seller: Option<Uuid>,
    text: &str,
) -> Result<Outcome, String> {
    let days = setting(&c.pool, "strike_seller_auto_cancel_days").await?;
    let mut tx = c.pool.begin().await.map_err(db_err)?;
    let changed = orders::apply_system_transition(
        &mut tx,
        id,
        "PENDING_SELLER",
        "AUTO_CANCELLED",
        Some(reason),
        now,
    )
    .await
    .map_err(db_err)?;
    if !changed {
        return Ok(Outcome::Skipped);
    }
    if let Some(seller) = strike_seller {
        sqlx::query(
            "INSERT INTO strikes (id, target, user_id, order_id, code, points, expires_at, created_by) \
             VALUES ($1, 'SELLER', $2, $3, 'SELLER_AUTO_CANCEL', 1, $4, 'SYSTEM')",
        )
        .bind(Uuid::new_v4())
        .bind(seller)
        .bind(id)
        .bind(now + Duration::days(days))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        close_if_missed_too_often(&mut tx, seller, now, c).await?;
    }
    order_notify::order_cancelled(&mut tx, id, text)
        .await
        .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(Outcome::Done)
}

/// Hitung pesanan terlewat beruntun milik toko penjual; mencapai `auto_close_after_missed_orders` menutup
/// toko (saklar manual mati, `auto_closed_at` terisi) dan mengosongkan penghitung. Dibuka lagi oleh penjual.
async fn close_if_missed_too_often(
    tx: &mut sqlx::PgConnection,
    seller: Uuid,
    now: DateTime<Utc>,
    c: &OrderCtx,
) -> Result<(), String> {
    let limit = setting(&c.pool, "auto_close_after_missed_orders").await?;
    let count: Option<i32> = sqlx::query_scalar(
        "UPDATE stores SET consecutive_missed_orders = consecutive_missed_orders + 1 \
         WHERE owner_id = $1 RETURNING consecutive_missed_orders",
    )
    .bind(seller)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;
    if count.is_some_and(|n| i64::from(n) >= limit) {
        sqlx::query(
            "UPDATE stores SET is_open_manual = false, auto_closed_at = $2, consecutive_missed_orders = 0 \
             WHERE owner_id = $1",
        )
        .bind(seller)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        tracing::warn!(seller = %seller, "toko ditutup otomatis: pesanan terlewat beruntun");
    }
    Ok(())
}
