//! notifications-worker 2.2 (N05): handler selalu gagal -> retry eksponensial 8x, lalu FAILED + metrik.

use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use worker::queue::enqueue;
use worker::{Clock, FixedClock, Runner};

#[sqlx::test(migrations = "../../migrations")]
async fn n05_handler_failing_eight_times_goes_to_dead_letter(pool: PgPool) {
    let t0 = Utc::now();
    let clock = Arc::new(FixedClock::new(t0));
    let mut r = Runner::with_clock(pool.clone(), clock.clone());
    r.register("ALWAYS_FAIL", |_| async { Err("boom".to_owned()) });
    let id = enqueue(&pool, "ALWAYS_FAIL", &json!({}), t0, None)
        .await
        .unwrap()
        .unwrap();

    let before = worker::metrics::job_failed_total();
    let mut gaps = vec![];
    for attempt in 1..=8 {
        let rep = r.run_once().await.unwrap();
        let (status, attempts, run_at, last_error): (String, i32, DateTime<Utc>, Option<String>) =
            sqlx::query_as(
                "SELECT status::text, attempts, run_at, last_error FROM jobs WHERE id=$1",
            )
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(attempts, attempt);
        assert_eq!(last_error.as_deref(), Some("boom"));
        if attempt < 8 {
            assert_eq!(status, "PENDING", "percobaan {attempt}");
            assert_eq!(rep.retried, 1);
            // Postgres membulatkan ke mikrodetik: bulatkan ke detik terdekat.
            gaps.push(Duration::seconds(
                ((run_at - clock.now()).num_milliseconds() + 500) / 1000,
            ));
            clock.advance(run_at - clock.now() + Duration::seconds(1));
        } else {
            assert_eq!(status, "FAILED");
            assert_eq!(rep.failed, 1);
        }
    }
    assert!(
        gaps.windows(2).all(|w| w[1] == w[0] * 2),
        "jeda berlipat: {gaps:?}"
    );
    assert_eq!(r.dead_letters.load(Ordering::Relaxed), 1);
    assert_eq!(worker::metrics::job_failed_total(), before + 1);
    // FAILED tidak diambil lagi
    clock.advance(Duration::days(1));
    assert_eq!(r.run_once().await.unwrap(), Default::default());
}
