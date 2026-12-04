//! Registrasi dan sesi akun (change auth-rbac-isolation, tugas 2.x). Tugas 2.1: registrasi pembeli.

use crate::otp::{OtpError, OtpIssued, OtpPurpose, OtpService};
use crate::password::hash_password;
use crate::tokens::{generate_refresh_token, Audience, TokenService, ACCESS_TTL_SECS};
use chrono::Duration;
use domain::clock::Clock;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// Umur refresh token (FRD SEC-02: 30 hari).
pub const REFRESH_TTL_DAYS: i64 = 30;

/// Normalisasi nomor ke E.164 Indonesia: `08…`, `62…`, `+62…` (spasi, strip, titik, kurung dibuang).
/// `None` bila bukan `+62` diikuti 8–12 digit (cocok dengan CHECK `users_phone_fmt`).
pub fn normalize_phone(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '.' | '(' | ')'))
        .collect();
    let national = if let Some(r) = cleaned.strip_prefix("+62") {
        r
    } else if let Some(r) = cleaned.strip_prefix("62") {
        r
    } else {
        cleaned.strip_prefix('0')?
    };
    let ok = (8..=12).contains(&national.len()) && national.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| format!("+62{national}"))
}

/// Hash nilai blacklist: HMAC-SHA256(pepper, `jenis|nilai`) [DERIVED]; `blacklists.value_hash` tidak menyimpan data mentah.
pub fn blacklist_hash(pepper: &[u8], kind: &str, value: &str) -> Vec<u8> {
    let mut mac =
        <Hmac<Sha256> as KeyInit>::new_from_slice(pepper).expect("HMAC menerima kunci apa pun");
    mac.update(kind.as_bytes());
    mac.update(b"|");
    mac.update(value.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

#[derive(Debug, PartialEq, Eq)]
pub enum AuthError {
    Blacklisted,
    AlreadyExists,
    Otp(OtpError),
    Internal(String),
}

impl From<sqlx::Error> for AuthError {
    fn from(e: sqlx::Error) -> Self {
        if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("23505") {
            return Self::AlreadyExists;
        }
        Self::Internal(e.to_string())
    }
}

impl From<OtpError> for AuthError {
    fn from(e: OtpError) -> Self {
        Self::Otp(e)
    }
}

/// Konteks klien dari header (`X-Device-Id`, `X-App-Id`, `X-App-Version`) dan alamat IP.
#[derive(Debug, Clone)]
pub struct ClientCtx {
    pub ip: String,
    pub device_id: String,
    pub app_pkg: String,
    pub app_version: Option<String>,
}

pub struct RegisterBuyer {
    /// Sudah dinormalisasi (`normalize_phone`).
    pub phone: String,
    pub full_name: String,
    pub password: String,
    pub otp_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserView {
    pub id: Uuid,
    pub role: &'static str,
    pub full_name: String,
    pub phone_e164: String,
    pub status: &'static str,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub access_token: String,
    pub access_expires_in: i64,
    pub refresh_token: String,
    pub user: UserView,
}

pub struct AuthService {
    pool: PgPool,
    otp: Arc<OtpService>,
    tokens: Arc<TokenService>,
    clock: Arc<dyn Clock>,
    pepper: Vec<u8>,
    tos_version: String,
}

impl AuthService {
    pub fn new(
        pool: PgPool,
        otp: Arc<OtpService>,
        tokens: Arc<TokenService>,
        clock: Arc<dyn Clock>,
        pepper: Vec<u8>,
        tos_version: String,
    ) -> Self {
        Self {
            pool,
            otp,
            tokens,
            clock,
            pepper,
            tos_version,
        }
    }

    pub fn tokens(&self) -> &TokenService {
        &self.tokens
    }

    async fn phone_blacklisted(&self, phone: &str) -> Result<bool, AuthError> {
        let hash = blacklist_hash(&self.pepper, "PHONE", phone);
        let hit: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM blacklists WHERE kind='PHONE' AND value_hash=$1 \
             AND (expires_at IS NULL OR expires_at > now()))",
        )
        .bind(hash)
        .fetch_one(&self.pool)
        .await?;
        Ok(hit)
    }

    /// OTP registrasi. Respons seragam (E09): nomor yang sudah punya akun pembeli atau diblokir
    /// diproses sama persis tetapi tidak dikirimi kode.
    pub async fn request_register_otp(
        &self,
        phone: &str,
        ctx: &ClientCtx,
    ) -> Result<OtpIssued, AuthError> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM users WHERE phone_e164=$1 AND role='BUYER' AND deleted_at IS NULL)",
        )
        .bind(phone)
        .fetch_one(&self.pool)
        .await?;
        let deliver = !exists && !self.phone_blacklisted(phone).await?;
        Ok(self
            .otp
            .request(
                phone,
                "BUYER",
                OtpPurpose::Register,
                &ctx.ip,
                &ctx.device_id,
                deliver,
            )
            .await?)
    }

    /// Registrasi pembeli: blacklist, OTP, lalu akun `ACTIVE` + profil + perangkat + refresh token dalam satu transaksi.
    pub async fn register_buyer(
        &self,
        input: RegisterBuyer,
        ctx: &ClientCtx,
    ) -> Result<Session, AuthError> {
        if self.phone_blacklisted(&input.phone).await? {
            return Err(AuthError::Blacklisted);
        }
        self.otp
            .verify(&input.phone, OtpPurpose::Register, &input.otp_code)
            .await?;

        let pepper = self.pepper.clone();
        let password = input.password;
        let hash = tokio::task::spawn_blocking(move || hash_password(&pepper, &password))
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?
            .map_err(AuthError::Internal)?;

        let now = self.clock.now();
        let user_id = Uuid::new_v4();
        let device_id = Uuid::new_v4();
        let fingerprint = hex(&Sha256::digest(ctx.device_id.as_bytes()));
        let platform = if ctx.app_pkg.starts_with("com.daridanke.") {
            "android"
        } else {
            "web"
        };
        let (refresh_raw, refresh_hash) = generate_refresh_token();

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO users (id, role, phone_e164, password_hash, full_name, status, phone_verified_at, \
             tos_version, tos_accepted_at, last_login_at) \
             VALUES ($1, 'BUYER', $2, $3, $4, 'ACTIVE', $5, $6, $5, $5)",
        )
        .bind(user_id)
        .bind(&input.phone)
        .bind(&hash)
        .bind(&input.full_name)
        .bind(now)
        .bind(&self.tos_version)
        .execute(&mut *tx)
        .await?;
        sqlx::query("INSERT INTO buyer_profiles (user_id) VALUES ($1)")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, app_version, first_seen_at, last_seen_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $7)",
        )
        .bind(device_id)
        .bind(user_id)
        .bind(&fingerprint)
        .bind(platform)
        .bind(&ctx.app_pkg)
        .bind(&ctx.app_version)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(device_id)
        .bind(Uuid::new_v4())
        .bind(refresh_hash)
        .bind(Audience::Buyer.as_str())
        .bind(now + Duration::days(REFRESH_TTL_DAYS))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        let (access_token, _) = self
            .tokens
            .issue(
                now.timestamp(),
                user_id,
                Audience::Buyer,
                "BUYER",
                &ctx.app_pkg,
                device_id,
            )
            .map_err(|e| AuthError::Internal(format!("{e:?}")))?;
        Ok(Session {
            access_token,
            access_expires_in: ACCESS_TTL_SECS,
            refresh_token: refresh_raw,
            user: UserView {
                id: user_id,
                role: "BUYER",
                full_name: input.full_name,
                phone_e164: input.phone,
                status: "ACTIVE",
            },
        })
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_indonesian_numbers() {
        assert_eq!(
            normalize_phone("081234567890").as_deref(),
            Some("+6281234567890")
        );
        assert_eq!(
            normalize_phone("+6281234567890").as_deref(),
            Some("+6281234567890")
        );
        assert_eq!(
            normalize_phone("62 812-3456-7890").as_deref(),
            Some("+6281234567890")
        );
        assert_eq!(
            normalize_phone("(0812) 3456 7890").as_deref(),
            Some("+6281234567890")
        );
        assert_eq!(normalize_phone("12345"), None);
        assert_eq!(normalize_phone("0812"), None);
        assert_eq!(normalize_phone("08123456789012345"), None);
        assert_eq!(normalize_phone("0812abc45678"), None);
        assert_eq!(normalize_phone(""), None);
    }

    #[test]
    fn blacklist_hash_is_keyed_and_kind_bound() {
        let a = blacklist_hash(b"k1", "PHONE", "+6281");
        assert_eq!(a.len(), 32);
        assert_ne!(a, blacklist_hash(b"k2", "PHONE", "+6281"));
        assert_ne!(a, blacklist_hash(b"k1", "DEVICE", "+6281"));
    }
}
