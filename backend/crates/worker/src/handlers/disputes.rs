//! disputes-refunds: handler job `DISPUTE_SELLER_DEADLINE` (T17 sistem), `DISPUTE_ADMIN_SLA_ALERT`,
//! `REFUND_SETTLEMENT_CHECK` dan `FINALIZE_DELIVERY_FAILED`. Semua idempoten: keadaan sudah berubah -> `Skipped`.

use crate::handlers::orders::OrderCtx;
use crate::registry::job_type;
use crate::runner::{Outcome, Runner};
use db::dispute_flow::{self, Cfg};
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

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
    let v: Value = sqlx::query_scalar("SELECT value FROM system_settings WHERE key = $1")
        .bind(key)
        .fetch_one(pool)
        .await
        .map_err(db_err)?;
    v.as_i64()
        .ok_or_else(|| format!("setting {key} bukan angka"))
}

async fn cfg(c: &OrderCtx) -> Result<Cfg, String> {
    Ok(Cfg {
        window_h: setting(&c.pool, "complaint_window_hours").await?,
        seller_h: setting(&c.pool, "dispute_seller_response_hours").await?,
        sla_h: setting(&c.pool, "dispute_admin_sla_hours").await?,
        refund_h: setting(&c.pool, "refund_settlement_hours").await?,
        contest_h: setting(&c.pool, "delivery_failed_contest_hours").await?,
        strike_days: setting(&c.pool, "strike_expiry_days").await?,
        app_url: c.app_url.clone(),
    })
}

pub fn register(runner: &mut Runner, ctx: Arc<OrderCtx>) {
    let c = ctx.clone();
    runner.register_outcome(job_type::DISPUTE_SELLER_DEADLINE, move |p| {
        let c = c.clone();
        async move {
            let id = order_id(&p)?;
            let cfg = cfg(&c).await?;
            let mut tx = c.pool.begin().await.map_err(db_err)?;
            let r = dispute_flow::seller_deadline(&mut tx, id, &cfg, c.clock.now())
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
    });
    let c = ctx.clone();
    runner.register_outcome(job_type::DISPUTE_ADMIN_SLA_ALERT, move |p| {
        let c = c.clone();
        async move {
            let id = order_id(&p)?;
            let mut conn = c.pool.acquire().await.map_err(db_err)?;
            match dispute_flow::sla_alert(&mut conn, id, c.clock.now())
                .await
                .map_err(db_err)?
            {
                Some(d) => {
                    tracing::warn!(dispute_id = %d, order_id = %id, "DISPUTE_ADMIN_SLA_ALERT: SLA mediasi terlewati");
                    Ok(Outcome::Done)
                }
                None => Ok(Outcome::Skipped),
            }
        }
    });
    let c = ctx.clone();
    runner.register_outcome(job_type::REFUND_SETTLEMENT_CHECK, move |p| {
        let c = c.clone();
        async move {
            let id = order_id(&p)?;
            let mut conn = c.pool.acquire().await.map_err(db_err)?;
            if dispute_flow::settlement_check(&mut conn, id, c.clock.now())
                .await
                .map_err(db_err)?
            {
                tracing::warn!(order_id = %id, "REFUND_SETTLEMENT_CHECK: refund lewat batas tanpa konfirmasi");
                Ok(Outcome::Done)
            } else {
                Ok(Outcome::Skipped)
            }
        }
    });
    let c = ctx;
    runner.register_outcome(job_type::FINALIZE_DELIVERY_FAILED, move |p| {
        let c = c.clone();
        async move {
            let id = order_id(&p)?;
            let hours = setting(&c.pool, "delivery_failed_contest_hours").await?;
            let mut conn = c.pool.acquire().await.map_err(db_err)?;
            if dispute_flow::finalize_delivery_failed(&mut conn, id, hours, c.clock.now())
                .await
                .map_err(db_err)?
            {
                Ok(Outcome::Done)
            } else {
                Ok(Outcome::Skipped)
            }
        }
    });
}
