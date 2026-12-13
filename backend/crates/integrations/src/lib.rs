//! crate `integrations`: klien kanal notifikasi (WhatsApp Cloud API, FCM, Web Push). Semua klien
//! menerima `base_url` agar dapat diarahkan ke stub (`infra/stubs/`) pada uji.

pub mod fcm;
pub mod s3;
pub mod webpush;
pub mod whatsapp;

use std::sync::Once;
use std::time::Duration;

/// Galat kirim bersama. `Provider` = provider menolak dengan kode; `Network` = tidak ada respons.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    #[error("provider menolak ({code}): {detail}")]
    Provider { code: String, detail: String },
    #[error("jaringan: {0}")]
    Network(String),
}

impl SendError {
    pub fn code(&self) -> String {
        match self {
            Self::Provider { code, .. } => code.clone(),
            Self::Network(_) => "NETWORK".to_owned(),
        }
    }

    /// Sebab platform/provider (5xx, jaringan, kuota) -> memicu pengecualian adil (SYS-01). Penolakan
    /// yang disebabkan penerima (nomor tak terjangkau, token mati, langganan dicabut) bukan sebab platform.
    pub fn is_platform_cause(&self) -> bool {
        match self {
            Self::Network(_) => true,
            Self::Provider { code, .. } => !RECIPIENT_CODES.contains(&code.as_str()),
        }
    }

    pub fn is_subscription_gone(&self) -> bool {
        matches!(self, Self::Provider { code, .. } if code == "HTTP_404" || code == "HTTP_410")
    }
}

/// Kode yang disebabkan penerima/pesan: WhatsApp 131026 (undeliverable), 131030 (nomor tidak diizinkan),
/// 131047/131049 (kebijakan sesi/engagement), FCM `UNREGISTERED`/`INVALID_ARGUMENT`/`SENDER_ID_MISMATCH`,
/// Web Push langganan hilang.
pub const RECIPIENT_CODES: [&str; 9] = [
    "131026",
    "131030",
    "131047",
    "131049",
    "UNREGISTERED",
    "INVALID_ARGUMENT",
    "SENDER_ID_MISMATCH",
    "HTTP_404",
    "HTTP_410",
];

pub(crate) fn http_client() -> reqwest::Client {
    static TLS: Once = Once::new();
    TLS.call_once(|| {
        // Penyedia kripto eksplisit (ring, sama dengan sqlx); gagal bila sudah terpasang itu aman.
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("klien HTTP")
}

/// Klien tanpa redirect untuk tujuan yang dikendalikan pengguna (Web Push): redirect bisa mengarah ke host internal.
pub(crate) fn http_client_no_redirect() -> reqwest::Client {
    let _ = http_client();
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("klien HTTP")
}

pub(crate) fn network_err(e: &reqwest::Error) -> SendError {
    SendError::Network(
        e.to_string()
            .split(" for url")
            .next()
            .unwrap_or("error")
            .to_owned(),
    )
}

/// Kode galat dari kolom `notification_outbox.error_code`: true bila sebabnya platform/penyedia, bukan penerima.
pub fn is_platform_code(code: &str) -> bool {
    !RECIPIENT_CODES.contains(&code)
}

pub(crate) fn s3_net(e: &reqwest::Error) -> s3::S3Error {
    s3::S3Error::Network(
        e.to_string()
            .split(" for url")
            .next()
            .unwrap_or("error")
            .to_owned(),
    )
}
