//! Klien Redis tipis. Semua penulisan membutuhkan `Key` dari registry (selalu ber-TTL).
//! Kegagalan koneksi dipetakan ke `CacheError::Unavailable` agar pemanggil dapat degradasi ke DB.

use crate::keys::Key;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use redis::AsyncCommands;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("Redis tidak terjangkau: {0}")]
    Unavailable(String),
    #[error("Galat Redis: {0}")]
    Command(String),
}

impl From<redis::RedisError> for CacheError {
    fn from(e: redis::RedisError) -> Self {
        if e.is_connection_refusal()
            || e.is_connection_dropped()
            || e.is_timeout()
            || e.is_io_error()
        {
            Self::Unavailable(e.to_string())
        } else {
            Self::Command(e.to_string())
        }
    }
}

#[derive(Clone)]
pub struct RedisCache {
    conn: Option<ConnectionManager>,
    client: redis::Client,
}

impl RedisCache {
    pub async fn connect(url: &str) -> Result<Self, CacheError> {
        let client = redis::Client::open(url).map_err(|e| CacheError::Command(e.to_string()))?;
        let config = ConnectionManagerConfig::new()
            .set_number_of_retries(1)
            .set_connection_timeout(Some(Duration::from_secs(2)))
            .set_response_timeout(Some(Duration::from_secs(2)));
        let conn = ConnectionManager::new_with_config(client.clone(), config).await?;
        Ok(Self {
            conn: Some(conn),
            client,
        })
    }

    /// Klien tanpa koneksi: setiap perintah gagal `Unavailable`. Untuk mode degradasi dan tes.
    pub fn disconnected() -> Self {
        let client = redis::Client::open("redis://127.0.0.1:1/0").expect("URL statis valid");
        Self { conn: None, client }
    }

    pub(crate) fn conn(&self) -> Result<ConnectionManager, CacheError> {
        self.conn
            .clone()
            .ok_or_else(|| CacheError::Unavailable("tidak ada koneksi Redis".into()))
    }

    pub fn client(&self) -> &redis::Client {
        &self.client
    }

    pub async fn ping(&self) -> Result<(), CacheError> {
        let _: String = redis::cmd("PING").query_async(&mut self.conn()?).await?;
        Ok(())
    }

    /// `SET key value EX ttl` (TTL dari registry, dengan jitter bila berlaku).
    pub async fn set(&self, key: &Key, value: &str) -> Result<(), CacheError> {
        let ttl = key.ttl_with_jitter().as_secs().max(1);
        let _: () = self.conn()?.set_ex(key.name(), value, ttl).await?;
        Ok(())
    }

    /// `SET key value NX EX ttl`; true bila kunci baru dibuat.
    pub async fn set_nx(&self, key: &Key, value: &str) -> Result<bool, CacheError> {
        let ttl = key.ttl_with_jitter().as_secs().max(1);
        let res: Option<String> = redis::cmd("SET")
            .arg(key.name())
            .arg(value)
            .arg("NX")
            .arg("EX")
            .arg(ttl)
            .query_async(&mut self.conn()?)
            .await?;
        Ok(res.is_some())
    }

    pub async fn get(&self, key: &Key) -> Result<Option<String>, CacheError> {
        Ok(self.conn()?.get(key.name()).await?)
    }

    pub async fn getdel(&self, key: &Key) -> Result<Option<String>, CacheError> {
        Ok(self.conn()?.get_del(key.name()).await?)
    }

    pub async fn del(&self, key: &Key) -> Result<(), CacheError> {
        let _: i64 = self.conn()?.del(key.name()).await?;
        Ok(())
    }

    pub async fn publish(&self, channel: &str, message: &str) -> Result<(), CacheError> {
        let _: i64 = self.conn()?.publish(channel, message).await?;
        Ok(())
    }

    /// Utilitas tes/operasi: hapus seluruh database Redis saat ini. Jangan dipakai di jalur bisnis.
    pub async fn flush_db(&self) -> Result<(), CacheError> {
        let _: () = redis::cmd("FLUSHDB").query_async(&mut self.conn()?).await?;
        Ok(())
    }

    /// Utilitas tes/audit: seluruh kunci beserta `PTTL` (ms) dan nilainya.
    pub async fn scan_all(&self) -> Result<Vec<(String, i64, String)>, CacheError> {
        let mut conn = self.conn()?;
        let names: Vec<String> = {
            let mut iter: redis::AsyncIter<String> = conn.scan().await?;
            let mut out = vec![];
            while let Some(k) = iter.next_item().await {
                out.push(k?);
            }
            out
        };
        let mut out = Vec::with_capacity(names.len());
        for name in names {
            let pttl: i64 = redis::cmd("PTTL").arg(&name).query_async(&mut conn).await?;
            let value: Option<String> = conn.get(&name).await.unwrap_or(None);
            out.push((name, pttl, value.unwrap_or_default()));
        }
        Ok(out)
    }
}
