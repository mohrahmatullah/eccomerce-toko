//! Klien FCM HTTP v1. Payload alarm penjual memakai channel `new_order_alarm` (prioritas tinggi) dan
//! data hanya `order_id`, `status`, `version` (tidak ada PIN, nomor, atau alamat; FRD G8, §6.5).

pub use crate::SendError;
use serde_json::{json, Value};

pub const ALARM_CHANNEL: &str = "new_order_alarm";
pub const UPDATES_CHANNEL: &str = "order_updates";

/// Pesan alarm pesanan baru untuk penjual.
pub fn alarm_message(
    token: &str,
    title: &str,
    body: &str,
    order_id: &str,
    status: &str,
    version: i32,
) -> Value {
    message(
        token,
        title,
        body,
        order_id,
        status,
        version,
        ALARM_CHANNEL,
        "high",
    )
}

/// Pesan pembaruan biasa (pembeli, atau penjual selain pesanan baru).
pub fn update_message(
    token: &str,
    title: &str,
    body: &str,
    order_id: &str,
    status: &str,
    version: i32,
) -> Value {
    message(
        token,
        title,
        body,
        order_id,
        status,
        version,
        UPDATES_CHANNEL,
        "high",
    )
}

#[allow(clippy::too_many_arguments)]
fn message(
    token: &str,
    title: &str,
    body: &str,
    order_id: &str,
    status: &str,
    version: i32,
    channel: &str,
    priority: &str,
) -> Value {
    json!({"message": {
        "token": token,
        "notification": {"title": title, "body": body},
        "android": {
            "priority": priority,
            "notification": {"channel_id": channel},
        },
        "data": {
            "order_id": order_id,
            "status": status,
            "version": version.to_string(),
        },
    }})
}

#[derive(Debug, Clone)]
pub struct FcmConfig {
    pub base_url: String,
    pub project_id: String,
    /// Token akses OAuth2 (diperbarui oleh proses penyedia token di luar klien ini).
    pub access_token: String,
}

#[derive(Clone)]
pub struct FcmClient {
    http: reqwest::Client,
    cfg: FcmConfig,
}

impl FcmClient {
    pub fn new(cfg: FcmConfig) -> Self {
        Self {
            http: crate::http_client(),
            cfg,
        }
    }

    /// Kirim pesan; mengembalikan nama pesan FCM.
    pub async fn send(&self, message: &Value) -> Result<String, SendError> {
        let url = format!(
            "{}/v1/projects/{}/messages:send",
            self.cfg.base_url.trim_end_matches('/'),
            self.cfg.project_id
        );
        let res = self
            .http
            .post(url)
            .bearer_auth(&self.cfg.access_token)
            .json(message)
            .send()
            .await
            .map_err(|e| crate::network_err(&e))?;
        let status = res.status();
        let text = res.text().await.unwrap_or_default();
        let body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(body["name"].as_str().unwrap_or_default().to_owned());
        }
        Err(match body["error"]["status"].as_str() {
            Some(s) => SendError::Provider {
                code: s.to_owned(),
                detail: body["error"]["message"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(200)
                    .collect(),
            },
            None => SendError::Provider {
                code: format!("HTTP_{}", status.as_u16()),
                detail: text.chars().take(200).collect(),
            },
        })
    }
}
