//! notifications-worker 3.3 (M03): render template standar dan pemindaian tanpa PIN/nomor pembeli.

mod common;

use common::{order_id, seed_order_with_items, seed_parties, seed_seller_channels};
use db::order_notify;
use sqlx::PgPool;
use uuid::Uuid;

const APP: &str = "https://app.daridanke.id";

#[sqlx::test(migrations = "../../migrations")]
async fn order_baru_penjual_renders_required_fields_and_nothing_sensitive(pool: PgPool) {
    seed_parties(&pool).await;
    seed_seller_channels(&pool).await;
    seed_order_with_items(&pool, 1, "PENDING_SELLER", 3).await;
    let oid: Uuid = order_id(1).parse().unwrap();
    let mut conn = pool.acquire().await.unwrap();
    order_notify::order_created(&mut conn, oid, APP)
        .await
        .unwrap();

    let (template, params): (String, serde_json::Value) = sqlx::query_as(
        "SELECT template, params FROM notification_outbox WHERE channel='WHATSAPP' AND order_id=$1",
    )
    .bind(oid)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(template, "order_baru_penjual");
    let text = order_notify::render(&mut conn, &template, &params)
        .await
        .unwrap()
        .unwrap();
    let short: String = sqlx::query_scalar("SELECT short_code FROM orders WHERE id=$1")
        .bind(oid)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert!(text.contains("DDK-20261203-0001"), "{text}");
    assert!(text.contains("3 item"), "{text}");
    assert!(text.contains("total tunai Rp30.000"), "{text}");
    assert!(text.contains("jarak 1,2 km"), "{text}");
    assert!(text.contains(&format!("{APP}/o/{short}")), "{text}");
    assert!(text.contains("Respons sebelum"), "{text}");
    // M03: tidak ada PIN, nomor pembeli, atau alamat di teks maupun parameter manapun di outbox
    assert!(
        !text.contains("6281200000001") && !text.contains("081200000001"),
        "{text}"
    );
    let all: Vec<serde_json::Value> =
        sqlx::query_scalar("SELECT params FROM notification_outbox WHERE order_id=$1")
            .bind(oid)
            .fetch_all(&mut *conn)
            .await
            .unwrap();
    for p in &all {
        domain::wa_template::scan_params(p).unwrap();
        let s = p.to_string();
        assert!(!s.contains("+62812") && !s.contains("Jl. Mawar"), "{s}");
    }
    // FCM/WEBPUSH hanya membawa order_id, status, version
    let fcm: serde_json::Value = sqlx::query_scalar(
        "SELECT params FROM notification_outbox WHERE channel='FCM' AND order_id=$1",
    )
    .bind(oid)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    let mut keys: Vec<_> = fcm.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["order_id", "status", "version"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn every_seeded_template_renders_with_its_own_examples(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM wa_templates")
        .fetch_all(&mut *conn)
        .await
        .unwrap();
    assert_eq!(names.len(), 10);
    for n in names {
        let text = order_notify::render_example(&mut conn, &n).await.unwrap();
        assert!(!text.contains("{{"), "{n}: {text}");
    }
}
