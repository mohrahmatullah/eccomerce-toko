//! notifications-worker 2.3 (N05): registri tipe job; tipe tak dikenal -> FAILED, job lain tetap berjalan.

use chrono::{Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use worker::queue::enqueue;
use worker::registry::{self, job_type};
use worker::Runner;

#[test]
fn registry_lists_every_required_job_type() {
    let want = [
        "AUTO_CANCEL_SELLER_TIMEOUT",
        "SELLER_REMINDER_1",
        "SELLER_REMINDER_2",
        "AUTO_CANCEL_NOT_DISPATCHED",
        "OUT_FOR_DELIVERY_OVERDUE",
        "COMPLETE_ORDER",
        "DISPUTE_SELLER_DEADLINE",
        "DISPUTE_ADMIN_SLA_ALERT",
        "REFUND_SETTLEMENT_CHECK",
        "PURGE_EXPIRED_OTP",
        "PURGE_EXPIRED_TOKENS",
        "RELEASE_COD_BAN",
        "STRIKE_DECAY",
        "FINALIZE_DELIVERY_FAILED",
        "PURGE_ORPHAN_MEDIA",
        "ANONYMISE_USER",
        "EXPORT_USER_DATA",
        "PURGE_DISPUTE_EVIDENCE",
        "PURGE_KYC",
    ];
    for t in want {
        assert!(registry::is_known(t), "{t}");
    }
    assert_eq!(registry::KNOWN_JOB_TYPES.len(), want.len());
    assert!(!registry::is_known("UNKNOWN_TYPE"));
    assert_eq!(job_type::SELLER_REMINDER_1, "SELLER_REMINDER_1");
}

#[sqlx::test(migrations = "../../migrations")]
async fn n05_unknown_type_fails_immediately_and_others_still_run(pool: PgPool) {
    let ok = Arc::new(AtomicUsize::new(0));
    let mut r = Runner::new(pool.clone());
    let okc = ok.clone();
    r.register("GOOD", move |_| {
        let okc = okc.clone();
        async move {
            okc.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    });
    let due = Utc::now() - Duration::seconds(1);
    let bad = enqueue(&pool, "UNKNOWN_TYPE", &json!({}), due, None)
        .await
        .unwrap()
        .unwrap();
    enqueue(&pool, "GOOD", &json!({}), due, None).await.unwrap();

    let before = worker::metrics::job_failed_total();
    let rep = r.run_once().await.unwrap();
    assert_eq!((rep.done, rep.failed), (1, 1));
    assert_eq!(ok.load(Ordering::SeqCst), 1);
    let (status, last_error): (String, Option<String>) =
        sqlx::query_as("SELECT status::text, last_error FROM jobs WHERE id=$1")
            .bind(bad)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(status, "FAILED");
    assert_eq!(last_error.as_deref(), Some("UNKNOWN_JOB_TYPE"));
    assert_eq!(worker::metrics::job_failed_total(), before + 1);
}

/// 6.2: tipe milik change lain terdaftar (kontrak), dapat ditimpa handler pemiliknya, dan handler
/// tiruan dipanggil dengan payload yang sama.
#[sqlx::test(migrations = "../../migrations")]
async fn owner_handlers_are_registered_and_overridable(pool: PgPool) {
    let mut r = Runner::new(pool.clone());
    registry::register_owner_placeholders(&mut r);
    let due = Utc::now() - Duration::seconds(1);
    let pending = enqueue(
        &pool,
        job_type::PURGE_EXPIRED_OTP,
        &json!({"order_id":"x"}),
        due,
        None,
    )
    .await
    .unwrap()
    .unwrap();
    r.run_once().await.unwrap();
    let (status, err): (String, Option<String>) =
        sqlx::query_as("SELECT status::text, last_error FROM jobs WHERE id=$1")
            .bind(pending)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        status, "PENDING",
        "placeholder gagal terlihat, bukan diam-diam selesai"
    );
    assert_eq!(err.as_deref(), Some("OWNER_HANDLER_PENDING"));

    let seen = Arc::new(AtomicUsize::new(0));
    let s = seen.clone();
    r.register(job_type::PURGE_EXPIRED_OTP, move |p| {
        let s = s.clone();
        async move {
            assert_eq!(p["order_id"], "x");
            s.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    });
    sqlx::query("UPDATE jobs SET run_at = now() - interval '1 second' WHERE id=$1")
        .bind(pending)
        .execute(&pool)
        .await
        .unwrap();
    r.run_once().await.unwrap();
    assert_eq!(seen.load(Ordering::SeqCst), 1);
}
