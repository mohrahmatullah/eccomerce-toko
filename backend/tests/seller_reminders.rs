//! notifications-worker 2.5 (C04): pengingat menit 3 dan 7 lalu timeout, dengan `Clock` terkendali.

mod common;

use chrono::{DateTime, Duration, Utc};
use common::{order_id, seed_order_with_items, seed_parties, seed_seller_channels};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;
use worker::handlers::orders::{self, OrderCtx};
use worker::timers::schedule_seller_timers;
use worker::{FixedClock, Runner};

const APP: &str = "https://app.daridanke.id";

async fn setup(pool: &PgPool) -> (Uuid, DateTime<Utc>, Arc<FixedClock>, Runner) {
    seed_parties(pool).await;
    seed_seller_channels(pool).await;
    seed_order_with_items(pool, 1, "PENDING_SELLER", 2).await;
    let oid: Uuid = order_id(1).parse().unwrap();
    let created: DateTime<Utc> = sqlx::query_scalar("SELECT created_at FROM orders")
        .fetch_one(pool)
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    schedule_seller_timers(&mut conn, oid, created, 600)
        .await
        .unwrap();
    let clock = Arc::new(FixedClock::new(created));
    let mut r = Runner::with_clock(pool.clone(), clock.clone());
    orders::register(
        &mut r,
        Arc::new(OrderCtx {
            pool: pool.clone(),
            clock: clock.clone(),
            app_url: APP.into(),
            redis: None,
        }),
    );
    (oid, created, clock, r)
}

async fn reminder_rows(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM notification_outbox WHERE template='pengingat_pesanan'",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn status(pool: &PgPool) -> String {
    sqlx::query_scalar("SELECT status::text FROM orders")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn scheduling_creates_three_jobs_at_30_70_and_100_percent(pool: PgPool) {
    let (_, created, _, _) = setup(&pool).await;
    let rows: Vec<(String, DateTime<Utc>)> =
        sqlx::query_as("SELECT job_type, run_at FROM jobs ORDER BY run_at")
            .fetch_all(&pool)
            .await
            .unwrap();
    let secs: Vec<(String, i64)> = rows
        .into_iter()
        .map(|(t, r)| (t, (r - created).num_seconds()))
        .collect();
    assert_eq!(
        secs,
        [
            ("SELLER_REMINDER_1".to_owned(), 180),
            ("SELLER_REMINDER_2".to_owned(), 420),
            ("AUTO_CANCEL_SELLER_TIMEOUT".to_owned(), 600),
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn c04_two_reminders_then_timeout(pool: PgPool) {
    let (_, _, clock, r) = setup(&pool).await;
    clock.advance(Duration::seconds(181));
    r.run_once().await.unwrap();
    assert_eq!(
        reminder_rows(&pool).await,
        3,
        "pengingat 1: WA + FCM + WEBPUSH"
    );
    assert_eq!(status(&pool).await, "PENDING_SELLER");

    clock.advance(Duration::seconds(240)); // 421
    r.run_once().await.unwrap();
    assert_eq!(reminder_rows(&pool).await, 6, "pengingat 2");
    assert_eq!(status(&pool).await, "PENDING_SELLER");

    clock.advance(Duration::seconds(180)); // 601
    r.run_once().await.unwrap();
    assert_eq!(status(&pool).await, "AUTO_CANCELLED");
}

#[sqlx::test(migrations = "../../migrations")]
async fn c04_accepted_at_minute_two_skips_everything(pool: PgPool) {
    let (_, _, clock, r) = setup(&pool).await;
    clock.advance(Duration::seconds(120));
    sqlx::query("UPDATE orders SET status='ACCEPTED' WHERE status='PENDING_SELLER'")
        .execute(&pool)
        .await
        .unwrap();
    clock.advance(Duration::seconds(481)); // 601
    let rep = r.run_once().await.unwrap();
    assert_eq!(rep.skipped, 3);
    assert_eq!(reminder_rows(&pool).await, 0);
    assert_eq!(status(&pool).await, "ACCEPTED");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM notification_outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}
