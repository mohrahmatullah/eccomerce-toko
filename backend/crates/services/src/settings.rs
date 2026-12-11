//! Pengaturan global dengan cache Redis: baca lewat `cfg:{key}` (TTL 60 dtk), fallback DB bila Redis
//! tidak ada atau error, dan perubahan menginvalidasi cache + publikasi `ch:settings`.

use cache::keys;
use cache::pubsub;
use cache::redis::RedisCache;
use db::settings::{get_setting, update_setting, AdminAction, Applied, SettingsError};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct SettingsService {
    pool: PgPool,
    redis: Option<RedisCache>,
}

impl SettingsService {
    pub fn new(pool: PgPool, redis: Option<RedisCache>) -> Self {
        Self { pool, redis }
    }

    pub async fn get(&self, key: &str) -> Result<Value, SettingsError> {
        if let Some(redis) = &self.redis {
            match redis.get(&keys::cfg(key)).await {
                Ok(Some(raw)) => {
                    if let Ok(v) = serde_json::from_str(&raw) {
                        return Ok(v);
                    }
                }
                Ok(None) => {}
                Err(e) => tracing::warn!(error = %e, key, "cache setting gagal dibaca, memakai DB"),
            }
        }
        let value = get_setting(&self.pool, key).await?;
        if let Some(redis) = &self.redis {
            if let Err(e) = redis.set(&keys::cfg(key), &value.to_string()).await {
                tracing::warn!(error = %e, key, "cache setting gagal ditulis");
            }
        }
        Ok(value)
    }

    /// DB adalah sumber kebenaran: perubahan berhasil walau Redis mati (cache kedaluwarsa dalam <= 66 dtk).
    pub async fn update(
        &self,
        key: &str,
        value: Value,
        changed_by: Uuid,
    ) -> Result<(), SettingsError> {
        update_setting(&self.pool, key, value, changed_by).await?;
        if let Some(redis) = &self.redis {
            if let Err(e) = pubsub::invalidate_setting(redis, key).await {
                tracing::warn!(error = %e, key, "invalidasi cache setting gagal; akan kedaluwarsa sendiri");
            }
        }
        Ok(())
    }

    /// Ubah oleh admin (versi optimistis, riwayat, audit) lalu buang cache.
    pub async fn update_as_admin(
        &self,
        key: &str,
        value: Value,
        act: AdminAction<'_>,
    ) -> Result<Applied, SettingsError> {
        let out = db::settings::update_setting_as_admin(&self.pool, key, value, act).await?;
        self.invalidate(key).await;
        Ok(out)
    }

    pub async fn rollback(
        &self,
        key: &str,
        act: AdminAction<'_>,
    ) -> Result<Applied, SettingsError> {
        let out = db::settings::rollback_setting(&self.pool, key, act).await?;
        self.invalidate(key).await;
        Ok(out)
    }

    async fn invalidate(&self, key: &str) {
        if let Some(redis) = &self.redis {
            if let Err(e) = pubsub::invalidate_setting(redis, key).await {
                tracing::warn!(error = %e, key, "invalidasi cache setting gagal; akan kedaluwarsa sendiri");
            }
        }
    }

    pub async fn list(&self) -> Result<Vec<db::settings::SettingRow>, SettingsError> {
        db::settings::list_settings(&self.pool).await
    }

    pub async fn history(&self, key: &str) -> Result<Vec<db::settings::HistoryRow>, SettingsError> {
        db::settings::history(&self.pool, key).await
    }
}
