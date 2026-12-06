//! notifications-worker 2.4 (C04): handler idempoten; `SKIPPED` bila status order sudah berubah.

mod common;

use chrono::{Duration, Utc};
use common::{order_id, seed_order_with_items, seed_parties, seed_seller_channels, SELLER};
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use worker::handlers::orders::{self, OrderCtx};
use worker::queue::enqueue;
use worker::{Clock, FixedClock, Runner};

const APP: &str = "https://app.daridanke.id";

fn runner(pool: &PgPool, clock: Arc<FixedClock>) -> Runner {
    let mut r = Runner::with_clock(pool.clone(), clock.clone());
    orders::register(
        &mut r,
        Arc::new(OrderCtx {
            pool: pool.clone(),
            clock,
            app_url: APP.into(),
            redis: None,
        }),
    );
    r
}

async fn job_status(pool: &PgPool, id: uuid::Uuid) -> String {
    sqlx::query_scalar("SELECT status::text FROM jobs WHERE id=$1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn c04_job_is_skipped_when_order_already_accepted(pool: PgPool) {
    seed_parties(&pool).await;
    seed_seller_channels(&pool).await;
    seed_order_with_items(&pool, 1, "ACCEPTED", 1).await;
    let clock = Arc::new(FixedClock::new(Utc::now() + Duration::hours(1)));
    let id = enqueue(
        &pool,
        "AUTO_CANCEL_SELLER_TIMEOUT",
        &json!({ "order_id": order_id(1) }),
        clock.now() - Duration::seconds(1),
        None,
    )
    .await
    .unwrap()
    .unwrap();
    let rep = runner(&pool, clock).run_once().await.unwrap();
    assert_eq!(rep.skipped, 1);
    assert_eq!(job_status(&pool, id).await, "SKIPPED");
    let st: String = sqlx::query_scalar("SELECT status::text FROM orders")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(st, "ACCEPTED");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM notification_outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0, "tidak ada notifikasi baru");
}

#[sqlx::test(migrations = "../../migrations")]
async fn pending_order_is_auto_cancelled_with_strike_history_and_notifications(pool: PgPool) {
    seed_parties(&pool).await;
    seed_seller_channels(&pool).await;
    seed_order_with_items(&pool, 1, "PENDING_SELLER", 1).await;
    let created: chrono::DateTime<Utc> = sqlx::query_scalar("SELECT created_at FROM orders")
        .fetch_one(&pool)
        .await
        .unwrap();
    let clock = Arc::new(FixedClock::new(created + Duration::seconds(601)));
    let id = enqueue(
        &pool,
        "AUTO_CANCEL_SELLER_TIMEOUT",
        &json!({ "order_id": order_id(1) }),
        created + Duration::seconds(600),
        None,
    )
    .await
    .unwrap()
    .unwrap();
    let rep = runner(&pool, clock).run_once().await.unwrap();
    assert_eq!(rep.done, 1);
    assert_eq!(job_status(&pool, id).await, "DONE");
    let (st, reason, by): (String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT status::text, cancel_reason, cancelled_by::text FROM orders")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (st.as_str(), reason.as_deref(), by.as_deref()),
        ("AUTO_CANCELLED", Some("SELLER_TIMEOUT"), Some("SYSTEM"))
    );
    let hist: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM order_status_history WHERE to_status='AUTO_CANCELLED' AND actor='SYSTEM'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(hist, 1);
    let strikes: i64 = sqlx::query_scalar("SELECT count(*) FROM strikes WHERE user_id=$1::uuid AND code='SELLER_AUTO_CANCEL' AND target='SELLER'").bind(SELLER)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(strikes, 1);
    let notif: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notification_outbox WHERE template='pesanan_dibatalkan_penjual'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(notif, 3, "WA + FCM + WEBPUSH ke penjual");
}
