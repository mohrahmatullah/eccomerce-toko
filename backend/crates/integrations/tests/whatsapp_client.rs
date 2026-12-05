//! notifications-worker 3.2: klien WhatsApp Cloud API terhadap stub (sukses, 131026, 500).

mod support;

use integrations::whatsapp::{SendError, WaClient, WaConfig};
use serde_json::{json, Value};

fn client(base: &str) -> WaClient {
    WaClient::new(WaConfig {
        base_url: base.to_owned(),
        phone_number_id: "PN123".into(),
        access_token: "tok-secret".into(),
    })
}

#[tokio::test]
async fn success_returns_message_id_and_posts_template() {
    let stub = support::spawn(|_| (200, json!({"messages":[{"id":"wamid.X"}]}).to_string())).await;
    let sent = client(&stub.base)
        .send_template(
            "+628111000001",
            "order_baru_penjual",
            "id",
            &["DDK-1".into(), "3".into()],
        )
        .await
        .unwrap();
    assert_eq!(sent.message_id, "wamid.X");
    let reqs = stub.requests.lock().unwrap();
    assert_eq!(reqs[0].path, "/PN123/messages");
    assert_eq!(reqs[0].headers["authorization"], "Bearer tok-secret");
    let body: Value = serde_json::from_slice(&reqs[0].body).unwrap();
    assert_eq!(body["messaging_product"], "whatsapp");
    assert_eq!(body["to"], "628111000001", "E.164 tanpa plus");
    assert_eq!(body["type"], "template");
    assert_eq!(body["template"]["name"], "order_baru_penjual");
    assert_eq!(body["template"]["language"]["code"], "id");
    let params = &body["template"]["components"][0]["parameters"];
    assert_eq!(params[0], json!({"type":"text","text":"DDK-1"}));
    assert_eq!(params[1]["text"], "3");
}

#[tokio::test]
async fn provider_error_131026_is_reported_with_code() {
    let stub = support::spawn(|_| {
        (
            400,
            json!({"error":{"code":131026,"message":"Message undeliverable"}}).to_string(),
        )
    })
    .await;
    let err = client(&stub.base)
        .send_template("+628111000001", "t", "id", &[])
        .await
        .unwrap_err();
    match err {
        SendError::Provider { code, detail } => {
            assert_eq!(code, "131026");
            assert!(detail.contains("undeliverable"));
        }
        other => panic!("{other:?}"),
    }
    assert!(!SendError::Provider {
        code: "131026".into(),
        detail: String::new()
    }
    .is_platform_cause());
}

#[tokio::test]
async fn server_500_is_a_platform_cause_error() {
    let stub = support::spawn(|_| (500, "oops".into())).await;
    let err = client(&stub.base)
        .send_template("+628111000001", "t", "id", &[])
        .await
        .unwrap_err();
    assert!(err.is_platform_cause());
    assert_eq!(err.code(), "HTTP_500");
}

#[tokio::test]
async fn network_failure_is_reported_not_panicked() {
    let err = client("http://127.0.0.1:1")
        .send_template("+628111000001", "t", "id", &[])
        .await
        .unwrap_err();
    assert!(matches!(err, SendError::Network(_)));
    assert!(err.is_platform_cause());
}

#[tokio::test]
async fn send_text_for_inbound_help_reply() {
    let stub = support::spawn(|_| (200, json!({"messages":[{"id":"wamid.T"}]}).to_string())).await;
    client(&stub.base)
        .send_text("+628111000001", "Buka aplikasi")
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&stub.requests.lock().unwrap()[0].body).unwrap();
    assert_eq!(body["type"], "text");
    assert_eq!(body["text"]["body"], "Buka aplikasi");
}
