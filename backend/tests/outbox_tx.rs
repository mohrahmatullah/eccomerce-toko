//! notifications-worker 3.1: outbox transaksional (rollback ikut) dan penolakan parameter sensitif.

mod common;

use common::{order_id, seed_order_with_items, seed_parties, seed_seller_channels};
use db::order_notify;
use db::outbox::{self, Channel, NewOutbox, OutboxError};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

const APP: &str = "https://app.daridanke.id";

async fn count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM notification_outbox")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn e05_rollback_removes_outbox_rows(pool: PgPool) {
    seed_parties(&pool).await;
    seed_seller_channels(&pool).await;
    seed_order_with_items(&pool, 1, "PENDING_SELLER", 3).await;
    let oid: Uuid = order_id(1).parse().unwrap();

    let mut tx = pool.begin().await.unwrap();
    order_notify::order_created(&mut tx, oid, APP)
        .await
        .unwrap();
    let inside: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notification_outbox WHERE order_id=$1")
            .bind(oid)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert_eq!(inside, 3, "WA + FCM + WEBPUSH di dalam transaksi");
    tx.rollback().await.unwrap();
    assert_eq!(count(&pool).await, 0, "rollback membuang outbox");

    let mut tx = pool.begin().await.unwrap();
    order_notify::order_created(&mut tx, oid, APP)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(count(&pool).await, 3);
    let chans: Vec<String> =
        sqlx::query_scalar("SELECT channel::text FROM notification_outbox ORDER BY channel::text")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(chans, ["FCM", "WEBPUSH", "WHATSAPP"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn sensitive_params_are_rejected_before_insert(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    for bad in [
        json!({"pin": "482915"}),
        json!({"catatan": "hubungi +6281234567890"}),
        json!({"x": {"token": "abc"}}),
    ] {
        let r = outbox::enqueue(
            &mut conn,
            &NewOutbox {
                channel: Channel::Whatsapp,
                to_user_id: None,
                to_address: "+628111000001".into(),
                order_id: None,
                template: "order_baru_penjual".into(),
                params: bad,
            },
        )
        .await;
        assert!(matches!(r, Err(OutboxError::SensitiveParams(_))), "{r:?}");
    }
    drop(conn);
    assert_eq!(count(&pool).await, 0);
}
