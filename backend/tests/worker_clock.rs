//! hardening-release 3.5 (DOD-06): setiap tipe job di registri baru jalan setelah `Clock` dimajukan, tuntas
//! (DONE/SKIPPED, bukan retry/FAILED), dan menjalankan ulang tidak menyentuhnya lagi (idempoten).
//! Payload memakai id acak: handler harus aman (SKIPPED) terhadap entitas yang tidak ada.

use chrono::{Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;
use worker::handlers::{disputes, housekeeping, orders, privacy, strikes};
use worker::queue::enqueue;
use worker::registry::KNOWN_JOB_TYPES;
use worker::{FixedClock, Runner};

fn full_runner(pool: &PgPool, clock: Arc<FixedClock>) -> Runner {
    let mut r = Runner::with_clock(pool.clone(), clock.clone());
    housekeeping::register(&mut r, clock.clone());
    housekeeping::register_media(&mut r, clock.clone(), None);
    let ctx = Arc::new(orders::OrderCtx {
        pool: pool.clone(),
        clock: clock.clone(),
        app_url: "https://app.daridanke.id".into(),
        redis: None,
    });
    orders::register(&mut r, ctx.clone());
    disputes::register(&mut r, ctx);
    strikes::register(&mut r, pool.clone(), clock.clone());
    privacy::register(&mut r, pool.clone(), clock, None);
    r
}

async fn state(pool: &PgPool, id: Uuid) -> (String, i32, Option<String>) {
    sqlx::query_as("SELECT status::text, attempts, last_error FROM jobs WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn every_job_type_runs_once_after_clock_advance(pool: PgPool) {
    let start = Utc::now();
    let clock = Arc::new(FixedClock::new(start));
    let runner = full_runner(&pool, clock.clone());
    let ghost = Uuid::new_v4();
    let mut ids = Vec::new();
    for kind in KNOWN_JOB_TYPES {
        let payload = json!({
            "order_id": ghost, "user_id": ghost, "dispute_id": ghost, "store_id": ghost,
            "request_id": ghost, "media_id": ghost, "export_id": ghost,
        });
        let id = enqueue(&pool, kind, &payload, start + Duration::hours(2), None)
            .await
            .unwrap()
            .unwrap();
        ids.push((kind, id));
    }

    // sebelum jatuh tempo tidak ada yang berjalan
    let rep = runner.run_once().await.unwrap();
    assert_eq!(
        (rep.done, rep.skipped, rep.retried, rep.failed),
        (0, 0, 0, 0)
    );
    for (kind, id) in &ids {
        assert_eq!(state(&pool, *id).await.0, "PENDING", "{kind}");
    }

    clock.advance(Duration::hours(3));
    let mut s3_pending = 0;
    runner.run_once().await.unwrap();
    for (kind, id) in &ids {
        let (status, attempts, err) = state(&pool, *id).await;
        // Tanpa S3 (tes ini tidak menyediakannya) job media gagal terkendali: retry dengan backoff, bukan hilang.
        let s3_retry = status == "PENDING" && err.as_deref() == Some("S3_NOT_CONFIGURED");
        if s3_retry {
            s3_pending += 1;
        }
        assert!(
            status == "DONE" || status == "SKIPPED" || s3_retry,
            "{kind}: status={status} attempts={attempts} error={err:?}"
        );
        assert_eq!(attempts, 1, "{kind}");
    }
    assert!(
        s3_pending <= 4,
        "hanya job berbasis S3 yang boleh menunggu retry: {s3_pending}"
    );

    // idempoten: putaran berikutnya tidak mengklaim apa pun lagi
    let again = runner.run_once().await.unwrap();
    assert_eq!(
        (again.done, again.skipped, again.retried, again.failed),
        (0, 0, 0, 0)
    );
    for (kind, id) in &ids {
        assert_eq!(state(&pool, *id).await.1, 1, "{kind} dijalankan ulang");
    }

    // retry eksponensial: setelah backoff job S3 diklaim lagi dan jedanya bertambah (bukan hilang)
    clock.advance(Duration::minutes(10));
    let retried = runner.run_once().await.unwrap();
    assert_eq!(retried.retried, s3_pending);
}
