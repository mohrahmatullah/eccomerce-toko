//! notifications-worker 3.4: payload FCM alarm penjual dan klien (sukses, token tidak valid).

mod support;

use integrations::fcm::{alarm_message, FcmClient, FcmConfig, SendError};
use serde_json::{json, Value};

#[test]
fn alarm_payload_has_channel_priority_and_minimal_data() {
    let m = alarm_message(
        "tok-1",
        "Pesanan baru",
        "Buka aplikasi",
        "ord-1",
        "PENDING_SELLER",
        1,
    );
    let msg = &m["message"];
    assert_eq!(msg["token"], "tok-1");
    assert_eq!(msg["android"]["priority"], "high");
    assert_eq!(
        msg["android"]["notification"]["channel_id"],
        "new_order_alarm"
    );
    // data hanya order_id, status, version (semua string menurut FCM)
    let data: Vec<_> = msg["data"].as_object().unwrap().keys().cloned().collect();
    let mut data = data;
    data.sort();
    assert_eq!(data, ["order_id", "status", "version"]);
    assert_eq!(msg["data"]["version"], "1");
    let s = m.to_string();
    assert!(!s.contains("phone") && !s.contains("pin"), "{s}");
}

fn client(base: &str) -> FcmClient {
    FcmClient::new(FcmConfig {
        base_url: base.to_owned(),
        project_id: "proj".into(),
        access_token: "oauth".into(),
    })
}

#[tokio::test]
async fn send_success_returns_message_name() {
    let stub = support::spawn(|_| {
        (
            200,
            json!({"name":"projects/proj/messages/0:1"}).to_string(),
        )
    })
    .await;
    let m = alarm_message("t", "a", "b", "o", "PENDING_SELLER", 1);
    let id = client(&stub.base).send(&m).await.unwrap();
    assert_eq!(id, "projects/proj/messages/0:1");
    let reqs = stub.requests.lock().unwrap();
    assert_eq!(reqs[0].path, "/v1/projects/proj/messages:send");
    assert_eq!(reqs[0].headers["authorization"], "Bearer oauth");
    let body: Value = serde_json::from_slice(&reqs[0].body).unwrap();
    assert_eq!(body["message"]["token"], "t");
}

#[tokio::test]
async fn unregistered_token_is_recipient_caused() {
    let stub = support::spawn(|_| {
        (
            404,
            json!({"error":{"status":"UNREGISTERED","message":"Requested entity was not found."}})
                .to_string(),
        )
    })
    .await;
    let m = alarm_message("t", "a", "b", "o", "PENDING_SELLER", 1);
    let err = client(&stub.base).send(&m).await.unwrap_err();
    assert_eq!(err.code(), "UNREGISTERED");
    assert!(!err.is_platform_cause());
    assert!(matches!(err, SendError::Provider { .. }));
}

#[tokio::test]
async fn server_error_is_platform_cause() {
    let stub = support::spawn(|_| (503, "down".into())).await;
    let m = alarm_message("t", "a", "b", "o", "PENDING_SELLER", 1);
    let err = client(&stub.base).send(&m).await.unwrap_err();
    assert!(err.is_platform_cause());
}
