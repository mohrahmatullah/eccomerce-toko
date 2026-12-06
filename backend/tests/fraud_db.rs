//! fraud-reputation 1.1, 1.2, 3.1-3.3, 3.5, 3.7, 3.12, 3.13: migrasi, port strike transaksional, efek
//! pembeli/penjual, job dan reset pada database nyata.

mod common;

use chrono::{DateTime, Duration, TimeZone, Utc};
use common::*;
use db::fraud::{self, NewStrike};
use sqlx::PgPool;
use uuid::Uuid;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 6, 10, 0, 0).unwrap()
}
fn buyer() -> Uuid {
    BUYER.parse().unwrap()
}
fn seller() -> Uuid {
    SELLER.parse().unwrap()
}

async fn setup(pool: &PgPool) {
    seed_parties(pool).await;
    exec(
        pool,
        &format!("INSERT INTO buyer_profiles (user_id) VALUES ('{BUYER}')"),
    )
    .await
    .unwrap();
    exec(
        pool,
        &format!("UPDATE users SET status='ACTIVE' WHERE id IN ('{BUYER}','{SELLER}')"),
    )
    .await
    .unwrap();
    exec(
        pool,
        &format!("UPDATE stores SET status='ACTIVE' WHERE id='{STORE}'"),
    )
    .await
    .unwrap();
}

async fn add(pool: &PgPool, target: &str, user: Uuid, n: usize, at: DateTime<Utc>) {
    let mut c = pool.acquire().await.unwrap();
    for _ in 0..n {
        fraud::strike(
            &mut c,
            &NewStrike {
                target,
                user_id: user,
                order_id: None,
                code: "BUYER_NO_SHOW",
                note: None,
                expiry_days: 90,
            },
            at,
        )
        .await
        .unwrap();
    }
}

async fn scalar_i(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn migration_adds_columns_tables_and_settings(pool: PgPool) {
    for (t, c) in [
        ("strikes", "cancelled_at"),
        ("strikes", "cancel_reason"),
        ("stores", "demoted"),
    ] {
        let n = scalar_i(&pool, &format!("SELECT count(*) FROM information_schema.columns WHERE table_name='{t}' AND column_name='{c}'")).await;
        assert_eq!(n, 1, "{t}.{c}");
    }
    for t in ["fraud_flags", "account_appeals"] {
        assert_eq!(
            scalar_i(
                &pool,
                &format!("SELECT count(*) FROM information_schema.tables WHERE table_name='{t}'")
            )
            .await,
            1
        );
    }
    let keys = [
        "strike_threshold_blacklist",
        "cod_ban_days",
        "strike_window_days",
        "buyer_suspend_days",
        "seller_demote_ratio_pct",
        "seller_demote_min_orders",
        "seller_demote_window_days",
        "seller_strike_warn_threshold",
        "seller_strike_suspend_threshold",
        "regular_min_orders",
        "trusted_min_orders",
        "trusted_min_avg_rating_x10",
        "pattern_cancel_per_device_24h",
        "pattern_accounts_per_device",
        "pattern_repeat_store_cancel",
        "mock_gps_strike_incidents",
    ];
    for k in keys {
        assert_eq!(
            scalar_i(
                &pool,
                &format!("SELECT count(*) FROM system_settings WHERE key='{k}'")
            )
            .await,
            1,
            "{k}"
        );
    }
    // fraud_flags: satu flag terbuka per (kind, subject)
    exec(&pool, "INSERT INTO fraud_flags (id, kind, subject_type, subject_id) VALUES (gen_random_uuid(), 'X','USER','1')").await.unwrap();
    assert_eq!(
        code(exec(&pool, "INSERT INTO fraud_flags (id, kind, subject_type, subject_id) VALUES (gen_random_uuid(), 'X','USER','1')").await),
        UNIQUE_VIOLATION
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn settings_have_valid_defaults_and_ranges(pool: PgPool) {
    let v = |k: &'static str| {
        let pool = pool.clone();
        async move {
            let j: serde_json::Value =
                sqlx::query_scalar("SELECT value FROM system_settings WHERE key=$1")
                    .bind(k)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            j.as_i64().unwrap()
        }
    };
    assert!(v("strike_threshold_cod_ban").await < v("strike_threshold_suspend").await);
    assert!(v("strike_threshold_suspend").await < v("strike_threshold_blacklist").await);
    assert!(v("seller_strike_warn_threshold").await < v("seller_strike_suspend_threshold").await);
    assert!(v("regular_min_orders").await < v("trusted_min_orders").await);
    for k in [
        "strike_threshold_blacklist",
        "cod_ban_days",
        "seller_demote_ratio_pct",
        "trusted_min_orders",
    ] {
        assert!(
            domain::settings_schema::validate(k, &serde_json::json!(-1)).is_err(),
            "{k}"
        );
        assert!(
            domain::settings_schema::validate(k, &serde_json::json!("x")).is_err(),
            "{k}"
        );
    }
    assert!(domain::settings_schema::validate("cod_ban_days", &serde_json::json!(7)).is_ok());
}

#[sqlx::test(migrations = "../../migrations")]
async fn strike_and_effects_roll_back_together(pool: PgPool) {
    setup(&pool).await;
    let mut tx = pool.begin().await.unwrap();
    for _ in 0..3 {
        fraud::strike(
            &mut tx,
            &NewStrike {
                target: "BUYER",
                user_id: buyer(),
                order_id: None,
                code: "X",
                note: None,
                expiry_days: 90,
            },
            t0(),
        )
        .await
        .unwrap();
    }
    assert!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM buyer_profiles WHERE cod_blocked_until IS NOT NULL"
        )
        .await
            == 0
    );
    tx.rollback().await.unwrap();
    assert_eq!(scalar_i(&pool, "SELECT count(*) FROM strikes").await, 0);
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM buyer_profiles WHERE cod_blocked_until IS NOT NULL"
        )
        .await,
        0
    );
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM jobs WHERE job_type='RELEASE_COD_BAN'"
        )
        .await,
        0
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn buyer_thresholds_cod_ban_suspend_blacklist(pool: PgPool) {
    setup(&pool).await;
    add(&pool, "BUYER", buyer(), 2, t0()).await;
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM buyer_profiles WHERE cod_blocked_until IS NOT NULL"
        )
        .await,
        0
    );
    add(&pool, "BUYER", buyer(), 1, t0()).await;
    let until: DateTime<Utc> = sqlx::query_scalar("SELECT cod_blocked_until FROM buyer_profiles")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(until, t0() + Duration::days(7));
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM jobs WHERE job_type='RELEASE_COD_BAN' AND status='PENDING'"
        )
        .await,
        1
    );
    add(&pool, "BUYER", buyer(), 2, t0()).await;
    let (st, why): (String, Option<String>) =
        sqlx::query_as("SELECT status::text, status_reason FROM users WHERE id=$1")
            .bind(buyer())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (st.as_str(), why.as_deref()),
        ("SUSPENDED", Some("STRIKES_THRESHOLD"))
    );
    add(&pool, "BUYER", buyer(), 2, t0()).await;
    let st: String = sqlx::query_scalar("SELECT status::text FROM users WHERE id=$1")
        .bind(buyer())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(st, "BLACKLISTED");
}

#[sqlx::test(migrations = "../../migrations")]
async fn window_boundary_30_vs_31_days(pool: PgPool) {
    setup(&pool).await;
    // 3 strike berjarak 29 hari dari "sekarang" masih dalam jendela, 31 hari tidak.
    add(&pool, "BUYER", buyer(), 2, t0() - Duration::days(31)).await;
    add(&pool, "BUYER", buyer(), 1, t0()).await;
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM buyer_profiles WHERE cod_blocked_until IS NOT NULL"
        )
        .await,
        0,
        "31 hari di luar jendela"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn release_cod_ban_job_logic_and_decay(pool: PgPool) {
    setup(&pool).await;
    add(&pool, "BUYER", buyer(), 3, t0()).await;
    let mut c = pool.acquire().await.unwrap();
    assert_eq!(
        fraud::release_cod_ban(&mut c, buyer(), t0() + Duration::days(6))
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        fraud::release_cod_ban(&mut c, buyer(), t0() + Duration::days(7))
            .await
            .unwrap(),
        Some(true)
    );
    assert_eq!(
        fraud::release_cod_ban(&mut c, buyer(), t0() + Duration::days(8))
            .await
            .unwrap(),
        None
    );
    // strike tetap tersimpan setelah decay (tidak dihapus)
    let (b, _) = fraud::decay(&mut c, t0() + Duration::days(100))
        .await
        .unwrap();
    assert!(b >= 1);
    assert_eq!(scalar_i(&pool, "SELECT count(*) FROM strikes").await, 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn seller_warn_suspend_and_flag(pool: PgPool) {
    setup(&pool).await;
    seed_seller_channels(&pool).await;
    add(&pool, "SELLER", seller(), 2, t0()).await;
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM stores WHERE status='SUSPENDED'"
        )
        .await,
        0
    );
    add(&pool, "SELLER", seller(), 1, t0()).await;
    assert!(
        scalar_i(&pool, "SELECT count(*) FROM notification_outbox").await >= 1,
        "peringatan strike ke-3 terkirim"
    );
    add(&pool, "SELLER", seller(), 2, t0()).await;
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM stores WHERE status='SUSPENDED'"
        )
        .await,
        1
    );
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM fraud_flags WHERE kind='SELLER_SUSPENDED'"
        )
        .await,
        1
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn seller_demotion_ratio_is_strictly_greater(pool: PgPool) {
    setup(&pool).await;
    let mut c = pool.acquire().await.unwrap();
    for i in 1..=10u32 {
        let st = if i <= 3 {
            "REJECTED_BY_SELLER"
        } else {
            "COMPLETED"
        };
        exec(&pool, &order_sql(i, st)).await.unwrap();
    }
    fraud::recompute_demotion(&mut c, STORE.parse().unwrap(), Utc::now())
        .await
        .unwrap();
    assert_eq!(
        scalar_i(&pool, "SELECT count(*) FROM stores WHERE demoted").await,
        0,
        "30% persis tidak didemosi"
    );
    exec(&pool, &order_sql(11, "REJECTED_BY_SELLER"))
        .await
        .unwrap();
    fraud::recompute_demotion(&mut c, STORE.parse().unwrap(), Utc::now())
        .await
        .unwrap();
    assert_eq!(
        scalar_i(&pool, "SELECT count(*) FROM stores WHERE demoted").await,
        1
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn admin_reset_cancels_strikes_and_restores_effects(pool: PgPool) {
    setup(&pool).await;
    add(&pool, "BUYER", buyer(), 5, t0()).await;
    let mut c = pool.acquire().await.unwrap();
    let n = fraud::reset_strikes(&mut c, buyer(), seller(), "banding diterima", t0())
        .await
        .unwrap();
    assert_eq!(n, 5);
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM buyer_profiles WHERE cod_blocked_until IS NOT NULL"
        )
        .await,
        0
    );
    let st: String = sqlx::query_scalar("SELECT status::text FROM users WHERE id=$1")
        .bind(buyer())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(st, "ACTIVE");
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM strikes WHERE cancelled_at IS NOT NULL"
        )
        .await,
        5
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn flag_is_idempotent_and_mock_gps_needs_three_incidents(pool: PgPool) {
    setup(&pool).await;
    let mut c = pool.acquire().await.unwrap();
    for _ in 0..3 {
        fraud::flag(
            &mut c,
            "CANCEL_BURST_DEVICE",
            "USER",
            "u1",
            &serde_json::json!({}),
        )
        .await
        .unwrap();
    }
    assert_eq!(
        scalar_i(
            &pool,
            "SELECT count(*) FROM fraud_flags WHERE kind='CANCEL_BURST_DEVICE'"
        )
        .await,
        1
    );
    for i in 0..3 {
        exec(&pool, &format!("INSERT INTO gps_integrity_events (user_id, event, created_at) VALUES ('{BUYER}','MOCK_FLAG', '{}')", (t0() - Duration::hours(1)).to_rfc3339())).await.unwrap();
        let hit = fraud::mock_gps_incident(&pool, buyer(), t0())
            .await
            .unwrap();
        assert_eq!(hit, i == 2, "insiden ke-{}", i + 1);
    }
    assert_eq!(
        scalar_i(&pool, "SELECT count(*) FROM strikes WHERE code='MOCK_GPS'").await,
        1
    );
    // tidak ganda dalam 24 jam
    assert!(!fraud::mock_gps_incident(&pool, buyer(), t0())
        .await
        .unwrap());
}
