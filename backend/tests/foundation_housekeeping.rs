//! Change platform-foundation, tugas 4.2: housekeeping dengan jam yang dapat dimajukan (C13, E10).

mod common;

use chrono::{Duration, TimeZone, Utc};
use sqlx::PgPool;
use std::sync::Arc;
use worker::handlers::housekeeping;
use worker::queue::enqueue;
use worker::{Clock, FixedClock, Runner};

fn t0() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 15, 8, 0, 0).unwrap()
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

/// Pembeli dari `common::seed_parties` plus satu perangkat (FK refresh_tokens).
async fn seed_user(pool: &PgPool) -> (uuid::Uuid, uuid::Uuid) {
    common::seed_parties(pool).await;
    let user: uuid::Uuid = common::BUYER.parse().unwrap();
    let device = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg)
         VALUES ($1,$2,'fp-uji','android','com.daridanke.buyer')",
    )
    .bind(device)
    .bind(user)
    .execute(pool)
    .await
    .unwrap();
    (user, device)
}

/// platform-foundation-C13: OTP dan token kedaluwarsa terhapus, yang aktif tetap, dengan jam dimajukan.
#[sqlx::test(migrations = "../../migrations")]
async fn c13_purges_expired_otp_and_tokens_only(pool: PgPool) {
    let clock = Arc::new(FixedClock::new(t0()));
    let (user, device) = seed_user(&pool).await;

    for (i, mins) in [-10i64, 10].into_iter().enumerate() {
        sqlx::query(
            "INSERT INTO otp_requests (id, phone_e164, role, purpose, code_hash, expires_at)
             VALUES ($1, '+6281200000001', 'BUYER', 'LOGIN_NEW_DEVICE', '\\x00', $2)",
        )
        .bind(uuid::Uuid::new_v4())
        .bind(t0() + Duration::minutes(mins))
        .execute(&pool)
        .await
        .unwrap_or_else(|e| panic!("seed otp {i}: {e}"));
        sqlx::query(
            "INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at)
             VALUES ($1,$2,$3,$4,$5,'buyer',$6)",
        )
        .bind(uuid::Uuid::new_v4())
        .bind(user)
        .bind(device)
        .bind(uuid::Uuid::new_v4())
        .bind(uuid::Uuid::new_v4().as_bytes().to_vec())
        .bind(t0() + Duration::minutes(mins))
        .execute(&pool)
        .await
        .unwrap();
    }

    assert_eq!(
        housekeeping::purge_expired_otp(&pool, clock.now())
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        housekeeping::purge_expired_tokens(&pool, clock.now())
            .await
            .unwrap(),
        1
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM otp_requests").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM refresh_tokens").await, 1);

    // majukan jam 1 jam: sisanya juga kedaluwarsa
    clock.advance(Duration::hours(1));
    assert_eq!(
        housekeeping::purge_expired_otp(&pool, clock.now())
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        housekeeping::purge_expired_tokens(&pool, clock.now())
            .await
            .unwrap(),
        1
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM otp_requests").await, 0);
    assert_eq!(count(&pool, "SELECT count(*) FROM refresh_tokens").await, 0);
}

/// Handler terdaftar di runner dan dijalankan lewat antrean job (tipe job FRD).
#[sqlx::test(migrations = "../../migrations")]
async fn standard_handlers_run_through_the_queue(pool: PgPool) {
    let clock = Arc::new(FixedClock::new(t0()));
    let mut runner = Runner::with_clock(pool.clone(), clock.clone());
    housekeeping::register(&mut runner, clock.clone());
    sqlx::query(
        "INSERT INTO otp_requests (id, phone_e164, role, purpose, code_hash, expires_at)
         VALUES ($1, '+6281200000002', 'BUYER', 'LOGIN_NEW_DEVICE', '\\x00', $2)",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(t0() - Duration::minutes(1))
    .execute(&pool)
    .await
    .unwrap();
    enqueue(
        &pool,
        "PURGE_EXPIRED_OTP",
        &serde_json::json!({}),
        t0(),
        None,
    )
    .await
    .unwrap();
    assert_eq!(runner.run_once().await.unwrap().done, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM otp_requests").await, 0);
}

/// Penjadwalan harian idempoten: dua kali pada hari yang sama tidak menggandakan job.
#[sqlx::test(migrations = "../../migrations")]
async fn daily_schedule_is_deduplicated(pool: PgPool) {
    let first = housekeeping::ensure_scheduled(&pool, t0()).await.unwrap();
    let again = housekeeping::ensure_scheduled(&pool, t0() + Duration::hours(3))
        .await
        .unwrap();
    assert_eq!(
        first, 5,
        "OTP, token, media yatim, arsip log, peluruhan strike"
    );
    assert_eq!(again, 0);
    let next_day = housekeeping::ensure_scheduled(&pool, t0() + Duration::days(1))
        .await
        .unwrap();
    assert_eq!(next_day, 5);
}

/// platform-foundation-E10: arsip log memajukan jam 13 bulan: log lama terarsip, bukti sengketa 23 bulan tetap.
#[sqlx::test(migrations = "../../migrations")]
async fn e10_archive_keeps_dispute_evidence_within_retention(pool: PgPool) {
    let (user, _) = seed_user(&pool).await;
    // dua log GPS: 13 bulan dan 1 bulan lalu
    for months in [13i64, 1] {
        sqlx::query("INSERT INTO gps_integrity_events (user_id, event, created_at) VALUES ($1,'MOCK_FLAG',$2)")
            .bind(user)
            .bind(t0() - Duration::days(30 * months))
            .execute(&pool)
            .await
            .unwrap();
    }
    // bukti sengketa berumur 23 bulan
    let evidence_at = t0() - Duration::days(30 * 23);
    let media = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes, created_at)
         VALUES ($1,$2,'DISPUTE_PHOTO','k/uji','image/jpeg',10,$3)",
    )
    .bind(media)
    .bind(user)
    .bind(evidence_at)
    .execute(&pool)
    .await
    .unwrap();
    let evidence_row = dispute_with_evidence(&pool, user, media, evidence_at).await;

    let archived = housekeeping::archive_logs(&pool, t0(), 12).await.unwrap();
    assert_eq!(archived, 1, "hanya log > 12 bulan");
    assert_eq!(
        count(&pool, "SELECT count(*) FROM gps_integrity_events").await,
        1
    );
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM dispute_evidence WHERE id = $1")
        .bind(evidence_row)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kept, 1, "bukti sengketa 23 bulan tidak boleh terhapus");
    // juga setelah jam dimajukan sampai bukti berumur > 12 bulan: job arsip tidak menyentuh bukti
    housekeeping::archive_logs(&pool, t0() + Duration::days(60), 12)
        .await
        .unwrap();
    assert_eq!(
        count(&pool, "SELECT count(*) FROM dispute_evidence").await,
        1
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM media_files").await, 1);
}

async fn dispute_with_evidence(
    pool: &PgPool,
    user: uuid::Uuid,
    media: uuid::Uuid,
    at: chrono::DateTime<Utc>,
) -> uuid::Uuid {
    common::exec(pool, &common::order_sql(1, "DELIVERED_PAID"))
        .await
        .unwrap();
    let order_id: uuid::Uuid = "00000000-0000-0000-0001-000000000001".parse().unwrap();
    let dispute = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO disputes (id, order_id, opened_by, reason, description, requested_amount, status, seller_deadline_at)
         VALUES ($1,$2,$3,'NOT_RECEIVED','Barang tidak pernah sampai ke alamat',1000,'OPEN', now())",
    )
    .bind(dispute)
    .bind(order_id)
    .bind(user)
    .execute(pool)
    .await
    .unwrap();
    let id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dispute_evidence (id, dispute_id, submitted_by, media_id, side, created_at)
         VALUES ($1,$2,$3,$4,'BUYER',$5)",
    )
    .bind(id)
    .bind(dispute)
    .bind(user)
    .bind(media)
    .bind(at)
    .execute(pool)
    .await
    .unwrap();
    id
}
