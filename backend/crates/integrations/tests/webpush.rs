//! notifications-worker 3.5: Web Push (VAPID, tanpa payload; Service Worker mengambil data terbaru).

mod support;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use integrations::webpush::{VapidKeys, WebPushClient};
use serde_json::json;

#[test]
fn vapid_keys_roundtrip_and_public_key_is_uncompressed_p256() {
    let keys = VapidKeys::generate_for_tests();
    let pk = URL_SAFE_NO_PAD.decode(keys.public_key_b64url()).unwrap();
    assert_eq!(pk.len(), 65);
    assert_eq!(pk[0], 0x04);
    let again =
        VapidKeys::from_private_b64url(&keys.private_key_b64url(), "mailto:ops@example.test")
            .unwrap();
    assert_eq!(again.public_key_b64url(), keys.public_key_b64url());
    assert!(VapidKeys::from_private_b64url("bukan-kunci", "mailto:x@y").is_err());
}

#[tokio::test]
async fn push_sends_vapid_authorization_and_ttl_without_body() {
    let stub = support::spawn(|_| (201, String::new())).await;
    let keys = VapidKeys::generate_for_tests();
    let endpoint = format!("{}/push/abc", stub.base);
    WebPushClient::new_allowing_any_endpoint_for_tests(keys.clone())
        .send(&endpoint)
        .await
        .unwrap();
    let reqs = stub.requests.lock().unwrap();
    assert_eq!(reqs[0].path, "/push/abc");
    let auth = reqs[0].headers["authorization"].to_str().unwrap();
    assert!(auth.starts_with("vapid t="), "{auth}");
    assert!(auth.contains(&format!("k={}", keys.public_key_b64url())));
    assert!(reqs[0].headers.contains_key("ttl"));
    assert!(reqs[0].body.is_empty());
    // JWT: tiga bagian, klaim aud = origin endpoint, exp di masa depan
    let jwt = auth
        .trim_start_matches("vapid t=")
        .split(',')
        .next()
        .unwrap();
    let parts: Vec<_> = jwt.split('.').collect();
    assert_eq!(parts.len(), 3);
    let claims: serde_json::Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    assert_eq!(claims["aud"], json!(stub.base));
    assert_eq!(claims["sub"], "mailto:ops@example.test");
}

#[tokio::test]
async fn gone_subscription_is_reported_for_cleanup() {
    let stub = support::spawn(|_| (410, String::new())).await;
    let err = WebPushClient::new_allowing_any_endpoint_for_tests(VapidKeys::generate_for_tests())
        .send(&format!("{}/push/x", stub.base))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "HTTP_410");
    assert!(err.is_subscription_gone());
    assert!(!err.is_platform_cause());
}

#[tokio::test]
async fn production_client_refuses_non_push_service_endpoint() {
    let stub = support::spawn(|_| (201, String::new())).await;
    let err = WebPushClient::new(VapidKeys::generate_for_tests())
        .send(&format!("{}/push/x", stub.base))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "BAD_ENDPOINT");
    assert!(
        stub.requests.lock().unwrap().is_empty(),
        "tidak boleh ada request keluar"
    );
}
