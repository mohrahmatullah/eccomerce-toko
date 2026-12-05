//! notifications-worker 2.1 (E03): 100 job jatuh tempo, dua worker bersamaan -> tiap job tepat sekali.

use chrono::{Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use worker::queue::enqueue;
use worker::Runner;

#[sqlx::test(migrations = "../../migrations")]
async fn e03_two_workers_hundred_jobs_each_exactly_once(pool: PgPool) {
    let seen: Arc<Mutex<HashMap<i64, u32>>> = Arc::default();
    let mk = || {
        let mut r = Runner::new(pool.clone());
        let seen = seen.clone();
        r.register("TEST_JOB", move |p| {
            let seen = seen.clone();
            async move {
                let n = p["n"].as_i64().unwrap();
                *seen.lock().unwrap().entry(n).or_default() += 1;
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                Ok(())
            }
        });
        r
    };
    let (w1, w2) = (mk(), mk());
    for n in 0..100 {
        enqueue(
            &pool,
            "TEST_JOB",
            &json!({ "n": n }),
            Utc::now() - Duration::seconds(1),
            None,
        )
        .await
        .unwrap();
    }
    // beberapa putaran paralel sampai tidak ada yang tersisa (batch 50 per putaran per worker)
    for _ in 0..4 {
        let (a, b) = tokio::join!(w1.run_once(), w2.run_once());
        a.unwrap();
        b.unwrap();
    }
    {
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 100, "semua job diproses");
        assert!(seen.values().all(|c| *c == 1), "tidak ada eksekusi ganda");
    }
    let running: i64 =
        sqlx::query_scalar("SELECT count(*) FROM jobs WHERE status IN ('RUNNING','PENDING')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(running, 0, "tidak ada job RUNNING/PENDING tersisa");
    let done: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE status='DONE'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(done, 100);
}
