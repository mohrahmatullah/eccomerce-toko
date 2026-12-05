//! Klien WhatsApp Cloud API: `POST /{phone_number_id}/messages` (SYS-02). Template terdaftar untuk pesan
//! bisnis; teks bebas hanya untuk balasan dalam jendela layanan 24 jam (balasan bantuan).

pub use crate::SendError;
use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub struct WaConfig {
    pub base_url: String,
    pub phone_number_id: String,
    pub access_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub message_id: String,
}

#[derive(Clone)]
pub struct WaClient {
    http: reqwest::Client,
    cfg: WaConfig,
}

impl WaClient {
    pub fn new(cfg: WaConfig) -> Self {
        Self {
            http: crate::http_client(),
            cfg,
        }
    }

    /// Kirim template `name` (bahasa `lang`) dengan parameter teks berurutan `{{1}}…`.
    pub async fn send_template(
        &self,
        to_e164: &str,
        name: &str,
        lang: &str,
        params: &[String],
    ) -> Result<Sent, SendError> {
        let parameters: Vec<Value> = params
            .iter()
            .map(|p| json!({"type": "text", "text": p}))
            .collect();
        let mut template = json!({"name": name, "language": {"code": lang}});
        if !parameters.is_empty() {
            template["components"] = json!([{"type": "body", "parameters": parameters}]);
        }
        self.post(json!({
            "messaging_product": "whatsapp",
            "to": to_e164.trim_start_matches('+'),
            "type": "template",
            "template": template,
        }))
        .await
    }

    /// Balasan teks bebas (hanya dalam jendela layanan setelah pesan masuk).
    pub async fn send_text(&self, to_e164: &str, body: &str) -> Result<Sent, SendError> {
        self.post(json!({
            "messaging_product": "whatsapp",
            "to": to_e164.trim_start_matches('+'),
            "type": "text",
            "text": {"body": body},
        }))
        .await
    }

    async fn post(&self, payload: Value) -> Result<Sent, SendError> {
        let url = format!(
            "{}/{}/messages",
            self.cfg.base_url.trim_end_matches('/'),
            self.cfg.phone_number_id
        );
        let res = self
            .http
            .post(url)
            .bearer_auth(&self.cfg.access_token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| crate::network_err(&e))?;
        let status = res.status();
        let text = res.text().await.unwrap_or_default();
        let body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if status.is_success() {
            let id = body["messages"][0]["id"].as_str().unwrap_or_default();
            if id.is_empty() {
                return Err(SendError::Provider {
                    code: "NO_MESSAGE_ID".into(),
                    detail: "respons tanpa id pesan".into(),
                });
            }
            return Ok(Sent {
                message_id: id.to_owned(),
            });
        }
        // Detail provider boleh dicatat, tetapi dipotong agar tidak membocorkan isi panjang.
        Err(match body["error"]["code"] {
            Value::Number(ref n) => SendError::Provider {
                code: n.to_string(),
                detail: body["error"]["message"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(200)
                    .collect(),
            },
            _ => SendError::Provider {
                code: format!("HTTP_{}", status.as_u16()),
                detail: text.chars().take(200).collect(),
            },
        })
    }
}
