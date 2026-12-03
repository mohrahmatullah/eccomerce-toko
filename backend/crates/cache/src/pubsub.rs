//! Pub/Sub invalidasi setting antar-instance (FRD §1.5): `ch:settings` membawa nama key yang berubah.

use crate::keys::{self, CH_SETTINGS};
use crate::redis::{CacheError, RedisCache};
use futures_util::StreamExt;
use tokio::sync::mpsc;

/// Hapus `cfg:{key}` lalu publikasikan `ch:settings` (instance lain membersihkan cache lokalnya).
pub async fn invalidate_setting(redis: &RedisCache, setting_key: &str) -> Result<(), CacheError> {
    redis.del(&keys::cfg(setting_key)).await?;
    redis.publish(CH_SETTINGS, setting_key).await
}

/// Berlangganan saluran; kembali setelah SUBSCRIBE dikonfirmasi sehingga publikasi berikutnya pasti diterima.
/// Tugas latar berhenti sendiri saat penerima dijatuhkan atau koneksi putus (penerima lalu tertutup).
pub async fn subscribe(
    client: &redis::Client,
    channel: &str,
) -> Result<mpsc::Receiver<String>, CacheError> {
    let mut pubsub = client.get_async_pubsub().await?;
    pubsub.subscribe(channel).await?;
    let (tx, rx) = mpsc::channel(64);
    tokio::spawn(async move {
        let mut stream = pubsub.on_message();
        while let Some(msg) = stream.next().await {
            let Ok(payload) = msg.get_payload::<String>() else {
                continue;
            };
            if tx.send(payload).await.is_err() {
                break;
            }
        }
    });
    Ok(rx)
}
