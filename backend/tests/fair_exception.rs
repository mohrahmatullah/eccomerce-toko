//! notifications-worker 2.6 (E02): pengecualian adil `PLATFORM_NOTIFY_FAILURE`.

mod common;

use chrono::{DateTime, Duration, Utc};
use common::{order_id, seed_order_with_items, seed_parties, seed_seller_channels, SELLER};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;
use worker::handlers::orders::{self, OrderCtx};
use worker::timers::schedule_seller_timers;
use worker::{Clock, FixedClock, Runner};

const APP: &str = "https://app.daridanke.id";

struct Fx {
    created: DateTime<Utc>,
    clock: Arc<FixedClock>,
    runner: Runner,
}

/// Order PENDING dengan 3 baris outbox penjual (WA, FCM, WEBPUSH) berstatus `FAILED`/`code`.
async fn setup(pool: &PgPool, error_code: &str, last_seen_ago: Duration) -> Fx {
    seed_parties(pool).await;
    seed_seller_channels(pool).await;
    seed_order_with_items(pool, 1, "PENDING_SELLER", 1).await;
    let oid: Uuid = order_id(1).parse().unwrap();
    let created: DateTime<Utc> = sqlx::query_scalar("SELECT created_at FROM orders")
        .fetch_one(pool)
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    db::order_notify::order_created(&mut conn, oid, APP)
        .await
        .unwrap();
    sqlx::query("UPDATE notification_outbox SET status='FAILED', error_code=$1, attempts=3")
        .bind(error_code)
        .execute(&mut *conn)
        .await
        .unwrap();
    schedule_seller_timers(&mut conn, oid, created, 600)
        .await
        .unwrap();
    // jam dimajukan sampai batas respons; last_seen relatif terhadap jam itu
    let clock = Arc::new(FixedClock::new(created + Duration::seconds(601)));
    sqlx::query("UPDATE stores SET last_seen_at = $1")
        .bind(clock.now() - last_seen_ago)
        .execute(&mut *conn)
        .await
        .unwrap();
    let mut runner = Runner::with_clock(pool.clone(), clock.clone());
    orders::register(
        &mut runner,
        Arc::new(OrderCtx {
            pool: pool.clone(),
            clock: clock.clone(),
            app_url: APP.into(),
            redis: None,
        }),
    );
    Fx {
        created,
        clock,
        runner,
    }
}

async fn order(pool: &PgPool) -> (String, Option<String>, DateTime<Utc>, bool) {
    sqlx::query_as(
        "SELECT status::text, cancel_reason, expires_at, expiry_extended_at IS NOT NULL FROM orders",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn strikes(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM strikes WHERE user_id=$1::uuid")
        .bind(SELLER)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn e02_platform_failure_and_recent_seller_extends_once_then_cancels_without_strike(
    pool: PgPool,
) {
    let fx = setup(&pool, "HTTP_500", Duration::seconds(20)).await;
    let before = worker::metrics::platform_notify_failure_total();
    fx.runner.run_once().await.unwrap();
    let (st, reason, expires, extended) = order(&pool).await;
    assert_eq!(st, "PENDING_SELLER", "belum dibatalkan");
    assert!(extended);
    assert_eq!(reason, None);
    assert_eq!((expires - fx.created).num_seconds(), 900, "maju 5 menit");
    assert_eq!(
        worker::metrics::platform_notify_failure_total(),
        before + 1,
        "admin diberi sinyal"
    );

    // 5 menit tanpa respons -> batal karena kegagalan platform, tanpa strike
    fx.clock.advance(Duration::seconds(301));
    sqlx::query("UPDATE stores SET last_seen_at = $1")
        .bind(fx.clock.now() - Duration::seconds(10))
        .execute(&pool)
        .await
        .unwrap();
    fx.runner.run_once().await.unwrap();
    let (st, reason, _, _) = order(&pool).await;
    assert_eq!(st, "AUTO_CANCELLED");
    assert_eq!(reason.as_deref(), Some("PLATFORM_NOTIFY_FAILURE"));
    assert_eq!(strikes(&pool).await, 0);
    assert_eq!(
        worker::metrics::platform_notify_failure_total(),
        before + 1,
        "perpanjangan hanya sekali"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn e02_seller_not_seen_for_ten_minutes_gets_no_extension_and_a_strike(pool: PgPool) {
    let fx = setup(&pool, "HTTP_500", Duration::minutes(10)).await;
    fx.runner.run_once().await.unwrap();
    let (st, reason, _, extended) = order(&pool).await;
    assert_eq!(st, "AUTO_CANCELLED");
    assert!(!extended);
    assert_eq!(reason.as_deref(), Some("SELLER_TIMEOUT"));
    assert_eq!(strikes(&pool).await, 1);
    let code: String = sqlx::query_scalar("SELECT code FROM strikes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(code, "SELLER_AUTO_CANCEL");
}

#[sqlx::test(migrations = "../../migrations")]
async fn recipient_caused_failure_is_not_a_platform_failure(pool: PgPool) {
    // 131026 = nomor tidak terjangkau (sebab penerima): tidak ada perpanjangan walau last_seen baru.
    let fx = setup(&pool, "131026", Duration::seconds(5)).await;
    fx.runner.run_once().await.unwrap();
    let (st, reason, _, extended) = order(&pool).await;
    assert_eq!(st, "AUTO_CANCELLED");
    assert!(!extended);
    assert_eq!(reason.as_deref(), Some("SELLER_TIMEOUT"));
    assert_eq!(strikes(&pool).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn delivered_notification_means_no_exception(pool: PgPool) {
    let fx = setup(&pool, "HTTP_500", Duration::seconds(5)).await;
    sqlx::query(
        "UPDATE notification_outbox SET status='SENT', error_code=NULL WHERE channel='FCM'",
    )
    .execute(&pool)
    .await
    .unwrap();
    fx.runner.run_once().await.unwrap();
    let (st, _, _, extended) = order(&pool).await;
    assert_eq!(st, "AUTO_CANCELLED");
    assert!(!extended);
}
