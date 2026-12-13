//! Registrasi dan sesi akun (change auth-rbac-isolation, tugas 2.x). Tugas 2.1: registrasi pembeli.

mod admin;
pub use admin::{AdminCtx, AdminLoginOutcome, AdminSession, AdminUser, EnrollInfo};

use crate::crypto::Keyring;
use crate::otp::{OtpError, OtpIssued, OtpPurpose, OtpService};
use crate::password::{hash_password, verify_password};
use crate::settings::SettingsService;
use crate::tokens::{
    generate_refresh_token, hash_refresh_token, Audience, Claims, TokenError, TokenService,
    ACCESS_TTL_SECS,
};
use cache::keys::{self, Digest as KeyDigest};
use cache::redis::RedisCache;
use chrono::{DateTime, Duration, Utc};
use domain::clock::Clock;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// Nomor pengganti pada akun yang dihapus (lolos CHECK `users_phone_fmt`; indeks unik mengabaikan baris terhapus).
pub const ANON_PHONE: &str = "+620000000000";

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
    /// Password saat ini salah pada ganti password.
    WrongCurrentPassword,
    /// Nomor baru sama dengan nomor sekarang.
    SamePhone,
    /// Kode TOTP/pemulihan salah.
    InvalidMfaCode,
    /// Aksi sensitif butuh autentikasi ulang.
    ReauthRequired,
    /// Peran admin tidak punya izin.
    ForbiddenRole,
    /// Token CSRF hilang atau salah.
    CsrfInvalid,
    /// Perangkat sudah dipakai oleh `limit` akun pembeli.
    DeviceAccountLimit {
        limit: i64,
    },
    /// Nomor belum terverifikasi OTP.
    PhoneNotVerified,
    /// Objek bukan milik pemanggil atau tidak ada (404).
    NotFound,
    /// Hapus akun ditolak: masih ada order aktif atau sengketa terbuka.
    HasActiveOrders,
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
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "BUYER" => Some(Self::Buyer),
            "SELLER" => Some(Self::Seller),
            _ => None,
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

pub struct RegisterInput {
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
pub struct SessionInfo {
    pub id: Uuid,
    pub platform: String,
    pub app_pkg: String,
    pub app_version: Option<String>,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub current: bool,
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
    pub keyring: Arc<Keyring>,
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
    keyring: Arc<Keyring>,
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
            keyring: d.keyring,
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
        let rule = self.lock_rule().await?;
        let mut tx = self.pool.begin().await?;
        let (count, last, locked): (i32, Option<DateTime<Utc>>, Option<DateTime<Utc>>) = sqlx::query_as(
            "SELECT failed_login_count, last_failed_login_at, locked_until FROM users WHERE id=$1 FOR UPDATE",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
        let (count, locked_until) = next_failure_state(&rule, i64::from(count), last, locked, now);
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

    async fn lock_rule(&self) -> Result<LockRule, AuthError> {
        Ok(LockRule {
            max: self.setting_i64("login_max_failures").await?.max(1),
            window: self.setting_i64("login_fail_window_sec").await?,
            base: self.setting_i64("login_lock_base_sec").await?,
            cap: self.setting_i64("login_lock_max_sec").await?,
        })
    }

    fn ghost_key(subject: &str, ttl_secs: u64) -> keys::Key {
        keys::login_fail(&KeyDigest::of(subject), ttl_secs)
    }

    /// Sisa detik kunci untuk identitas yang TIDAK ada di database (nomor/email tak terdaftar). Meniru kunci
    /// akun nyata agar respons `ACCOUNT_LOCKED` tidak menjadi oracle keberadaan akun (VULN-004).
    /// Redis tidak tersedia: tidak ada kunci bayangan (degradasi; akun nyata tetap terkunci lewat database).
    async fn ghost_lock_remaining(&self, subject: &str, now: DateTime<Utc>) -> Option<u64> {
        let raw = self
            .redis
            .as_ref()?
            .get(&Self::ghost_key(subject, 900))
            .await
            .ok()??;
        let (_, _, locked) = decode_ghost(&raw)?;
        let secs = (locked? - now).num_seconds();
        (secs > 0).then(|| u64::try_from(secs).unwrap_or(1))
    }

    /// Catat gagal login untuk identitas yang tidak ada, dengan aturan yang sama seperti `record_failure`.
    async fn ghost_record_failure(
        &self,
        subject: &str,
        now: DateTime<Utc>,
    ) -> Result<(), AuthError> {
        let Some(redis) = &self.redis else {
            return Ok(());
        };
        let rule = self.lock_rule().await?;
        let (count, last, locked) = redis
            .get(&Self::ghost_key(subject, 900))
            .await
            .ok()
            .flatten()
            .and_then(|raw| decode_ghost(&raw))
            .unwrap_or((0, None, None));
        let (count, locked_until) = next_failure_state(&rule, count, last, locked, now);
        let keep = locked_until
            .map_or(0, |l| (l - now).num_seconds().max(0))
            .max(rule.window);
        let ttl = u64::try_from(keep).unwrap_or(900);
        let value = format!(
            "{count},{},{}",
            now.timestamp_millis(),
            locked_until.map_or(0, |l| l.timestamp_millis())
        );
        let _ = redis.set(&Self::ghost_key(subject, ttl), &value).await;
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
        if self.origin_blocked(&ctx.device_id, &ctx.ip).await? {
            return Err(AuthError::Blacklisted);
        }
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
            let subject = format!("{}|{}", role.as_str(), input.phone);
            // Identitas tak dikenal dikunci persis seperti akun nyata (VULN-004: tanpa oracle keberadaan akun).
            if let Some(retry_after_secs) = self.ghost_lock_remaining(&subject, now).await {
                return Err(AuthError::Locked { retry_after_secs });
            }
            let hash = other
                .as_ref()
                .map_or_else(|| self.dummy_hash.clone(), |r| r.1.clone());
            let ok = self.verify_pw(hash, input.password).await?;
            if ok && other.is_some() {
                return Err(AuthError::RoleMismatch { expected: role });
            }
            self.ghost_record_failure(&subject, now).await?;
            return Err(AuthError::InvalidCredentials);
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
        if self.phone_blacklisted(&input.phone).await? {
            return Err(AuthError::Blacklisted);
        }
        match status.as_str() {
            "ACTIVE" => {}
            "SUSPENDED" => return Err(AuthError::Suspended { reason, until }),
            "BLACKLISTED" => return Err(AuthError::Blacklisted),
            _ => return Err(AuthError::InvalidCredentials),
        }

        let fingerprint = hex(&Sha256::digest(ctx.device_id.as_bytes()));
        let known_row: Option<(Uuid, DateTime<Utc>)> = sqlx::query_as(
            "SELECT id, session_valid_after FROM devices WHERE user_id=$1 AND device_fingerprint=$2",
        )
        .bind(user_id)
        .bind(&fingerprint)
        .fetch_optional(&self.pool)
        .await?;
        let known = known_row.map(|r| r.0);
        let valid_after = known_row.map_or(DateTime::UNIX_EPOCH, |r| r.1);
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
                iat_for(now, valid_after),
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
            sqlx::query("UPDATE devices SET session_valid_after=$2 WHERE id=$1")
                .bind(device_id)
                .bind(ceil_secs(now))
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
        let valid_after: DateTime<Utc> =
            sqlx::query_scalar("SELECT session_valid_after FROM devices WHERE id = $1")
                .bind(device_id)
                .fetch_one(&mut *tx)
                .await?;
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
            .issue(
                iat_for(now, valid_after),
                user_id,
                aud,
                role,
                &ctx.app_pkg,
                device_id,
            )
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
        // jti dicabut (logout): tolak cepat lewat Redis bila tersedia.
        if let Some(r) = &self.redis {
            if let Ok(Some(_)) = r.get(&keys::session_revoked(&claims.jti, 1)).await {
                return Err(AuthError::Unauthenticated);
            }
        }
        // Sumber kebenaran: perangkat masih punya refresh token hidup dan akun ACTIVE. Ini menutup
        // logout, reuse, reset/ganti password, dan suspend tanpa membandingkan `iat` (resolusi detik).
        let (alive, min_iat): (bool, i64) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM refresh_tokens r JOIN users u ON u.id = r.user_id \
             JOIN devices d ON d.id = r.device_id \
             WHERE r.user_id=$1 AND r.device_id=$2 AND r.revoked_at IS NULL AND r.expires_at > $3 \
             AND d.session_valid_after <= to_timestamp($4::float8) \
             AND u.status='ACTIVE' AND u.deleted_at IS NULL), \
             COALESCE((SELECT (value #>> '{}')::bigint FROM system_settings WHERE key='auth_min_iat'), 0)",
        )
        .bind(user_id)
        .bind(device_id)
        .bind(now)
        .bind(claims.iat as f64)
        .fetch_one(&self.pool)
        .await?;
        // Pencabutan massal (`sessions:revoke-all`): token yang terbit sebelum ambang dianggap kedaluwarsa.
        if claims.iat < min_iat {
            return Err(AuthError::TokenExpired);
        }
        alive.then_some(claims).ok_or(AuthError::Unauthenticated)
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
        sqlx::query("UPDATE devices SET session_valid_after=$2 WHERE id=$1")
            .bind(device_id)
            .bind(ceil_secs(now))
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

    /// Sesi aktif milik sendiri (satu per perangkat yang masih punya refresh token hidup).
    pub async fn sessions(&self, claims: &Claims) -> Result<Vec<SessionInfo>, AuthError> {
        let (user_id, current) = Self::ids(claims)?;
        type Row = (
            Uuid,
            String,
            String,
            Option<String>,
            DateTime<Utc>,
            DateTime<Utc>,
        );
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT d.id, d.platform, d.app_pkg, d.app_version, d.first_seen_at, d.last_seen_at FROM devices d \
             WHERE d.user_id = $1 AND EXISTS (SELECT 1 FROM refresh_tokens r WHERE r.device_id = d.id \
               AND r.revoked_at IS NULL AND r.expires_at > $2) \
             ORDER BY d.last_seen_at DESC, d.id",
        )
        .bind(user_id)
        .bind(self.clock.now())
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, platform, app_pkg, app_version, first_seen_at, last_seen_at)| SessionInfo {
                    id,
                    platform,
                    app_pkg,
                    app_version,
                    first_seen_at,
                    last_seen_at,
                    current: id == current,
                },
            )
            .collect())
    }

    /// Cabut sesi satu perangkat milik sendiri. Id milik orang lain atau tidak ada -> `NotFound` (IDOR).
    pub async fn revoke_session(&self, claims: &Claims, session_id: Uuid) -> Result<(), AuthError> {
        let (user_id, _) = Self::ids(claims)?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await?;
        let owned: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM devices WHERE id = $1 AND user_id = $2 FOR UPDATE")
                .bind(session_id)
                .bind(user_id)
                .fetch_optional(&mut *tx)
                .await?;
        owned.ok_or(AuthError::NotFound)?;
        sqlx::query(
            "UPDATE refresh_tokens SET revoked_at=$2 WHERE device_id=$1 AND revoked_at IS NULL",
        )
        .bind(session_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE devices SET session_valid_after=$2 WHERE id=$1")
            .bind(session_id)
            .bind(ceil_secs(now))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Guard pembuatan order (SEC-20): nomor harus sudah terverifikasi OTP.
    pub async fn require_verified_phone(&self, user_id: Uuid) -> Result<(), AuthError> {
        let verified: Option<bool> = sqlx::query_scalar(
            "SELECT phone_verified_at IS NOT NULL FROM users WHERE id=$1 AND deleted_at IS NULL",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        match verified {
            Some(true) => Ok(()),
            Some(false) => Err(AuthError::PhoneNotVerified),
            None => Err(AuthError::Unauthenticated),
        }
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

    /// Perangkat (cache `dev:blocked:{fp}` 5 menit, jatuh ke DB bila Redis mati) atau IP ada di blacklist.
    pub async fn origin_blocked(&self, device_id: &str, ip: &str) -> Result<bool, AuthError> {
        let now = self.clock.now();
        let fp = hex(&Sha256::digest(device_id.as_bytes()));
        let key = keys::device_blocked(&keys::Digest::of(&fp));
        let cached = match &self.redis {
            Some(r) => r.get(&key).await.ok().flatten(),
            None => None,
        };
        let device = match cached.as_deref() {
            Some("1") => true,
            Some("0") => false,
            _ => {
                let h = blacklist_hash(&self.pepper, "DEVICE", &fp);
                let mut conn = self.pool.acquire().await?;
                let hit = db::fraud::is_blacklisted(&mut conn, "DEVICE", &h, now).await?;
                if let Some(r) = &self.redis {
                    let _ = r.set(&key, if hit { "1" } else { "0" }).await;
                }
                hit
            }
        };
        if device {
            return Ok(true);
        }
        let h = blacklist_hash(&self.pepper, "IP", ip);
        let mut conn = self.pool.acquire().await?;
        Ok(db::fraud::is_blacklisted(&mut conn, "IP", &h, now).await?)
    }

    /// Hapus cache blokir perangkat (admin menambah atau mencabut blacklist DEVICE).
    pub async fn invalidate_device_cache(&self, fingerprint: &str) {
        if let Some(r) = &self.redis {
            let _ = r
                .del(&keys::device_blocked(&keys::Digest::of(fingerprint)))
                .await;
        }
    }

    /// HMAC nilai blacklist dengan pepper layanan.
    pub fn hash_blacklist(&self, kind: &str, value: &str) -> Vec<u8> {
        blacklist_hash(&self.pepper, kind, value)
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

    /// OTP tanpa login (`REGISTER`, `RESET_PASSWORD`). Respons seragam (E09): kasus yang tidak boleh
    /// (akun sudah ada saat daftar, akun tidak ada saat reset, diblokir) diproses sama persis tetapi tidak dikirimi kode.
    pub async fn request_otp(
        &self,
        role: Role,
        purpose: OtpPurpose,
        phone: &str,
        ctx: &ClientCtx,
    ) -> Result<OtpIssued, AuthError> {
        let exists = self.account_exists(role, phone).await?;
        let deliver = match purpose {
            OtpPurpose::Register => !exists && !self.phone_blacklisted(phone).await?,
            OtpPurpose::ResetPassword => exists,
            _ => false,
        };
        Ok(self
            .otp
            .request(
                phone,
                role.as_str(),
                purpose,
                &ctx.ip,
                &ctx.device_id,
                deliver,
            )
            .await?)
    }

    async fn account_exists(&self, role: Role, phone: &str) -> Result<bool, AuthError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM users WHERE phone_e164=$1 AND role=$2::user_role AND deleted_at IS NULL)",
        )
        .bind(phone)
        .bind(role.as_str())
        .fetch_one(&self.pool)
        .await?)
    }

    /// Cabut semua sesi pengguna (dipakai admin saat suspend/blokir).
    pub async fn revoke_all_sessions(&self, user_id: Uuid) -> Result<(), AuthError> {
        self.revoke_sessions(user_id, None).await
    }

    /// Cabut refresh token user dan naikkan epoch access token (semua perangkat, atau semua kecuali satu).
    async fn revoke_sessions(
        &self,
        user_id: Uuid,
        except_device: Option<Uuid>,
    ) -> Result<(), AuthError> {
        let now = self.clock.now();
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "UPDATE refresh_tokens SET revoked_at=$3 WHERE user_id=$1 AND revoked_at IS NULL \
             AND ($2::uuid IS NULL OR device_id <> $2)",
        )
        .bind(user_id)
        .bind(except_device)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE devices SET session_valid_after=$3 WHERE user_id=$1 AND ($2::uuid IS NULL OR id <> $2)",
        )
        .bind(user_id)
        .bind(except_device)
        .bind(ceil_secs(now))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn hash_blocking(&self, password: String) -> Result<String, AuthError> {
        let pepper = self.pepper.clone();
        tokio::task::spawn_blocking(move || hash_password(&pepper, &password))
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?
            .map_err(AuthError::Internal)
    }

    /// Reset password lewat OTP: ganti hash, buka kunci, cabut semua sesi.
    pub async fn reset_password(
        &self,
        role: Role,
        phone: &str,
        otp_code: &str,
        new_password: String,
    ) -> Result<(), AuthError> {
        self.otp
            .verify(phone, OtpPurpose::ResetPassword, otp_code)
            .await?;
        let hash = self.hash_blocking(new_password).await?;
        let id: Option<Uuid> = sqlx::query_scalar(
            "UPDATE users SET password_hash=$3, failed_login_count=0, last_failed_login_at=NULL, locked_until=NULL \
             WHERE phone_e164=$1 AND role=$2::user_role AND deleted_at IS NULL RETURNING id",
        )
        .bind(phone)
        .bind(role.as_str())
        .bind(hash)
        .fetch_optional(&self.pool)
        .await?;
        let id = id.ok_or(AuthError::Unauthenticated)?;
        self.revoke_sessions(id, None).await
    }

    fn ids(claims: &Claims) -> Result<(Uuid, Uuid), AuthError> {
        match (Uuid::parse_str(&claims.sub), Uuid::parse_str(&claims.did)) {
            (Ok(u), Ok(d)) => Ok((u, d)),
            _ => Err(AuthError::Unauthenticated),
        }
    }

    /// Ganti password (butuh password saat ini); sesi perangkat lain dicabut.
    pub async fn change_password(
        &self,
        claims: &Claims,
        current: String,
        new_password: String,
    ) -> Result<(), AuthError> {
        let (user_id, device_id) = Self::ids(claims)?;
        let hash: String = sqlx::query_scalar(
            "SELECT password_hash FROM users WHERE id=$1 AND deleted_at IS NULL",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AuthError::Unauthenticated)?;
        if !self.verify_pw(hash, current).await? {
            return Err(AuthError::WrongCurrentPassword);
        }
        let new_hash = self.hash_blocking(new_password).await?;
        sqlx::query("UPDATE users SET password_hash=$2 WHERE id=$1")
            .bind(user_id)
            .bind(new_hash)
            .execute(&self.pool)
            .await?;
        self.revoke_sessions(user_id, Some(device_id)).await
    }

    async fn phone_and_role(&self, user_id: Uuid) -> Result<(String, Role), AuthError> {
        let (phone, role): (Option<String>, String) = sqlx::query_as(
            "SELECT phone_e164, role::text FROM users WHERE id=$1 AND deleted_at IS NULL",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AuthError::Unauthenticated)?;
        match (phone, Role::parse(&role)) {
            (Some(p), Some(r)) => Ok((p, r)),
            _ => Err(AuthError::Unauthenticated),
        }
    }

    /// Hapus akun: tolak bila ada order aktif/sengketa terbuka; selain itu anonimkan (nama, nomor, alamat),
    /// cabut semua sesi, dan lepaskan nomor agar dapat mendaftar lagi. Data transaksi tetap.
    pub async fn delete_account(&self, claims: &Claims) -> Result<(), AuthError> {
        let (user_id, _) = Self::ids(claims)?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await?;
        let locked: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM users WHERE id=$1 AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;
        locked.ok_or(AuthError::Unauthenticated)?;
        let blocked: bool = sqlx::query_scalar(
            "SELECT EXISTS ( \
               SELECT 1 FROM orders o \
               WHERE (o.buyer_id = $1 OR o.store_id IN (SELECT id FROM stores WHERE owner_id = $1)) \
                 AND o.status NOT IN ('COMPLETED','REJECTED_BY_SELLER','CANCELLED_BY_BUYER','CANCELLED_BY_SELLER','AUTO_CANCELLED','REFUNDED') \
             ) OR EXISTS ( \
               SELECT 1 FROM disputes d JOIN orders o ON o.id = d.order_id \
               WHERE (o.buyer_id = $1 OR o.store_id IN (SELECT id FROM stores WHERE owner_id = $1)) \
                 AND d.status IN ('OPEN','SELLER_RESPONDED','UNDER_REVIEW') \
             )",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
        if blocked {
            return Err(AuthError::HasActiveOrders);
        }
        sqlx::query(
            "UPDATE users SET full_name='Pengguna Terhapus', phone_e164=$2, password_hash='!', status='DELETED', \
             status_reason=NULL, status_until=NULL, deleted_at=$3, locked_until=NULL WHERE id=$1",
        )
        .bind(user_id)
        .bind(ANON_PHONE)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE buyer_addresses SET recipient_name='Dihapus', recipient_phone=$2, address_text='Dihapus', \
             landmark=NULL, deleted_at=COALESCE(deleted_at, $3) WHERE user_id=$1",
        )
        .bind(user_id)
        .bind(ANON_PHONE)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE devices SET fcm_token=NULL, session_valid_after=$2 WHERE user_id=$1")
            .bind(user_id)
            .bind(ceil_secs(now))
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE refresh_tokens SET revoked_at=$2 WHERE user_id=$1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        // PRV-03: scrub snapshot order dan data turunan dikerjakan job idempoten (satu per akun).
        sqlx::query(
            "INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) \
             VALUES (gen_random_uuid(), 'ANONYMISE_USER', $1, $2, $3) ON CONFLICT (dedupe_key) DO NOTHING",
        )
        .bind(now)
        .bind(serde_json::json!({ "user_id": user_id }))
        .bind(format!("ANONYMISE_USER:{user_id}"))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Ganti nomor, langkah 1: OTP ke nomor lama dan nomor baru.
    pub async fn request_change_phone_otp(
        &self,
        claims: &Claims,
        new_phone: &str,
        ctx: &ClientCtx,
    ) -> Result<OtpIssued, AuthError> {
        let (user_id, _) = Self::ids(claims)?;
        let (old_phone, role) = self.phone_and_role(user_id).await?;
        if old_phone == new_phone {
            return Err(AuthError::SamePhone);
        }
        self.otp
            .request(
                &old_phone,
                role.as_str(),
                OtpPurpose::ChangePhone,
                &ctx.ip,
                &ctx.device_id,
                true,
            )
            .await?;
        let deliver_new = !self.account_exists(role, new_phone).await?
            && !self.phone_blacklisted(new_phone).await?;
        Ok(self
            .otp
            .request(
                new_phone,
                role.as_str(),
                OtpPurpose::ChangePhone,
                &ctx.ip,
                &ctx.device_id,
                deliver_new,
            )
            .await?)
    }

    /// Ganti nomor, langkah 2: verifikasi kedua OTP, ubah nomor, cabut sesi lain.
    pub async fn change_phone(
        &self,
        claims: &Claims,
        new_phone: &str,
        old_code: &str,
        new_code: &str,
    ) -> Result<UserView, AuthError> {
        let (user_id, device_id) = Self::ids(claims)?;
        let (old_phone, _) = self.phone_and_role(user_id).await?;
        if old_phone == new_phone {
            return Err(AuthError::SamePhone);
        }
        if self.phone_blacklisted(new_phone).await? {
            return Err(AuthError::Blacklisted);
        }
        self.otp
            .verify(&old_phone, OtpPurpose::ChangePhone, old_code)
            .await?;
        self.otp
            .verify(new_phone, OtpPurpose::ChangePhone, new_code)
            .await?;
        sqlx::query("UPDATE users SET phone_e164=$2, phone_verified_at=$3 WHERE id=$1")
            .bind(user_id)
            .bind(new_phone)
            .bind(self.clock.now())
            .execute(&self.pool)
            .await?;
        self.revoke_sessions(user_id, Some(device_id)).await?;
        self.me(user_id).await
    }

    /// Registrasi (pembeli atau penjual): blacklist, OTP, lalu akun `ACTIVE` + profil + perangkat + refresh token dalam satu transaksi.
    pub async fn register(
        &self,
        role: Role,
        aud: Audience,
        input: RegisterInput,
        ctx: &ClientCtx,
    ) -> Result<Session, AuthError> {
        if self.phone_blacklisted(&input.phone).await?
            || self.origin_blocked(&ctx.device_id, &ctx.ip).await?
        {
            return Err(AuthError::Blacklisted);
        }
        if role == Role::Buyer {
            let limit = self.setting_i64("device_max_buyer_accounts").await?;
            let fp = hex(&Sha256::digest(ctx.device_id.as_bytes()));
            let used: i64 = sqlx::query_scalar(
                "SELECT count(DISTINCT d.user_id) FROM devices d JOIN users u ON u.id = d.user_id \
                 WHERE d.device_fingerprint = $1 AND u.role = 'BUYER' AND u.deleted_at IS NULL",
            )
            .bind(fp)
            .fetch_one(&self.pool)
            .await?;
            if used >= limit {
                return Err(AuthError::DeviceAccountLimit { limit });
            }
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
             VALUES ($1, $7::user_role, $2, $3, $4, 'ACTIVE', $5, $6, $5, $5)",
        )
        .bind(user_id)
        .bind(&input.phone)
        .bind(&hash)
        .bind(&input.full_name)
        .bind(now)
        .bind(&self.tos_version)
        .bind(role.as_str())
        .execute(&mut *tx)
        .await?;
        if role == Role::Buyer {
            sqlx::query("INSERT INTO buyer_profiles (user_id) VALUES ($1)")
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
        }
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
        if role == Role::Buyer {
            db::fraud::check_multi_account(&mut tx, &fingerprint).await?;
        }
        let refresh_raw = Self::insert_refresh(&mut tx, user_id, device_id, aud, None, now).await?;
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
        Ok(Session {
            access_token,
            access_expires_in: ACCESS_TTL_SECS,
            refresh_token: refresh_raw,
            user: UserView {
                id: user_id,
                role: role.as_str(),
                full_name: input.full_name,
                phone_e164: input.phone,
                status: "ACTIVE",
            },
        })
    }
}

/// Pembulatan ke atas ke detik penuh (resolusi `iat` JWT adalah detik).
/// Aturan kunci login dari `system_settings`.
struct LockRule {
    max: i64,
    window: i64,
    base: i64,
    cap: i64,
}

/// Hitungan gagal berikutnya dan `locked_until`: jendela, ambang, dan kunci progresif x2 sampai `cap`.
fn next_failure_state(
    rule: &LockRule,
    count: i64,
    last: Option<DateTime<Utc>>,
    locked: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> (i64, Option<DateTime<Utc>>) {
    let reference = last.into_iter().chain(locked).max();
    let stale = reference.is_some_and(|r| (now - r).num_seconds() > rule.window);
    let count = if stale { 0 } else { count } + 1;
    let locked_until = if count % rule.max == 0 {
        let level = u32::try_from(count / rule.max - 1).unwrap_or(30).min(30);
        let secs = rule.base.saturating_mul(1i64 << level).min(rule.cap);
        Some(now + Duration::seconds(secs))
    } else {
        locked
    };
    (count, locked_until)
}

type GhostState = (i64, Option<DateTime<Utc>>, Option<DateTime<Utc>>);

/// `jumlah,last_ms,locked_ms` (0 = tidak ada).
fn decode_ghost(raw: &str) -> Option<GhostState> {
    let mut it = raw.split(',');
    let count: i64 = it.next()?.parse().ok()?;
    let ts = |v: &str| -> Option<Option<DateTime<Utc>>> {
        let ms: i64 = v.parse().ok()?;
        Some(
            (ms != 0)
                .then(|| DateTime::from_timestamp_millis(ms))
                .flatten(),
        )
    };
    Some((count, ts(it.next()?)?, ts(it.next()?)?))
}

fn ceil_secs(t: DateTime<Utc>) -> DateTime<Utc> {
    let s = t.timestamp() + i64::from(t.timestamp_subsec_nanos() > 0);
    DateTime::from_timestamp(s, 0).unwrap_or(t)
}

/// `iat` token baru: tidak lebih awal dari epoch perangkat, agar tidak ikut tertolak oleh pencabutan
/// yang terjadi pada detik yang sama.
fn iat_for(now: DateTime<Utc>, valid_after: DateTime<Utc>) -> i64 {
    now.timestamp().max(valid_after.timestamp())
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

    fn rule() -> LockRule {
        LockRule {
            max: 5,
            window: 900,
            base: 900,
            cap: 86_400,
        }
    }

    /// VULN-004: aturan kunci yang dipakai akun nyata dan akun bayangan identik (ambang, progresif x2, jendela).
    #[test]
    fn lock_state_locks_on_threshold_and_doubles() {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let (mut count, mut locked) = (0, None);
        for i in 1..=4 {
            (count, locked) = next_failure_state(&rule(), count, Some(t0), locked, t0);
            assert_eq!((count, locked), (i, None), "gagal ke-{i} belum mengunci");
        }
        (count, locked) = next_failure_state(&rule(), count, Some(t0), locked, t0);
        assert_eq!(locked, Some(t0 + Duration::seconds(900)));
        for _ in 0..4 {
            (count, locked) = next_failure_state(&rule(), count, Some(t0), locked, t0);
        }
        assert_eq!(count, 9);
        (count, locked) = next_failure_state(&rule(), count, Some(t0), locked, t0);
        assert_eq!((count, locked), (10, Some(t0 + Duration::seconds(1800))));
    }

    #[test]
    fn lock_state_resets_after_the_window_and_caps() {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let later = t0 + Duration::seconds(901);
        assert_eq!(
            next_failure_state(&rule(), 4, Some(t0), None, later),
            (1, None)
        );
        let (_, locked) = next_failure_state(&rule(), 5 * 40 - 1, Some(t0), None, t0);
        assert_eq!(locked, Some(t0 + Duration::seconds(86_400)));
    }

    #[test]
    fn ghost_state_round_trips() {
        let t = DateTime::from_timestamp_millis(1_800_000_000_123).unwrap();
        assert_eq!(decode_ghost("3,1800000000123,0"), Some((3, Some(t), None)));
        assert_eq!(decode_ghost("5,0,1800000000123"), Some((5, None, Some(t))));
        assert_eq!(decode_ghost("rusak"), None);
        assert_eq!(decode_ghost("1,2"), None);
    }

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
