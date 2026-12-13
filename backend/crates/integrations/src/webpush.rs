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
    /// Hanya untuk uji: melewati allowlist agar stub HTTP lokal bisa dipakai.
    allow_any_endpoint: bool,
}

const PUSH_HOSTS: [&str; 2] = ["fcm.googleapis.com", "web.push.apple.com"];
const PUSH_HOST_SUFFIXES: [&str; 3] = [
    ".push.services.mozilla.com",
    ".notify.windows.com",
    ".push.apple.com",
];

/// Endpoint langganan hanya boleh milik push service resmi (FCM, Mozilla, Apple, WNS), HTTPS port 443, tanpa
/// userinfo. Mencegah SSRF: endpoint dikirim pengguna dan server melakukan POST ke sana.
pub fn is_allowed_endpoint(endpoint: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(endpoint) else {
        return false;
    };
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    PUSH_HOSTS.contains(&host) || PUSH_HOST_SUFFIXES.iter().any(|s| host.ends_with(s))
}

fn origin(endpoint: &str) -> Option<String> {
    let (scheme, rest) = endpoint.split_once("://")?;
    let host = rest.split('/').next()?;
    Some(format!("{scheme}://{host}"))
}

impl WebPushClient {
    pub fn new(keys: VapidKeys) -> Self {
        Self {
            http: crate::http_client_no_redirect(),
            keys,
            allow_any_endpoint: false,
        }
    }

    /// Hanya untuk uji dengan stub lokal; jangan dipakai di kode produksi (mematikan perlindungan SSRF).
    #[doc(hidden)]
    pub fn new_allowing_any_endpoint_for_tests(keys: VapidKeys) -> Self {
        Self {
            allow_any_endpoint: true,
            ..Self::new(keys)
        }
    }

    pub async fn send(&self, endpoint: &str) -> Result<(), SendError> {
        if !self.allow_any_endpoint && !is_allowed_endpoint(endpoint) {
            return Err(SendError::Provider {
                code: "BAD_ENDPOINT".into(),
                detail: "endpoint langganan tidak diizinkan".into(),
            });
        }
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

#[cfg(test)]
mod endpoint_tests {
    use super::is_allowed_endpoint;

    #[test]
    fn accepts_known_push_services() {
        for ok in [
            "https://fcm.googleapis.com/fcm/send/abc",
            "https://updates.push.services.mozilla.com/wpush/v2/abc",
            "https://web.push.apple.com/QAbc",
            "https://wns2-par02p.notify.windows.com/w/?token=x",
        ] {
            assert!(is_allowed_endpoint(ok), "{ok}");
        }
    }

    #[test]
    fn rejects_internal_and_lookalike_hosts() {
        for bad in [
            "http://fcm.googleapis.com/x",
            "https://169.254.169.254/latest",
            "https://localhost/x",
            "https://api:8080/x",
            "https://fcm.googleapis.com.evil.test/x",
            "https://evil.test/fcm.googleapis.com",
            "https://user@fcm.googleapis.com@evil.test/x",
            "https://fcm.googleapis.com:8443/x",
            "https://notify.windows.com.evil.test/x",
            "https://[::1]/x",
            "",
        ] {
            assert!(!is_allowed_endpoint(bad), "{bad}");
        }
    }
}
