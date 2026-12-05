//! Alur unggahan media (SEC-36): presign, penyelesaian dengan verifikasi isi, dan signed URL baca berumur pendek.

use crate::media_exif;
use crate::media_verify;
use crate::settings::SettingsService;
use db::media::{self, MediaRow, NewMedia};
use domain::clock::Clock;
use domain::media_policy::{check_presign, Kind, Purpose, Role};
use integrations::s3::S3Client;
use rand::RngExt;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum MediaError {
    /// `purpose` tidak diizinkan untuk role (403 FORBIDDEN_ROLE).
    Forbidden,
    /// Media tidak ada atau milik orang lain (404).
    NotFound,
    /// 400 VALIDATION_ERROR dengan `details[].issue`.
    Invalid {
        field: &'static str,
        issue: &'static str,
    },
    Internal(String),
}

impl<E: std::fmt::Display> From<E> for MediaError {
    fn from(e: E) -> Self {
        Self::Internal(e.to_string())
    }
}

fn invalid(field: &'static str, issue: &'static str) -> MediaError {
    MediaError::Invalid { field, issue }
}

pub struct PresignRequest<'a> {
    pub purpose: &'a str,
    pub mime_type: &'a str,
    pub size_bytes: i64,
    pub sha256_hex: &'a str,
}

pub struct Presigned {
    pub media_id: Uuid,
    pub upload_url: String,
    pub headers: BTreeMap<String, String>,
    pub expires_in: i64,
}

#[derive(Clone)]
pub struct MediaService {
    pub pool: PgPool,
    pub s3: Arc<S3Client>,
    pub settings: SettingsService,
    pub clock: Arc<dyn Clock>,
}

fn decode_sha256(hex: &str) -> Option<Vec<u8>> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..32)
        .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// Kunci objek acak: awalan privat/publik, UUID v7, dan sufiks acak 16 byte. Tidak memuat nama berkas pengguna.
fn object_key(private: bool) -> String {
    let suffix: [u8; 16] = rand::rng().random();
    let suffix: String = suffix.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}/{}-{suffix}",
        if private { "private" } else { "public" },
        Uuid::now_v7()
    )
}

impl MediaService {
    async fn ttl(&self, key: &str, default: i64) -> i64 {
        self.settings
            .get(key)
            .await
            .ok()
            .and_then(|v| v.as_i64())
            .unwrap_or(default)
    }

    pub async fn presign(
        &self,
        role: Role,
        owner: Uuid,
        req: PresignRequest<'_>,
    ) -> Result<Presigned, MediaError> {
        let purpose = Purpose::parse(req.purpose).ok_or(invalid("purpose", "INVALID"))?;
        if !purpose.allowed_for(role) {
            return Err(MediaError::Forbidden);
        }
        let kind = check_presign(purpose, req.mime_type, req.size_bytes)
            .map_err(|i| invalid("file", i.code()))?;
        let sha = decode_sha256(req.sha256_hex).ok_or(invalid("sha256", "INVALID"))?;
        let id = Uuid::now_v7();
        let key = object_key(purpose.is_private());
        media::insert_pending(
            &self.pool,
            &NewMedia {
                id,
                owner_id: owner,
                purpose: purpose.as_str(),
                object_key: &key,
                mime_type: kind.mime(),
                size_bytes: req.size_bytes,
                sha256: &sha,
                is_private: purpose.is_private(),
            },
        )
        .await?;
        let ttl = self.ttl("media_presign_ttl_sec", 300).await;
        // Batas ukuran di storage = batas jenis berkas; ukuran yang dideklarasikan diperiksa lagi saat `complete`.
        let post = self
            .s3
            .presign_post(&key, kind.mime(), kind.max_bytes(), ttl, self.clock.now());
        Ok(Presigned {
            media_id: id,
            upload_url: post.url,
            headers: post.fields,
            expires_in: ttl,
        })
    }

    /// Verifikasi isi objek lalu tandai terverifikasi. Idempoten: media terverifikasi dikembalikan apa adanya.
    pub async fn complete(&self, owner: Uuid, id: Uuid) -> Result<MediaRow, MediaError> {
        let row = media::find_owned(&self.pool, id, owner)
            .await?
            .ok_or(MediaError::NotFound)?;
        if row.verified_at.is_some() {
            return Ok(row);
        }
        let bytes = self
            .s3
            .get_object(&row.object_key)
            .await?
            .ok_or(invalid("file", "OBJECT_MISSING"))?;
        let kind = Kind::from_mime(&row.mime_type).ok_or(invalid("file", "MIME_NOT_ALLOWED"))?;
        let sha = row.sha256.clone().unwrap_or_default();
        if let Err(issue) = media_verify::verify(kind, row.size_bytes, &sha, &bytes) {
            self.s3.delete_object(&row.object_key).await?;
            return Err(invalid("file", issue.code()));
        }
        let purpose = Purpose::parse(&row.purpose)
            .ok_or_else(|| MediaError::Internal("purpose tidak dikenal".into()))?;
        if !kind.is_video() {
            if purpose.keeps_gps_as_evidence() {
                if let Some((lat, lon)) = media_exif::gps(kind, &bytes) {
                    media::save_exif_evidence(&self.pool, id, lat, lon).await?;
                }
            }
            let clean = match media_exif::strip(kind, &bytes) {
                Ok(c) => c,
                Err(_) => {
                    self.s3.delete_object(&row.object_key).await?;
                    return Err(invalid("file", "MIME_MISMATCH"));
                }
            };
            if clean != bytes {
                self.s3
                    .put_object(&row.object_key, &row.mime_type, clean.clone())
                    .await?;
                media::update_content(
                    &self.pool,
                    id,
                    clean.len() as i64,
                    Sha256::digest(&clean).as_slice(),
                )
                .await?;
            }
        }
        media::mark_verified(&self.pool, id, self.clock.now()).await?;
        media::find_owned(&self.pool, id, owner)
            .await?
            .ok_or(MediaError::NotFound)
    }

    /// URL baca berumur pendek (<= 60 detik) untuk media terverifikasi milik pemanggil.
    pub async fn signed_url(&self, owner: Uuid, id: Uuid) -> Result<(String, i64), MediaError> {
        let row = media::find_owned(&self.pool, id, owner)
            .await?
            .ok_or(MediaError::NotFound)?;
        if row.verified_at.is_none() {
            return Err(MediaError::NotFound);
        }
        let ttl = self.ttl("media_signed_url_ttl_sec", 60).await.clamp(1, 60);
        Ok((
            self.s3.presign_get(&row.object_key, ttl, self.clock.now()),
            ttl,
        ))
    }

    /// URL baca untuk peninjau (admin) atas media terverifikasi milik pihak lain; pemanggil wajib sudah
    /// memeriksa izin dan menulis audit akses.
    pub async fn signed_url_for_review(&self, id: Uuid) -> Result<(String, i64), MediaError> {
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT object_key FROM media_files WHERE id = $1 AND verified_at IS NOT NULL",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        let (key,) = row.ok_or(MediaError::NotFound)?;
        let ttl = self.ttl("media_signed_url_ttl_sec", 60).await.clamp(1, 60);
        Ok((self.s3.presign_get(&key, ttl, self.clock.now()), ttl))
    }
}

/// Hapus media yatim (> `max_age_days`) dari storage dan DB. Mengembalikan jumlah yang dihapus.
pub async fn purge_orphan_media(
    pool: &PgPool,
    s3: &S3Client,
    now: chrono::DateTime<chrono::Utc>,
    max_age_days: i64,
) -> Result<u64, MediaError> {
    let mut removed = 0;
    for (id, key) in media::orphans(pool, now - chrono::Duration::days(max_age_days), 500).await? {
        s3.delete_object(&key).await?;
        media::delete(pool, id).await?;
        removed += 1;
    }
    Ok(removed)
}
