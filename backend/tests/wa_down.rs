//! notifications-worker 3.7 (E04, E05): pengirim outbox, degradasi saat WhatsApp mati, opt-out STOP.

mod common;
#[path = "../crates/integrations/tests/support.rs"]
mod support;

use chrono::{DateTime, Duration, Utc};
use common::{
    order_id, seed_order_with_items, seed_parties, seed_seller_channels, SELLER, SELLER_FCM,
};
use integrations::fcm::{FcmClient, FcmConfig};
use integrations::webpush::{VapidKeys, WebPushClient};
use integrations::whatsapp::{WaClient, WaConfig};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;
use worker::handlers::outbox_sender::{send_due, OutboxCtx, Senders};
use worker::{Clock, FixedClock};

const APP: &str = "https://app.daridanke.id";

struct Fx {
    ctx: OutboxCtx,
    clock: Arc<FixedClock>,
    wa: support::Stub,
    fcm: support::Stub,
    push: support::Stub,
}

async fn setup(pool: &PgPool, wa_status: u16, fcm: (u16, &'static str)) -> Fx {
    seed_parties(pool).await;
    seed_seller_channels(pool).await;
    seed_order_with_items(pool, 1, "PENDING_SELLER", 1).await;
    let wa = support::spawn(move |_| {
        if wa_status == 200 {
            (200, r#"{"messages":[{"id":"wamid.X"}]}"#.into())
        } else {
            (wa_status, "{}".into())
        }
    })
    .await;
    let fcm_stub = support::spawn(move |_| (fcm.0, fcm.1.into())).await;
    let push = support::spawn(|_| (201, String::new())).await;
    sqlx::query("UPDATE web_push_subscriptions SET endpoint = $1")
        .bind(format!("{}/push/1", push.base))
        .execute(pool)
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    db::order_notify::order_created(&mut conn, order_id(1).parse().unwrap(), APP)
        .await
        .unwrap();
    let clock = Arc::new(FixedClock::new(Utc::now()));
    let ctx = OutboxCtx {
        pool: pool.clone(),
        clock: clock.clone(),
        senders: Senders {
            wa: Some(WaClient::new(WaConfig {
                base_url: wa.base.clone(),
                phone_number_id: "PNID".into(),
                access_token: "t".into(),
            })),
            fcm: Some(FcmClient::new(FcmConfig {
                base_url: fcm_stub.base.clone(),
                project_id: "p".into(),
                access_token: "t".into(),
            })),
            push: Some(WebPushClient::new_allowing_any_endpoint_for_tests(
                VapidKeys::generate_for_tests(),
            )),
        },
    };
    Fx {
        ctx,
        clock,
        wa,
        fcm: fcm_stub,
        push,
    }
}

async fn row(
    pool: &PgPool,
    channel: &str,
) -> (String, i32, Option<String>, Option<String>, DateTime<Utc>) {
    sqlx::query_as(
        "SELECT status::text, attempts, error_code, provider_message_id, next_attempt_at \
         FROM notification_outbox WHERE channel = $1::notif_channel ORDER BY created_at LIMIT 1",
    )
    .bind(channel)
    .fetch_one(pool)
    .await
    .unwrap()
}

const FCM_OK: &str = r#"{"name":"projects/p/messages/1"}"#;

#[sqlx::test(migrations = "../../migrations")]
async fn c01_all_channels_sent_with_provider_ids(pool: PgPool) {
    let fx = setup(&pool, 200, (200, FCM_OK)).await;
    assert_eq!(send_due(&fx.ctx).await.unwrap(), 3);
    let wa = row(&pool, "WHATSAPP").await;
    assert_eq!((wa.0.as_str(), wa.3.as_deref()), ("SENT", Some("wamid.X")));
    assert_eq!(row(&pool, "FCM").await.0, "SENT");
    assert_eq!(row(&pool, "WEBPUSH").await.0, "SENT");
    // payload alarm: channel new_order_alarm, data hanya order_id/status/version
    let body: serde_json::Value =
        serde_json::from_slice(&fx.fcm.requests.lock().unwrap()[0].body).unwrap();
    assert_eq!(
        body["message"]["android"]["notification"]["channel_id"],
        "new_order_alarm"
    );
    let keys: Vec<&String> = body["message"]["data"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(keys.len(), 3);
    // WA: parameter berurutan sesuai template, tanpa nomor pembeli
    let wa_body = String::from_utf8(fx.wa.requests.lock().unwrap()[0].body.to_vec()).unwrap();
    assert!(wa_body.contains("order_baru_penjual") && wa_body.contains("Rp30.000"));
    assert_eq!(fx.push.requests.lock().unwrap().len(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn e05_wa_down_still_sends_fcm_and_schedules_retry(pool: PgPool) {
    let fx = setup(&pool, 500, (200, FCM_OK)).await;
    send_due(&fx.ctx).await.unwrap();
    let wa = row(&pool, "WHATSAPP").await;
    assert_eq!(
        (wa.0.as_str(), wa.1, wa.2.as_deref()),
        ("FAILED", 1, Some("HTTP_500"))
    );
    assert!(wa.4 > fx.clock.now(), "retry terjadwal");
    assert_eq!(row(&pool, "FCM").await.0, "SENT");
    let snap = worker::metrics::snapshot(&pool).await.unwrap();
    assert!(snap.wa_failure_ratio > 0.0);

    // belum jatuh tempo -> tidak dikirim ulang; setelah jeda -> dicoba lagi
    assert_eq!(send_due(&fx.ctx).await.unwrap(), 0);
    fx.clock.advance(Duration::seconds(6));
    assert_eq!(send_due(&fx.ctx).await.unwrap(), 1);
    assert_eq!(row(&pool, "WHATSAPP").await.1, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn retries_stop_after_eight_attempts(pool: PgPool) {
    let fx = setup(&pool, 500, (200, FCM_OK)).await;
    for _ in 0..12 {
        send_due(&fx.ctx).await.unwrap();
        fx.clock.advance(Duration::hours(2));
    }
    let wa = row(&pool, "WHATSAPP").await;
    assert_eq!((wa.0.as_str(), wa.1), ("FAILED", 8));
    let calls = fx.wa.requests.lock().unwrap().len();
    assert_eq!(calls, 8);
}

#[sqlx::test(migrations = "../../migrations")]
async fn e04_stop_cancels_non_auth_wa_but_not_otp(pool: PgPool) {
    let fx = setup(&pool, 200, (200, FCM_OK)).await;
    sqlx::query(
        "INSERT INTO wa_opt_outs (phone_hash) SELECT sha256(convert_to(phone_e164,'UTF8')) FROM users WHERE id=$1::uuid",
    )
    .bind(SELLER)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO notification_outbox (id, channel, to_user_id, to_address, template, params) \
         SELECT $2, 'WHATSAPP', id, phone_e164, 'otp_verifikasi', '{\"kode\":\"123456\"}'::jsonb FROM users WHERE id=$1::uuid",
    )
    .bind(SELLER)
    .bind(Uuid::new_v4())
    .execute(&pool)
    .await
    .unwrap();
    fx.clock.advance(Duration::seconds(2)); // baris OTP disisipkan setelah jam dibuat
    send_due(&fx.ctx).await.unwrap();
    let st: Vec<(String, String)> = sqlx::query_as(
        "SELECT template, status::text FROM notification_outbox WHERE channel='WHATSAPP' ORDER BY template",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        st,
        [
            ("order_baru_penjual".into(), "CANCELLED".into()),
            ("otp_verifikasi".into(), "SENT".into())
        ]
    );
    assert_eq!(
        fx.wa.requests.lock().unwrap().len(),
        1,
        "hanya OTP yang dikirim"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn unregistered_fcm_token_is_cleared_and_not_retried(pool: PgPool) {
    let fx = setup(
        &pool,
        200,
        (404, r#"{"error":{"status":"UNREGISTERED","message":"x"}}"#),
    )
    .await;
    send_due(&fx.ctx).await.unwrap();
    let f = row(&pool, "FCM").await;
    assert_eq!(
        (f.0.as_str(), f.1, f.2.as_deref()),
        ("FAILED", 8, Some("UNREGISTERED"))
    );
    let tok: Option<String> =
        sqlx::query_scalar("SELECT fcm_token FROM devices WHERE fcm_token IS NOT NULL")
            .fetch_optional(&pool)
            .await
            .unwrap();
    assert_eq!(tok, None, "token {SELLER_FCM} dihapus");
}

#[sqlx::test(migrations = "../../migrations")]
async fn gone_web_push_subscription_is_deleted(pool: PgPool) {
    let fx = setup(&pool, 200, (200, FCM_OK)).await;
    // ganti stub push dengan 410
    let gone = support::spawn(|_| (410, String::new())).await;
    sqlx::query("UPDATE web_push_subscriptions SET endpoint = $1")
        .bind(format!("{}/push/1", gone.base))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE notification_outbox SET to_address = $1 WHERE channel='WEBPUSH'")
        .bind(format!("{}/push/1", gone.base))
        .execute(&pool)
        .await
        .unwrap();
    send_due(&fx.ctx).await.unwrap();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM web_push_subscriptions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}
