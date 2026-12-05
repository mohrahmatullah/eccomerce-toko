//! notifications-worker 3.6 (E06): WA ke pembeli hanya bila `buyer_profiles.wa_notify=true`; FCM tetap utama.

mod common;

use common::{order_id, seed_order_with_items, seed_parties, BUYER};
use sqlx::PgPool;

async fn setup(pool: &PgPool, wa_notify: bool) {
    seed_parties(pool).await;
    seed_order_with_items(pool, 1, "ACCEPTED", 1).await;
    sqlx::query("INSERT INTO buyer_profiles (user_id, wa_notify) VALUES ($1::uuid, $2)")
        .bind(BUYER)
        .bind(wa_notify)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, fcm_token) \
         VALUES (gen_random_uuid(), $1::uuid, 'fp-b', 'android', 'com.daridanke.buyer', 'fcm-buyer-1')",
    )
    .bind(BUYER)
    .execute(pool)
    .await
    .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    db::order_notify::buyer_status(&mut conn, order_id(1).parse().unwrap(), "diterima penjual")
        .await
        .unwrap();
}

async fn channels(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT channel::text FROM notification_outbox ORDER BY channel::text")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn e06_wa_off_creates_only_fcm(pool: PgPool) {
    setup(&pool, false).await;
    assert_eq!(channels(&pool).await, ["FCM"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn wa_on_adds_whatsapp_next_to_fcm(pool: PgPool) {
    setup(&pool, true).await;
    assert_eq!(channels(&pool).await, ["FCM", "WHATSAPP"]);
}
