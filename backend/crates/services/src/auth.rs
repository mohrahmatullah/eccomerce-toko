//! Registrasi dan sesi akun (change auth-rbac-isolation, tugas 2.x). Tugas 2.1: registrasi pembeli.

use crate::otp::{OtpError, OtpIssued, OtpPurpose, OtpService};
use crate::password::{hash_password, verify_password};
use crate::settings::SettingsService;
use crate::tokens::{
    generate_refresh_token, hash_refresh_token, Audience, Claims, TokenError, TokenService,
    ACCESS_TTL_SECS,
};
use cache::keys;
use cache::redis::RedisCache;
use chrono::{DateTime, Duration, Utc};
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
    /// Nomor/password salah atau akun tidak ada (pesan seragam).
    InvalidCredentials,
    /// Token/sesi tidak sah atau dicabut (UNAUTHENTICATED).
    Unauthenticated,
    /// Access token kedaluwarsa (TOKEN_EXPIRED).
    TokenExpired,
    /// Refresh token yang sudah dipakai dikirim lagi; family dicabut.
    ReuseDetected,
    Locked {
        retry_after_secs: u64,
    },
    Suspended {
        reason: Option<String>,
        until: Option<DateTime<Utc>>,
    },
    /// Kredensial benar tetapi akun milik role lain; `expected` = role endpoint.
    RoleMismatch {
        expected: Role,
    },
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Buyer,
    Seller,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Buyer => "BUYER",
            Self::Seller => "SELLER",
        }
    }
    fn other(self) -> Self {
        match self {
            Self::Buyer => Self::Seller,
            Self::Seller => Self::Buyer,
        }
    }
}

pub struct LoginInput {
    /// Sudah dinormalisasi.
    pub phone: String,
    pub password: String,
    pub otp_code: Option<String>,
}

#[derive(Debug, Clone)]
pub enum LoginOutcome {
    Session(Session),
    /// Perangkat baru: OTP `LOGIN_NEW_DEVICE` dikirim; ulangi login dengan `otp_code`.
    OtpRequired(OtpIssued),
}

/// Baris pengguna untuk login: id, hash, nama, status, alasan, sampai, terkunci sampai.
type LoginRow = (
    Uuid,
    String,
    String,
    String,
    Option<String>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
);

/// Baris refresh token: id, user, device, family, audience, kedaluwarsa, dipakai, dicabut, fingerprint.
type RefreshRow = (
    Uuid,
    Uuid,
    Uuid,
    Uuid,
    String,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    String,
);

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

/// Dependensi `AuthService`.
pub struct AuthDeps {
    pub pool: PgPool,
    pub otp: Arc<OtpService>,
    pub tokens: Arc<TokenService>,
    pub clock: Arc<dyn Clock>,
    pub settings: SettingsService,
    pub redis: Option<RedisCache>,
    pub pepper: Vec<u8>,
    pub tos_version: String,
}

pub struct AuthService {
    pool: PgPool,
    otp: Arc<OtpService>,
    tokens: Arc<TokenService>,
    clock: Arc<dyn Clock>,
    settings: SettingsService,
    redis: Option<RedisCache>,
    pepper: Vec<u8>,
    /// Hash palsu agar login nomor tak dikenal memakan waktu yang sama dengan nomor dikenal.
    dummy_hash: String,
    tos_version: String,
}

impl AuthService {
    pub fn new(d: AuthDeps) -> Self {
        let dummy_hash = hash_password(&d.pepper, "pengecoh-waktu-login").unwrap_or_default();
        Self {
            pool: d.pool,
            otp: d.otp,
            tokens: d.tokens,
            clock: d.clock,
            settings: d.settings,
            redis: d.redis,
            pepper: d.pepper,
            dummy_hash,
            tos_version: d.tos_version,
        }
    }

    pub fn tokens(&self) -> &TokenService {
        &self.tokens
    }

    async fn insert_refresh(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        user_id: Uuid,
        device_id: Uuid,
        aud: Audience,
        family: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> Result<String, AuthError> {
        let (raw, hash) = generate_refresh_token();
        sqlx::query(
            "INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(device_id)
        .bind(family.unwrap_or_else(Uuid::new_v4))
        .bind(hash)
        .bind(aud.as_str())
        .bind(now + Duration::days(REFRESH_TTL_DAYS))
        .execute(&mut **tx)
        .await?;
        Ok(raw)
    }

    async fn setting_i64(&self, key: &str) -> Result<i64, AuthError> {
        self.settings
            .get(key)
            .await
            .ok()
            .and_then(|v| v.as_i64())
            .ok_or_else(|| AuthError::Internal(format!("setting {key} tidak terbaca")))
    }

    async fn verify_pw(&self, hash: String, password: String) -> Result<bool, AuthError> {
        let pepper = self.pepper.clone();
        tokio::task::spawn_blocking(move || verify_password(&pepper, &hash, &password))
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))
    }

    /// Catat gagal login (terkunci untuk baris `FOR UPDATE`): jendela, ambang, dan kunci progresif x2.
    async fn record_failure(&self, user_id: Uuid, now: DateTime<Utc>) -> Result<(), AuthError> {
        let max = self.setting_i64("login_max_failures").await?.max(1);
        let window = self.setting_i64("login_fail_window_sec").await?;
        let base = self.setting_i64("login_lock_base_sec").await?;
        let cap = self.setting_i64("login_lock_max_sec").await?;
        let mut tx = self.pool.begin().await?;
        let (count, last, locked): (i32, Option<DateTime<Utc>>, Option<DateTime<Utc>>) = sqlx::query_as(
            "SELECT failed_login_count, last_failed_login_at, locked_until FROM users WHERE id=$1 FOR UPDATE",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
        let reference = last.into_iter().chain(locked).max();
        let stale = reference.is_some_and(|r| (now - r).num_seconds() > window);
        let count = i64::from(if stale { 0 } else { count }) + 1;
        let locked_until = if count % max == 0 {
            let level = u32::try_from(count / max - 1).unwrap_or(30).min(30);
            let secs = base.saturating_mul(1i64 << level).min(cap);
            Some(now + Duration::seconds(secs))
        } else {
            locked
        };
        sqlx::query(
            "UPDATE users SET failed_login_count=$2, last_failed_login_at=$3, locked_until=$4 WHERE id=$1",
        )
        .bind(user_id)
        .bind(i32::try_from(count).unwrap_or(i32::MAX))
        .bind(now)
        .bind(locked_until)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Login (`/auth/<role>/login`). Urutan: akun, kunci, password, status, perangkat (OTP bila baru).
    pub async fn login(
        &self,
        role: Role,
        aud: Audience,
        input: LoginInput,
        ctx: &ClientCtx,
    ) -> Result<LoginOutcome, AuthError> {
        let now = self.clock.now();
        let find = |r: Role| {
            sqlx::query_as::<_, LoginRow>(
                "SELECT id, password_hash, full_name, status::text, status_reason, status_until, locked_until \
                 FROM users WHERE phone_e164=$1 AND role=$2::user_role AND deleted_at IS NULL",
            )
            .bind(input.phone.clone())
            .bind(r.as_str())
            .fetch_optional(&self.pool)
        };
        let Some((user_id, hash, full_name, status, reason, until, locked_until)) =
            find(role).await?
        else {
            // Akun role lain dengan kredensial benar -> ROLE_MISMATCH; selain itu galat seragam.
            let other = find(role.other()).await?;
            let hash = other
                .as_ref()
                .map_or_else(|| self.dummy_hash.clone(), |r| r.1.clone());
            let ok = self.verify_pw(hash, input.password).await?;
            return Err(if ok && other.is_some() {
                AuthError::RoleMismatch { expected: role }
            } else {
                AuthError::InvalidCredentials
            });
        };
        if let Some(l) = locked_until.filter(|l| *l > now) {
            return Err(AuthError::Locked {
                retry_after_secs: u64::try_from((l - now).num_seconds().max(1)).unwrap_or(1),
            });
        }
        if !self.verify_pw(hash, input.password).await? {
            self.record_failure(user_id, now).await?;
            return Err(AuthError::InvalidCredentials);
        }
        match status.as_str() {
            "ACTIVE" => {}
            "SUSPENDED" => return Err(AuthError::Suspended { reason, until }),
            "BLACKLISTED" => return Err(AuthError::Blacklisted),
            _ => return Err(AuthError::InvalidCredentials),
        }

        let fingerprint = hex(&Sha256::digest(ctx.device_id.as_bytes()));
        let known: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM devices WHERE user_id=$1 AND device_fingerprint=$2")
                .bind(user_id)
                .bind(&fingerprint)
                .fetch_optional(&self.pool)
                .await?;
        let new_device = known.is_none();
        match (&known, &input.otp_code) {
            (None, None) => {
                let issued = self
                    .otp
                    .request(
                        &input.phone,
                        role.as_str(),
                        OtpPurpose::LoginNewDevice,
                        &ctx.ip,
                        &ctx.device_id,
                        true,
                    )
                    .await?;
                return Ok(LoginOutcome::OtpRequired(issued));
            }
            (None, Some(code)) => {
                self.otp
                    .verify(&input.phone, OtpPurpose::LoginNewDevice, code)
                    .await?;
            }
            (Some(_), _) => {}
        }

        let device_id = known.unwrap_or_else(Uuid::new_v4);
        let platform = if ctx.app_pkg.starts_with("com.daridanke.") {
            "android"
        } else {
            "web"
        };
        let mut tx = self.pool.begin().await?;
        if new_device {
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
        } else {
            sqlx::query("UPDATE devices SET last_seen_at=$2, app_version=$3 WHERE id=$1")
                .bind(device_id)
                .bind(now)
                .bind(&ctx.app_version)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "UPDATE users SET failed_login_count=0, last_failed_login_at=NULL, locked_until=NULL, last_login_at=$2 WHERE id=$1",
        )
        .bind(user_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        let refresh_token =
            Self::insert_refresh(&mut tx, user_id, device_id, aud, None, now).await?;
        tx.commit().await?;

        let (access_token, _) = self
            .tokens
            .issue(
                now.timestamp(),
                user_id,
                aud,
                role.as_str(),
                &ctx.app_pkg,
                device_id,
            )
            .map_err(|e| AuthError::Internal(format!("{e:?}")))?;
        Ok(LoginOutcome::Session(Session {
            access_token,
            access_expires_in: ACCESS_TTL_SECS,
            refresh_token,
            user: UserView {
                id: user_id,
                role: role.as_str(),
                full_name,
                phone_e164: input.phone,
                status: "ACTIVE",
            },
        }))
    }

    /// Rotasi refresh token (SEC-02): token lama bertanda `used_at`; pemakaian ulang mencabut seluruh family.
    pub async fn refresh(
        &self,
        aud: Audience,
        raw: &str,
        ctx: &ClientCtx,
    ) -> Result<Session, AuthError> {
        let now = self.clock.now();
        let fingerprint = hex(&Sha256::digest(ctx.device_id.as_bytes()));
        let mut tx = self.pool.begin().await?;
        let row: Option<RefreshRow> = sqlx::query_as(
            "SELECT r.id, r.user_id, r.device_id, r.family_id, r.audience, r.expires_at, r.used_at, r.revoked_at, \
                    d.device_fingerprint \
             FROM refresh_tokens r JOIN devices d ON d.id = r.device_id \
             WHERE r.token_hash = $1 FOR UPDATE OF r",
        )
        .bind(hash_refresh_token(raw))
        .fetch_optional(&mut *tx)
        .await?;
        let Some((id, user_id, device_id, family, audience, expires_at, used_at, revoked_at, fp)) =
            row
        else {
            return Err(AuthError::Unauthenticated);
        };
        if audience != aud.as_str()
            || fp != fingerprint
            || revoked_at.is_some()
            || expires_at <= now
        {
            return Err(AuthError::Unauthenticated);
        }
        if used_at.is_some() {
            sqlx::query(
                "UPDATE refresh_tokens SET revoked_at = $2 WHERE family_id = $1 AND revoked_at IS NULL",
            )
            .bind(family)
            .bind(now)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            return Err(AuthError::ReuseDetected);
        }
        let user: Option<(String, String, String, String)> = sqlx::query_as(
            "SELECT role::text, full_name, phone_e164, status::text FROM users \
             WHERE id = $1 AND deleted_at IS NULL AND phone_e164 IS NOT NULL",
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((role, full_name, phone, status)) = user.filter(|u| u.3 == "ACTIVE") else {
            return Err(AuthError::Unauthenticated);
        };
        let role: &'static str = match role.as_str() {
            "BUYER" => "BUYER",
            "SELLER" => "SELLER",
            _ => return Err(AuthError::Unauthenticated),
        };
        sqlx::query("UPDATE refresh_tokens SET used_at = $2 WHERE id = $1")
            .bind(id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE devices SET last_seen_at = $2, app_version = $3 WHERE id = $1")
            .bind(device_id)
            .bind(now)
            .bind(&ctx.app_version)
            .execute(&mut *tx)
            .await?;
        let refresh_token =
            Self::insert_refresh(&mut tx, user_id, device_id, aud, Some(family), now).await?;
        tx.commit().await?;
        let (access_token, _) = self
            .tokens
            .issue(now.timestamp(), user_id, aud, role, &ctx.app_pkg, device_id)
            .map_err(|e| AuthError::Internal(format!("{e:?}")))?;
        Ok(Session {
            access_token,
            access_expires_in: ACCESS_TTL_SECS,
            refresh_token,
            user: UserView {
                id: user_id,
                role,
                full_name,
                phone_e164: phone,
                status: if status == "ACTIVE" { "ACTIVE" } else { "" },
            },
        })
    }

    /// Verifikasi access token: tanda tangan, `app_pkg` = `X-App-Id`, lalu pencabutan
    /// (`sess:revoked:{jti}`, `user:revoked:{id}`; bila Redis tidak tersedia, jatuh ke DB).
    pub async fn authenticate(&self, token: &str, app_pkg: &str) -> Result<Claims, AuthError> {
        let now = self.clock.now();
        let claims = self
            .tokens
            .verify(token, now.timestamp())
            .map_err(|e| match e {
                TokenError::Expired => AuthError::TokenExpired,
                TokenError::Invalid => AuthError::Unauthenticated,
            })?;
        if claims.app_pkg != app_pkg {
            return Err(AuthError::Unauthenticated);
        }
        let (Ok(user_id), Ok(device_id)) =
            (Uuid::parse_str(&claims.sub), Uuid::parse_str(&claims.did))
        else {
            return Err(AuthError::Unauthenticated);
        };
        let redis_verdict = match &self.redis {
            Some(r) => {
                let jti = r.get(&keys::session_revoked(&claims.jti, 1)).await;
                let user = r.get(&keys::user_revoked(&claims.sub, 1)).await;
                match (jti, user) {
                    (Ok(j), Ok(u)) => {
                        let user_cut = u
                            .and_then(|v| v.parse::<i64>().ok())
                            .is_some_and(|t| claims.iat <= t);
                        Some(j.is_none() && !user_cut)
                    }
                    _ => None,
                }
            }
            None => None,
        };
        match redis_verdict {
            Some(true) => Ok(claims),
            Some(false) => Err(AuthError::Unauthenticated),
            None => {
                // Degradasi: sesi hidup bila perangkat masih punya refresh token yang belum dicabut.
                let alive: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM refresh_tokens WHERE user_id=$1 AND device_id=$2 \
                     AND revoked_at IS NULL AND expires_at > $3)",
                )
                .bind(user_id)
                .bind(device_id)
                .bind(now)
                .fetch_one(&self.pool)
                .await?;
                alive.then_some(claims).ok_or(AuthError::Unauthenticated)
            }
        }
    }

    /// Logout: cabut refresh token perangkat ini dan catat `jti` access token.
    pub async fn logout(&self, claims: &Claims) -> Result<(), AuthError> {
        let (Ok(user_id), Ok(device_id)) =
            (Uuid::parse_str(&claims.sub), Uuid::parse_str(&claims.did))
        else {
            return Err(AuthError::Unauthenticated);
        };
        let now = self.clock.now();
        sqlx::query(
            "UPDATE refresh_tokens SET revoked_at=$3 WHERE user_id=$1 AND device_id=$2 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .bind(device_id)
        .bind(now)
        .execute(&self.pool)
        .await?;
        if let Some(r) = &self.redis {
            let remaining = u64::try_from((claims.exp - now.timestamp()).max(1)).unwrap_or(1);
            if let Err(e) = r
                .set(&keys::session_revoked(&claims.jti, remaining), "1")
                .await
            {
                // DB sudah mencabut; fallback DB di `authenticate` menutup celah saat Redis pulih.
                tracing::warn!(error = %e, "gagal mencatat sess:revoked");
            }
        }
        Ok(())
    }

    /// Profil sendiri (`GET /me`).
    pub async fn me(&self, user_id: Uuid) -> Result<UserView, AuthError> {
        let row: Option<(String, String, String, String)> = sqlx::query_as(
            "SELECT role::text, full_name, phone_e164, status::text FROM users \
             WHERE id=$1 AND deleted_at IS NULL AND phone_e164 IS NOT NULL",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        let (role, full_name, phone_e164, status) = row.ok_or(AuthError::Unauthenticated)?;
        Ok(UserView {
            id: user_id,
            role: match role.as_str() {
                "BUYER" => "BUYER",
                "SELLER" => "SELLER",
                _ => "ADMIN",
            },
            full_name,
            phone_e164,
            status: match status.as_str() {
                "ACTIVE" => "ACTIVE",
                "SUSPENDED" => "SUSPENDED",
                "BLACKLISTED" => "BLACKLISTED",
                "DELETED" => "DELETED",
                _ => "PENDING_VERIFICATION",
            },
        })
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
        let refresh_raw =
            Self::insert_refresh(&mut tx, user_id, device_id, Audience::Buyer, None, now).await?;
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
