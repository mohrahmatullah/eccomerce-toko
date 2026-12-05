//! Change platform-foundation, tugas 4.1: runner job Postgres (C12, N09, E09).

use chrono::{Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use worker::queue::enqueue;
use worker::{FixedClock, Runner};

async fn status(pool: &PgPool, id: uuid::Uuid) -> (String, i32, Option<String>) {
    sqlx::query_as("SELECT status::text, attempts, last_error FROM jobs WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// platform-foundation-C12: dua worker, satu job jatuh tempo -> diproses tepat sekali, DONE.
#[sqlx::test(migrations = "../../migrations")]
async fn c12_two_workers_process_each_job_exactly_once(pool: PgPool) {
    let calls = Arc::new(AtomicUsize::new(0));
    let mk = |pool: PgPool| {
        let mut r = Runner::new(pool);
        let calls = calls.clone();
        r.register("TEST_JOB", move |_| {
            let calls = calls.clone();
            async move {
                calls.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                Ok(())
            }
        });
        r
    };
    let (w1, w2) = (mk(pool.clone()), mk(pool.clone()));

    let one = enqueue(
        &pool,
        "TEST_JOB",
        &json!({}),
        Utc::now() - Duration::seconds(1),
        None,
    )
    .await
    .unwrap()
    .unwrap();
    let (a, b) = tokio::join!(w1.run_once(), w2.run_once());
    assert_eq!(
        a.unwrap().done + b.unwrap().done,
        1,
        "tepat satu worker memproses"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(status(&pool, one).await.0, "DONE");

    // banyak job + dua worker bersamaan: tiap job tepat sekali
    calls.store(0, Ordering::SeqCst);
    for _ in 0..30 {
        enqueue(
            &pool,
            "TEST_JOB",
            &json!({}),
            Utc::now() - Duration::seconds(1),
            None,
        )
        .await
        .unwrap();
    }
    let (a, b) = tokio::join!(w1.run_once(), w2.run_once());
    let (a, b) = (a.unwrap(), b.unwrap());
    assert_eq!(a.done + b.done, 30);
    assert_eq!(calls.load(Ordering::SeqCst), 30);
    let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE status <> 'DONE'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(pending, 0);
}

/// Job yang belum jatuh tempo tidak diambil.
#[sqlx::test(migrations = "../../migrations")]
async fn future_jobs_are_not_claimed(pool: PgPool) {
    let mut r = Runner::new(pool.clone());
    r.register("TEST_JOB", |_| async { Ok(()) });
    let id = enqueue(
        &pool,
        "TEST_JOB",
        &json!({}),
        Utc::now() + Duration::hours(1),
        None,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r.run_once().await.unwrap().done, 0);
    assert_eq!(status(&pool, id).await.0, "PENDING");
}

/// platform-foundation-N09: gagal 8 kali -> FAILED, last_error terisi, metrik dead-letter naik; retry eksponensial.
#[sqlx::test(migrations = "../../migrations")]
async fn n09_eight_failures_go_to_dead_letter(pool: PgPool) {
    let clock = Arc::new(FixedClock::new(Utc::now()));
    let mut r = Runner::with_clock(pool.clone(), clock.clone());
    r.register("FLAKY", |_| async { Err("gagal terus".to_string()) });
    let id = enqueue(
        &pool,
        "FLAKY",
        &json!({}),
        Utc::now() - Duration::seconds(1),
        None,
    )
    .await
    .unwrap()
    .unwrap();

    for attempt in 1..=7 {
        let rep = r.run_once().await.unwrap();
        assert_eq!((rep.retried, rep.failed), (1, 0), "percobaan {attempt}");
        let (st, attempts, err) = status(&pool, id).await;
        assert_eq!((st.as_str(), attempts), ("PENDING", attempt));
        assert_eq!(err.as_deref(), Some("gagal terus"));
        // belum jatuh tempo sebelum jeda backoff lewat: putaran segera tidak mengambilnya
        assert_eq!(r.run_once().await.unwrap(), Default::default());
        clock.advance(Duration::hours(2));
    }
    let rep = r.run_once().await.unwrap();
    assert_eq!((rep.retried, rep.failed), (0, 1));
    let (st, attempts, err) = status(&pool, id).await;
    assert_eq!((st.as_str(), attempts), ("FAILED", 8));
    assert_eq!(err.as_deref(), Some("gagal terus"));
    assert_eq!(r.dead_letters.load(Ordering::Relaxed), 1);

    // FAILED tidak diambil lagi
    clock.advance(Duration::days(1));
    assert_eq!(r.run_once().await.unwrap(), Default::default());
}

/// Jenis job tanpa handler langsung FAILED dengan `UNKNOWN_JOB_TYPE` (notifications-worker N05 menggantikan
/// perilaku retry lama): tercatat, bukan hilang diam-diam.
#[sqlx::test(migrations = "../../migrations")]
async fn unknown_job_type_is_recorded_as_failure(pool: PgPool) {
    let r = Runner::new(pool.clone());
    let id = enqueue(
        &pool,
        "TAK_DIKENAL",
        &json!({}),
        Utc::now() - Duration::seconds(1),
        None,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r.run_once().await.unwrap().failed, 1);
    let (st, _, err) = status(&pool, id).await;
    assert_eq!(st, "FAILED");
    assert_eq!(err.as_deref(), Some("UNKNOWN_JOB_TYPE"));
}

/// Job RUNNING yang macet (worker mati) dikembalikan ke antrean lalu diproses.
#[sqlx::test(migrations = "../../migrations")]
async fn stale_running_job_is_reclaimed(pool: PgPool) {
    let mut r = Runner::new(pool.clone());
    r.register("TEST_JOB", |_| async { Ok(()) });
    let id = enqueue(
        &pool,
        "TEST_JOB",
        &json!({}),
        Utc::now() - Duration::hours(1),
        None,
    )
    .await
    .unwrap()
    .unwrap();
    sqlx::query("UPDATE jobs SET status='RUNNING', attempts=1, locked_at = now() - interval '1 hour' WHERE id=$1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(r.run_once().await.unwrap().done, 1);
    assert_eq!(status(&pool, id).await.0, "DONE");
}

/// platform-foundation-E09: dedupe_key sama -> satu baris.
#[sqlx::test(migrations = "../../migrations")]
async fn e09_same_dedupe_key_creates_one_row(pool: PgPool) {
    let at = Utc::now();
    let first = enqueue(&pool, "TEST_JOB", &json!({"n": 1}), at, Some("kunci-uji"))
        .await
        .unwrap();
    let second = enqueue(&pool, "TEST_JOB", &json!({"n": 2}), at, Some("kunci-uji"))
        .await
        .unwrap();
    assert!(first.is_some());
    assert!(second.is_none(), "job kedua tidak membuat baris");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE dedupe_key = 'kunci-uji'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
    // tanpa dedupe_key: boleh banyak
    for _ in 0..2 {
        assert!(enqueue(&pool, "TEST_JOB", &json!({}), at, None)
            .await
            .unwrap()
            .is_some());
    }
}

/// SKIP LOCKED: job yang sedang dikunci worker lain dilewati tanpa menunggu; job lain tetap diproses.
#[sqlx::test(migrations = "../../migrations")]
async fn locked_job_is_skipped_without_blocking(pool: PgPool) {
    let mut r = Runner::new(pool.clone());
    r.register("TEST_JOB", |_| async { Ok(()) });
    let past = Utc::now() - Duration::seconds(5);
    let locked = enqueue(&pool, "TEST_JOB", &json!({}), past, None)
        .await
        .unwrap()
        .unwrap();
    let free = enqueue(
        &pool,
        "TEST_JOB",
        &json!({}),
        past + Duration::seconds(1),
        None,
    )
    .await
    .unwrap()
    .unwrap();

    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE")
        .bind(locked)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let rep = tokio::time::timeout(std::time::Duration::from_secs(2), r.run_once())
        .await
        .expect("run_once tidak boleh menunggu baris yang dikunci")
        .unwrap();
    assert_eq!(rep.done, 1);
    assert_eq!(status(&pool, free).await.0, "DONE");
    assert_eq!(status(&pool, locked).await.0, "PENDING");
    tx.rollback().await.unwrap();
}
