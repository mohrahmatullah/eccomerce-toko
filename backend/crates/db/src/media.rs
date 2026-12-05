//! Kueri `media_files`. Setiap pembacaan objek milik pengguna memfilter `owner_id` (aturan IDOR: milik orang lain = tidak ada).

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MediaRow {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub purpose: String,
    pub object_key: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub sha256: Option<Vec<u8>>,
    pub is_private: bool,
    pub verified_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

const COLS: &str = "id, owner_id, purpose, object_key, mime_type, size_bytes, sha256, is_private, verified_at, created_at";

pub struct NewMedia<'a> {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub purpose: &'a str,
    pub object_key: &'a str,
    pub mime_type: &'a str,
    pub size_bytes: i64,
    pub sha256: &'a [u8],
    pub is_private: bool,
}

pub async fn insert_pending(pool: &PgPool, m: &NewMedia<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes, sha256, is_private) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(m.id)
    .bind(m.owner_id)
    .bind(m.purpose)
    .bind(m.object_key)
    .bind(m.mime_type)
    .bind(m.size_bytes)
    .bind(m.sha256)
    .bind(m.is_private)
    .execute(pool)
    .await?;
    Ok(())
}

/// Media milik `owner_id`; milik orang lain atau tidak ada -> `None` (dipetakan ke 404).
pub async fn find_owned(
    pool: &PgPool,
    id: Uuid,
    owner_id: Uuid,
) -> Result<Option<MediaRow>, sqlx::Error> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLS} FROM media_files WHERE id = $1 AND owner_id = $2"
    )))
    .bind(id)
    .bind(owner_id)
    .fetch_optional(pool)
    .await
}

/// Tandai terverifikasi sekali saja (idempoten); `verified_at` tidak pernah ditimpa.
pub async fn mark_verified(pool: &PgPool, id: Uuid, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE media_files SET verified_at = $2 WHERE id = $1 AND verified_at IS NULL")
        .bind(id)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete(pool: &PgPool, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM media_files WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Ukuran/hash berkas setelah dibersihkan dari metadata.
pub async fn update_content(
    pool: &PgPool,
    id: Uuid,
    size_bytes: i64,
    sha256: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE media_files SET size_bytes = $2, sha256 = $3 WHERE id = $1")
        .bind(id)
        .bind(size_bytes)
        .bind(sha256)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn save_exif_evidence(
    pool: &PgPool,
    id: Uuid,
    lat: f64,
    lon: f64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO media_exif_evidence (media_id, latitude, longitude) VALUES ($1, $2, $3) \
         ON CONFLICT (media_id) DO NOTHING",
    )
    .bind(id)
    .bind(lat)
    .bind(lon)
    .execute(pool)
    .await?;
    Ok(())
}

/// Media yatim: belum terverifikasi, atau tidak dipakai entitas mana pun, dan lebih tua dari `older_than`.
pub async fn orphans(
    pool: &PgPool,
    older_than: DateTime<Utc>,
    limit: i64,
) -> Result<Vec<(Uuid, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, object_key FROM media_files \
         WHERE created_at < $1 AND (verified_at IS NULL OR NOT media_in_use(id)) \
         ORDER BY created_at LIMIT $2",
    )
    .bind(older_than)
    .bind(limit)
    .fetch_all(pool)
    .await
}
