//! store-onboarding-kyc E03: dua pesanan beruntun lewat batas respons menutup toko dan menandai peringatan.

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

async fn setup(pool: &PgPool, orders_n: u32) -> Runner {
    seed_parties(pool).await;
    seed_seller_channels(pool).await;
    sqlx::query("UPDATE stores SET is_open_manual = true")
        .execute(pool)
        .await
        .unwrap();
    let mut latest: DateTime<Utc> = Utc::now();
    for n in 1..=orders_n {
        seed_order_with_items(pool, n, "PENDING_SELLER", 1).await;
        let oid: Uuid = order_id(n).parse().unwrap();
        let created: DateTime<Utc> =
            sqlx::query_scalar("SELECT created_at FROM orders WHERE id = $1")
                .bind(oid)
                .fetch_one(pool)
                .await
                .unwrap();
        let mut conn = pool.acquire().await.unwrap();
        schedule_seller_timers(&mut conn, oid, created, 600)
            .await
            .unwrap();
        latest = latest.max(created);
    }
    let clock = Arc::new(FixedClock::new(latest + Duration::seconds(601)));
    let mut runner = Runner::with_clock(pool.clone(), clock.clone());
    orders::register(
        &mut runner,
        Arc::new(OrderCtx {
            pool: pool.clone(),
            clock,
            app_url: APP.into(),
            redis: None,
        }),
    );
    runner
}

async fn store(pool: &PgPool) -> (bool, bool, i32) {
    sqlx::query_as(
        "SELECT is_open_manual, auto_closed_at IS NOT NULL, consecutive_missed_orders FROM stores",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn e03_dua_pesanan_terlewat_menutup_toko(pool: PgPool) {
    let runner = setup(&pool, 2).await;
    runner.run_once().await.unwrap();
    let cancelled: i64 =
        sqlx::query_scalar("SELECT count(*) FROM orders WHERE status = 'AUTO_CANCELLED'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(cancelled, 2);
    // ambang bawaan 2: toko tutup, peringatan tercatat, penghitung kembali 0
    assert_eq!(store(&pool).await, (false, true, 0));
}

#[sqlx::test(migrations = "../../migrations")]
async fn satu_pesanan_terlewat_belum_menutup_toko(pool: PgPool) {
    let runner = setup(&pool, 1).await;
    runner.run_once().await.unwrap();
    assert_eq!(store(&pool).await, (true, false, 1));
}

/// SEL-STO-05: nomor staf ikut menerima WA pesanan baru; tanpa data pembeli.
#[sqlx::test(migrations = "../../migrations")]
async fn staf_ikut_menerima_wa_pesanan_baru(pool: PgPool) {
    seed_parties(&pool).await;
    seed_seller_channels(&pool).await;
    seed_order_with_items(&pool, 1, "PENDING_SELLER", 1).await;
    sqlx::query(
        "INSERT INTO store_notify_phones (store_id, phone_e164) SELECT id, '+6281399990001' FROM stores",
    )
    .execute(&pool)
    .await
    .unwrap();
    let oid: Uuid = order_id(1).parse().unwrap();
    let mut conn = pool.acquire().await.unwrap();
    db::order_notify::order_created(&mut conn, oid, APP)
        .await
        .unwrap();
    let to: Vec<String> = sqlx::query_scalar(
        "SELECT to_address FROM notification_outbox WHERE channel = 'WHATSAPP' ORDER BY to_address",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(to.len(), 2, "{to:?}");
    assert!(to.contains(&"+6281399990001".to_string()));
}
