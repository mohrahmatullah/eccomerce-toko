//! Web Push untuk Web Seller (VAPID, RFC 8292). Pengiriman tanpa payload: Service Worker menerima sinyal
//! lalu mengambil data terbaru lewat API terautentikasi, sehingga tidak ada data pesanan di jalur push.

pub use crate::SendError;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct VapidKeys {
    key: SigningKey,
    subject: String,
}

impl VapidKeys {
    /// `private_b64url`: skalar P-256 32 byte (base64url tanpa padding), `VAPID_PRIVATE_KEY`.
    pub fn from_private_b64url(private_b64url: &str, subject: &str) -> Result<Self, String> {
        let raw = URL_SAFE_NO_PAD
            .decode(private_b64url.trim())
            .map_err(|_| "kunci VAPID bukan base64url".to_owned())?;
        let key = SigningKey::from_slice(&raw).map_err(|_| "kunci VAPID tidak valid".to_owned())?;
        Ok(Self {
            key,
            subject: subject.to_owned(),
        })
    }

    /// Kunci tetap hanya untuk uji (bukan rahasia).
    pub fn generate_for_tests() -> Self {
        let key = SigningKey::from_slice(&[7u8; 32]).expect("skalar tetap valid");
        Self {
            key,
            subject: "mailto:ops@example.test".to_owned(),
        }
    }

    pub fn private_key_b64url(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.key.to_bytes())
    }

    /// Kunci publik tak terkompresi (65 byte), dipakai `applicationServerKey` di browser.
    pub fn public_key_b64url(&self) -> String {
        let point = self.key.verifying_key().to_sec1_point(false);
        URL_SAFE_NO_PAD.encode(point.as_bytes())
    }

    fn jwt(&self, audience: &str, now_unix: u64) -> String {
        let header = URL_SAFE_NO_PAD.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
        let claims = serde_json::json!({
            "aud": audience,
            "exp": now_unix + 12 * 3600,
            "sub": self.subject,
        });
        let claims = URL_SAFE_NO_PAD.encode(claims.to_string());
        let signing_input = format!("{header}.{claims}");
        let sig: Signature = self.key.sign(signing_input.as_bytes());
        format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
    }
}

#[derive(Clone)]
pub struct WebPushClient {
    http: reqwest::Client,
    keys: VapidKeys,
}

fn origin(endpoint: &str) -> Option<String> {
    let (scheme, rest) = endpoint.split_once("://")?;
    let host = rest.split('/').next()?;
    Some(format!("{scheme}://{host}"))
}

impl WebPushClient {
    pub fn new(keys: VapidKeys) -> Self {
        Self {
            http: crate::http_client(),
            keys,
        }
    }

    pub async fn send(&self, endpoint: &str) -> Result<(), SendError> {
        let aud = origin(endpoint).ok_or_else(|| SendError::Provider {
            code: "BAD_ENDPOINT".into(),
            detail: "endpoint langganan tidak valid".into(),
        })?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let auth = format!(
            "vapid t={}, k={}",
            self.keys.jwt(&aud, now),
            self.keys.public_key_b64url()
        );
        let res = self
            .http
            .post(endpoint)
            .header("Authorization", auth)
            .header("TTL", "600")
            .header("Urgency", "high")
            .header("Content-Length", "0")
            .send()
            .await
            .map_err(|e| crate::network_err(&e))?;
        let status = res.status();
        if status.is_success() {
            return Ok(());
        }
        Err(SendError::Provider {
            code: format!("HTTP_{}", status.as_u16()),
            detail: String::new(),
        })
    }
}
