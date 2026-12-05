//! Outbox notifikasi (SYS-02): baris ditulis dalam transaksi yang sama dengan perubahan order (rollback
//! ikut), lalu dikirim worker. Parameter dipindai: PIN, token, dan nomor telepon ditolak sebelum insert.

use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Whatsapp,
    Fcm,
    WebPush,
    Sms,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Whatsapp => "WHATSAPP",
            Self::Fcm => "FCM",
            Self::WebPush => "WEBPUSH",
            Self::Sms => "SMS",
        }
    }
}

#[derive(Debug, Clone)]
pub struct NewOutbox {
    pub channel: Channel,
    pub to_user_id: Option<Uuid>,
    /// WhatsApp: E.164; FCM: token perangkat; Web Push: endpoint langganan.
    pub to_address: String,
    pub order_id: Option<Uuid>,
    pub template: String,
    pub params: Value,
}

#[derive(Debug, thiserror::Error)]
pub enum OutboxError {
    #[error("parameter notifikasi memuat data terlarang: {0}")]
    SensitiveParams(String),
    #[error("database: {0}")]
    Db(#[from] sqlx::Error),
}

/// Tulis satu baris `QUEUED`. Pakai koneksi transaksi pemanggil agar atomik dengan perubahan order.
pub async fn enqueue(conn: &mut PgConnection, n: &NewOutbox) -> Result<Uuid, OutboxError> {
    domain::wa_template::scan_params(&n.params).map_err(OutboxError::SensitiveParams)?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO notification_outbox (id, channel, to_user_id, to_address, order_id, template, params) \
         VALUES ($1, $2::notif_channel, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(n.channel.as_str())
    .bind(n.to_user_id)
    .bind(&n.to_address)
    .bind(n.order_id)
    .bind(&n.template)
    .bind(&n.params)
    .execute(conn)
    .await?;
    Ok(id)
}
