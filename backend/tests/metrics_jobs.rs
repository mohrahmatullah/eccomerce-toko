//! notifications-worker 2.8: metrik `job_lag_seconds`, `job_failed_total`, `outbox_queue_depth`, `wa_failure_ratio`.

mod common;

use chrono::{Duration, Utc};
use common::{order_id, seed_order_with_items, seed_parties, seed_seller_channels};
use sqlx::PgPool;
use std::sync::Arc;
use worker::{FixedClock, Runner};

#[sqlx::test(migrations = "../../migrations")]
async fn snapshot_reflects_queue_failures_and_wa_ratio(pool: PgPool) {
    seed_parties(&pool).await;
    seed_seller_channels(&pool).await;
    seed_order_with_items(&pool, 1, "PENDING_SELLER", 1).await;
    let mut conn = pool.acquire().await.unwrap();
    db::order_notify::order_created(
        &mut conn,
        order_id(1).parse().unwrap(),
        "https://app.daridanke.id",
    )
    .await
    .unwrap();
    drop(conn);
    // 3 baris QUEUED (WA, FCM, WEBPUSH)
    assert_eq!(
        worker::metrics::snapshot(&pool)
            .await
            .unwrap()
            .outbox_queue_depth,
        3
    );

    sqlx::query("UPDATE notification_outbox SET status='FAILED' WHERE channel='WHATSAPP'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE notification_outbox SET status='SENT' WHERE channel='FCM'")
        .execute(&pool)
        .await
        .unwrap();
    let snap = worker::metrics::snapshot(&pool).await.unwrap();
    assert_eq!(snap.outbox_queue_depth, 1);
    assert!(
        (snap.wa_failure_ratio - 1.0).abs() < f64::EPSILON,
        "1 dari 1 WA gagal"
    );

    // job tipe tak dikenal tertinggal 90 detik -> lag, lalu dead-letter menaikkan counter
    sqlx::query("INSERT INTO jobs (id, job_type, run_at, payload) VALUES (gen_random_uuid(), 'NOPE', now() - interval '90 seconds', '{}')")
        .execute(&pool)
        .await
        .unwrap();
    let failed_before = worker::metrics::job_failed_total();
    let clock = Arc::new(FixedClock::new(Utc::now() + Duration::seconds(1)));
    Runner::with_clock(pool.clone(), clock)
        .run_once()
        .await
        .unwrap();
    assert!(worker::metrics::job_lag_seconds() >= 90);
    assert_eq!(worker::metrics::job_failed_total(), failed_before + 1);

    let text = worker::metrics::snapshot(&pool).await.unwrap().render();
    for name in [
        "job_lag_seconds",
        "job_failed_total",
        "outbox_queue_depth",
        "wa_failure_ratio",
    ] {
        assert!(
            text.contains(&format!("# TYPE {name} ")),
            "{name} hilang dari render"
        );
    }
}
