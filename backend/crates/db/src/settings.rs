//! Repositori `system_settings`: baca, ubah (tervalidasi) dan riwayat dalam satu transaksi.

use chrono::{DateTime, Utc};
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
    #[error("Data telah diubah pihak lain.")]
    VersionConflict,
    #[error("Terjadi kesalahan pada server.")]
    Internal(#[source] sqlx::Error),
}

impl SettingsError {
    /// Kode stabil katalog galat (design.md).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation(SettingError::UnknownKey) | Self::NotFound => "NOT_FOUND",
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::VersionConflict => "VERSION_CONFLICT",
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

/// Hasil ubah/rollback oleh admin.
#[derive(Debug, Clone)]
pub struct Applied {
    pub value: Value,
    pub updated_at: DateTime<Utc>,
}

/// Konteks audit aksi admin atas setting.
pub struct AdminAction<'a> {
    pub admin_id: Uuid,
    /// `SETTING_UPDATE` atau `SETTING_ROLLBACK`.
    pub action: &'a str,
    pub ip: Option<&'a str>,
    /// Bila diisi, ditolak `VersionConflict` jika `updated_at` baris sudah berbeda.
    pub expected_updated_at: Option<DateTime<Utc>>,
}

fn validated(key: &str, v: &Value) -> Result<(), SettingsError> {
    match settings_schema::validate(key, v) {
        Ok(()) => Ok(()),
        Err(SettingError::UnknownKey) => Err(SettingsError::NotFound),
        Err(e) => Err(SettingsError::Validation(e)),
    }
}

/// Tulis nilai baru, riwayat, dan audit dalam satu transaksi (baris terkunci). `new_value` sama dengan nilai
/// sekarang tidak menulis riwayat. Pemanggil menginvalidasi cache setelah commit.
async fn apply(
    pool: &PgPool,
    key: &str,
    new_value: Option<Value>,
    act: AdminAction<'_>,
) -> Result<Applied, SettingsError> {
    let mut tx = pool.begin().await?;
    let (old, stamp): (Value, DateTime<Utc>) =
        sqlx::query_as("SELECT value, updated_at FROM system_settings WHERE key = $1 FOR UPDATE")
            .bind(key)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(SettingsError::NotFound)?;
    if act.expected_updated_at.is_some_and(|e| e != stamp) {
        return Err(SettingsError::VersionConflict);
    }
    // Rollback: nilai lama dari riwayat terbaru, divalidasi terhadap skema yang berlaku sekarang.
    let new_value = match new_value {
        Some(v) => v,
        None => {
            let prev: Option<Option<Value>> = sqlx::query_scalar(
                "SELECT old_value FROM system_settings_history WHERE key = $1 ORDER BY id DESC LIMIT 1",
            )
            .bind(key)
            .fetch_optional(&mut *tx)
            .await?;
            prev.flatten().ok_or(SettingsError::NotFound)?
        }
    };
    validated(key, &new_value)?;
    if old == new_value {
        return Ok(Applied {
            value: old,
            updated_at: stamp,
        });
    }
    let updated_at: DateTime<Utc> = sqlx::query_scalar(
        "UPDATE system_settings SET value = $2, updated_by = $3, updated_at = now() WHERE key = $1 RETURNING updated_at",
    )
    .bind(key)
    .bind(&new_value)
    .bind(act.admin_id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO system_settings_history (key, old_value, new_value, changed_by) VALUES ($1, $2, $3, $4)")
        .bind(key)
        .bind(&old)
        .bind(&new_value)
        .bind(act.admin_id)
        .execute(&mut *tx)
        .await?;
    crate::admin_audit::insert(
        &mut tx,
        crate::admin_audit::Entry {
            admin_id: act.admin_id,
            action: act.action,
            target_type: "SETTING",
            target_id: key,
            before: Some(old),
            after: Some(new_value.clone()),
            reason: None,
            ip: act.ip,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Applied {
        value: new_value,
        updated_at,
    })
}

pub async fn update_setting_as_admin(
    pool: &PgPool,
    key: &str,
    new_value: Value,
    act: AdminAction<'_>,
) -> Result<Applied, SettingsError> {
    validated(key, &new_value)?;
    apply(pool, key, Some(new_value), act).await
}

pub async fn rollback_setting(
    pool: &PgPool,
    key: &str,
    act: AdminAction<'_>,
) -> Result<Applied, SettingsError> {
    if settings_schema::rule(key).is_none() {
        return Err(SettingsError::NotFound);
    }
    apply(pool, key, None, act).await
}

#[derive(Debug, Clone)]
pub struct SettingRow {
    pub key: String,
    pub value: Value,
    pub description: Option<String>,
    pub updated_at: DateTime<Utc>,
}

pub async fn list_settings(pool: &PgPool) -> Result<Vec<SettingRow>, SettingsError> {
    let rows: Vec<(String, Value, Option<String>, DateTime<Utc>)> = sqlx::query_as(
        "SELECT key, value, description, updated_at FROM system_settings ORDER BY key",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(key, value, description, updated_at)| SettingRow {
            key,
            value,
            description,
            updated_at,
        })
        .collect())
}

#[derive(Debug, Clone)]
pub struct HistoryRow {
    pub id: i64,
    pub old_value: Option<Value>,
    pub new_value: Value,
    pub changed_by: Uuid,
    pub changed_at: DateTime<Utc>,
}

pub async fn history(pool: &PgPool, key: &str) -> Result<Vec<HistoryRow>, SettingsError> {
    if settings_schema::rule(key).is_none() {
        return Err(SettingsError::NotFound);
    }
    type Raw = (i64, Option<Value>, Value, Uuid, DateTime<Utc>);
    let rows: Vec<Raw> = sqlx::query_as(
        "SELECT id, old_value, new_value, changed_by, changed_at FROM system_settings_history \
         WHERE key = $1 ORDER BY id DESC LIMIT 50",
    )
    .bind(key)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, old_value, new_value, changed_by, changed_at)| HistoryRow {
                id,
                old_value,
                new_value,
                changed_by,
                changed_at,
            },
        )
        .collect())
}
