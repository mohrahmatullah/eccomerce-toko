//! Pendaftaran toko dan KYC (SEL-AUTH-01, G11): wizard 4 langkah berujung `PENDING_REVIEW`.
//! NIK hanya tersimpan sebagai hash unik, 4 digit terakhir, dan ciphertext AES-GCM.

use crate::crypto::Keyring;
use crate::settings::SettingsService;
use domain::store_rules::{last4, radius_in_bounds, slugify, valid_nik, valid_store_name};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

const NIK_AAD: &[u8] = b"stores.ktp_enc";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnboardError {
    /// `(field, issue, pesan opsional)`.
    Validation(&'static str, &'static str, Option<&'static str>),
    /// Pesan 409 `ALREADY_EXISTS`.
    AlreadyExists(&'static str),
    OutOfServiceArea,
    /// Jeda perubahan lokasi belum lewat; membawa jumlah hari dari setting.
    LocationCooldown(i64),
    Internal(String),
}

fn ie(e: impl std::fmt::Display) -> OnboardError {
    OnboardError::Internal(e.to_string())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub lat: f64,
    pub lng: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KycMedia {
    pub ktp: Uuid,
    pub selfie_ktp: Option<Uuid>,
    pub store_front: Uuid,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnboardingInput {
    pub name: String,
    pub description: Option<String>,
    pub address_text: String,
    pub location: Point,
    pub radius_m: i64,
    pub ktp_nik: String,
    pub media: KycMedia,
    pub accept_partner_terms: bool,
}

pub struct OnboardingService {
    pool: PgPool,
    settings: SettingsService,
    keyring: std::sync::Arc<Keyring>,
    pepper: Vec<u8>,
}

/// `sha256(pepper‖nik)`: hash unik untuk deteksi satu KTP di banyak toko.
pub fn ktp_hash(pepper: &[u8], nik: &str) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(pepper);
    h.update(nik.as_bytes());
    h.finalize().to_vec()
}

impl OnboardingService {
    pub fn new(
        pool: PgPool,
        settings: SettingsService,
        keyring: std::sync::Arc<Keyring>,
        pepper: Vec<u8>,
    ) -> Self {
        Self {
            pool,
            settings,
            keyring,
            pepper,
        }
    }

    pub async fn setting_i64(&self, key: &str) -> Result<i64, OnboardError> {
        self.settings
            .get(key)
            .await
            .map_err(ie)?
            .as_i64()
            .ok_or_else(|| OnboardError::Internal(format!("setting {key} bukan bilangan")))
    }

    /// Rentang radius global dari `system_settings` (FRD §4.0).
    pub async fn radius_bounds(&self) -> Result<(i64, i64), OnboardError> {
        Ok((
            self.setting_i64("radius_global_min_m").await?,
            self.setting_i64("radius_global_max_m").await?,
        ))
    }

    /// Ajukan lokasi baru ke `pending_location` (SEL-STO-04). Lokasi aktif tidak berubah sampai admin menyetujui.
    pub async fn request_location_change(
        &self,
        owner: Uuid,
        p: &Point,
    ) -> Result<Uuid, OnboardError> {
        if !(-90.0..=90.0).contains(&p.lat) || !(-180.0..=180.0).contains(&p.lng) {
            return Err(OnboardError::Validation("location", "OUT_OF_RANGE", None));
        }
        let days = self
            .setting_i64("store_location_change_cooldown_days")
            .await?;
        let (any, covered): (bool, bool) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM service_areas WHERE is_active), \
                    EXISTS (SELECT 1 FROM service_areas WHERE is_active AND \
                            ST_Covers(area, ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography))",
        )
        .bind(p.lng)
        .bind(p.lat)
        .fetch_one(&self.pool)
        .await
        .map_err(ie)?;
        if any && !covered {
            return Err(OnboardError::OutOfServiceArea);
        }
        // Satu pernyataan atomik: cooldown diperiksa dan titik disimpan bersama (tanpa celah balapan).
        let row: Option<Uuid> = sqlx::query_scalar(
            "UPDATE stores SET pending_location = ST_SetSRID(ST_MakePoint($2, $3), 4326)::geography, \
                    location_requested_at = now() \
             WHERE owner_id = $1 \
               AND COALESCE(GREATEST(location_changed_at, location_requested_at), '-infinity'::timestamptz) \
                   <= now() - make_interval(days => $4::int) \
             RETURNING id",
        )
        .bind(owner)
        .bind(p.lng)
        .bind(p.lat)
        .bind(days)
        .fetch_optional(&self.pool)
        .await
        .map_err(ie)?;
        match row {
            Some(id) => Ok(id),
            None => {
                let exists: bool =
                    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM stores WHERE owner_id = $1)")
                        .bind(owner)
                        .fetch_one(&self.pool)
                        .await
                        .map_err(ie)?;
                if exists {
                    Err(OnboardError::LocationCooldown(days))
                } else {
                    Err(OnboardError::Validation("store", "NOT_FOUND", None))
                }
            }
        }
    }

    pub async fn submit(&self, owner: Uuid, i: &OnboardingInput) -> Result<Uuid, OnboardError> {
        let name = i.name.trim();
        if !valid_store_name(name) {
            return Err(OnboardError::Validation("name", "LENGTH_3_60", None));
        }
        if i.address_text.trim().is_empty() || i.address_text.chars().count() > 300 {
            return Err(OnboardError::Validation("address_text", "INVALID", None));
        }
        if !(-90.0..=90.0).contains(&i.location.lat) || !(-180.0..=180.0).contains(&i.location.lng)
        {
            return Err(OnboardError::Validation("location", "OUT_OF_RANGE", None));
        }
        let (min, max) = self.radius_bounds().await?;
        if !radius_in_bounds(i.radius_m, min, max) {
            return Err(OnboardError::Validation(
                "radius_m",
                "OUT_OF_BOUNDS",
                Some("Radius harus antara batas minimum dan maksimum."),
            ));
        }
        if !valid_nik(&i.ktp_nik) {
            return Err(OnboardError::Validation("ktp_nik", "INVALID_NIK", None));
        }
        if !i.accept_partner_terms {
            return Err(OnboardError::Validation(
                "accept_partner_terms",
                "REQUIRED",
                None,
            ));
        }
        let Some(selfie) = i.media.selfie_ktp else {
            return Err(OnboardError::Validation(
                "media.selfie_ktp",
                "REQUIRED",
                Some("Lengkapi semua dokumen KYC."),
            ));
        };
        let docs = [
            ("KTP", "KTP", i.media.ktp),
            ("SELFIE_KTP", "SELFIE", selfie),
            ("STORE_FRONT", "STORE", i.media.store_front),
        ];
        for (_, purpose, id) in docs {
            let ok: Option<bool> = sqlx::query_scalar(
                "SELECT verified_at IS NOT NULL FROM media_files WHERE id = $1 AND owner_id = $2 AND purpose = $3",
            )
            .bind(id)
            .bind(owner)
            .bind(purpose)
            .fetch_optional(&self.pool)
            .await
            .map_err(ie)?;
            if ok != Some(true) {
                return Err(OnboardError::Validation(
                    "media",
                    "NOT_FOUND_OR_UNVERIFIED",
                    Some("Lengkapi semua dokumen KYC."),
                ));
            }
        }
        let existing: Option<(Uuid, String)> =
            sqlx::query_as("SELECT id, status::text FROM stores WHERE owner_id = $1")
                .bind(owner)
                .fetch_optional(&self.pool)
                .await
                .map_err(ie)?;
        // Toko REJECTED boleh dikirim ulang (E06); status lain tetap 409.
        let resubmit = match existing {
            Some((id, status)) if status == "REJECTED" => Some(id),
            Some(_) => return Err(OnboardError::AlreadyExists("Toko sudah terdaftar.")),
            None => None,
        };
        // Titik di luar semua poligon aktif ditolak; tanpa poligon aktif, area bebas.
        let (any, covered): (bool, bool) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM service_areas WHERE is_active), \
                    EXISTS (SELECT 1 FROM service_areas WHERE is_active AND \
                            ST_Covers(area, ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography))",
        )
        .bind(i.location.lng)
        .bind(i.location.lat)
        .fetch_one(&self.pool)
        .await
        .map_err(ie)?;
        if any && !covered {
            return Err(OnboardError::OutOfServiceArea);
        }
        let hash = ktp_hash(&self.pepper, &i.ktp_nik);
        let enc = self
            .keyring
            .encrypt(i.ktp_nik.as_bytes(), NIK_AAD)
            .map_err(ie)?;
        let store_id = resubmit.unwrap_or_else(Uuid::new_v4);
        let slug = format!("{}-{}", slugify(name), &store_id.simple().to_string()[..6]);
        let mut tx = self.pool.begin().await.map_err(ie)?;
        let res = if resubmit.is_some() {
            // Alasan penolakan lama tetap di admin_audit_logs; baris toko dipakai ulang.
            sqlx::query(
                "UPDATE stores SET name = $3, slug = $4, description = $5, address_text = $6, \
                        location = ST_SetSRID(ST_MakePoint($7, $8), 4326)::geography, delivery_radius_m = $9, \
                        status = 'PENDING_REVIEW', status_reason = NULL, ktp_hash = $10, ktp_last4 = $11, ktp_enc = $12 \
                 WHERE id = $2 AND owner_id = $1 AND status = 'REJECTED'",
            )
        } else {
            sqlx::query(
                "INSERT INTO stores (id, owner_id, name, slug, description, address_text, location, delivery_radius_m, \
                                     status, ktp_hash, ktp_last4, ktp_enc) \
                 VALUES ($2, $1, $3, $4, $5, $6, ST_SetSRID(ST_MakePoint($7, $8), 4326)::geography, $9, \
                         'PENDING_REVIEW', $10, $11, $12)",
            )
        }
        .bind(owner)
        .bind(store_id)
        .bind(name)
        .bind(&slug)
        .bind(i.description.as_deref().map(str::trim))
        .bind(i.address_text.trim())
        .bind(i.location.lng)
        .bind(i.location.lat)
        .bind(i.radius_m as i32)
        .bind(&hash)
        .bind(last4(&i.ktp_nik))
        .bind(&enc)
        .execute(&mut *tx)
        .await;
        if let Err(e) = res {
            if let sqlx::Error::Database(d) = &e {
                if d.code().as_deref() == Some("23505") {
                    let c = d.constraint().unwrap_or("");
                    if c.contains("ktp_hash") {
                        return Err(OnboardError::AlreadyExists(
                            "KTP sudah terdaftar pada toko lain.",
                        ));
                    }
                    if c.contains("owner_id") {
                        return Err(OnboardError::AlreadyExists("Toko sudah terdaftar."));
                    }
                }
            }
            return Err(ie(e));
        }
        if resubmit.is_some() {
            sqlx::query("DELETE FROM store_documents WHERE store_id = $1")
                .bind(store_id)
                .execute(&mut *tx)
                .await
                .map_err(ie)?;
        }
        for (doc_type, _, media_id) in docs {
            sqlx::query(
                "INSERT INTO store_documents (id, store_id, doc_type, media_id) VALUES (gen_random_uuid(), $1, $2, $3)",
            )
            .bind(store_id)
            .bind(doc_type)
            .bind(media_id)
            .execute(&mut *tx)
            .await
            .map_err(ie)?;
        }
        sqlx::query("DELETE FROM store_onboarding_drafts WHERE owner_id = $1")
            .bind(owner)
            .execute(&mut *tx)
            .await
            .map_err(ie)?;
        tx.commit().await.map_err(ie)?;
        Ok(store_id)
    }
}
