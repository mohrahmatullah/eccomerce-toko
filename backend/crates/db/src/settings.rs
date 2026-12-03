//! Repositori `system_settings`: baca, ubah (tervalidasi) dan riwayat dalam satu transaksi.

use domain::settings_schema::{self, SettingError};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("{0}")]
    Validation(SettingError),
    #[error("Pengaturan tidak ditemukan.")]
    NotFound,
    #[error("Terjadi kesalahan pada server.")]
    Internal(#[source] sqlx::Error),
}

impl SettingsError {
    /// Kode stabil katalog galat (design.md).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation(SettingError::UnknownKey) | Self::NotFound => "NOT_FOUND",
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

impl From<sqlx::Error> for SettingsError {
    fn from(e: sqlx::Error) -> Self {
        Self::Internal(e)
    }
}

pub async fn get_setting(pool: &PgPool, key: &str) -> Result<Value, SettingsError> {
    sqlx::query_scalar("SELECT value FROM system_settings WHERE key = $1")
        .bind(key)
        .fetch_optional(pool)
        .await?
        .ok_or(SettingsError::NotFound)
}

/// Ubah satu setting: validasi skema, kunci baris, tulis nilai dan riwayat atomik.
/// Nilai yang sama tidak menulis apa pun. Pemanggil bertugas menginvalidasi cache setelah commit.
pub async fn update_setting(
    pool: &PgPool,
    key: &str,
    new_value: Value,
    changed_by: Uuid,
) -> Result<(), SettingsError> {
    match settings_schema::validate(key, &new_value) {
        Ok(()) => {}
        Err(SettingError::UnknownKey) => return Err(SettingsError::NotFound),
        Err(e) => return Err(SettingsError::Validation(e)),
    }
    let mut tx = pool.begin().await?;
    let old: Value =
        sqlx::query_scalar("SELECT value FROM system_settings WHERE key = $1 FOR UPDATE")
            .bind(key)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(SettingsError::NotFound)?;
    if old == new_value {
        return Ok(());
    }
    sqlx::query(
        "UPDATE system_settings SET value = $2, updated_by = $3, updated_at = now() WHERE key = $1",
    )
    .bind(key)
    .bind(&new_value)
    .bind(changed_by)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO system_settings_history (key, old_value, new_value, changed_by) VALUES ($1, $2, $3, $4)")
        .bind(key)
        .bind(&old)
        .bind(&new_value)
        .bind(changed_by)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
