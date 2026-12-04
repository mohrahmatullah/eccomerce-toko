//! OTP (FRD SEC-04): 6 digit CSPRNG, disimpan sebagai HMAC-SHA256 (terikat nomor + tujuan), TTL, maks percobaan,
//! cooldown kirim ulang, dan batas §6.10 per nomor/IP/perangkat (fail-closed bila Redis mati).
//! Pengiriman lewat outbox WhatsApp (`otp_verifikasi`); kode tidak pernah ditulis ke log.

use crate::settings::SettingsService;
use cache::keys::Digest;
use cache::rate_limit::{policies, Decision, RateLimiter};
use chrono::{DateTime, Duration, Utc};
use domain::clock::Clock;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use sqlx::PgPool;
use std::sync::Arc;
use subtle::ConstantTimeEq;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtpPurpose {
    Register,
    LoginNewDevice,
    ResetPassword,
    ChangePhone,
    AddStaffPhone,
}

impl OtpPurpose {
    /// Nilai enum database `otp_purpose`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Register => "REGISTER",
            Self::LoginNewDevice => "LOGIN_NEW_DEVICE",
            Self::ResetPassword => "RESET_PASSWORD",
            Self::ChangePhone => "CHANGE_PHONE",
            Self::AddStaffPhone => "ADD_STAFF_PHONE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OtpError {
    /// 422 `OTP_INVALID` "Kode OTP salah." (`attempts_left` sisa percobaan).
    Invalid { attempts_left: u32 },
    /// 422 `OTP_INVALID` "Kode OTP kedaluwarsa."
    Expired,
    /// 423 `OTP_LOCKED`.
    Locked,
    /// 429 `RATE_LIMITED` + `Retry-After`.
    RateLimited { retry_after_secs: u64 },
    /// 500 `INTERNAL_ERROR`.
    Internal(String),
}

impl From<sqlx::Error> for OtpError {
    fn from(e: sqlx::Error) -> Self {
        Self::Internal(e.to_string())
    }
}

/// Respons permintaan OTP; identik untuk nomor yang ada dan tidak ada (E09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtpIssued {
    pub expires_in_secs: i64,
    pub resend_after_secs: i64,
}

pub struct OtpConfig {
    /// Rahasia HMAC (`OTP_HMAC_SECRET`).
    pub secret: Vec<u8>,
    /// Kode tetap hanya untuk dev/test (`OTP_TEST_CODE`); wajib `None` di produksi.
    pub fixed_code: Option<String>,
}

impl OtpConfig {
    /// Konfigurasi dari lingkungan. `OTP_TEST_CODE` ditolak bila `APP_ENV=prod` (tidak ada jalan pintas di produksi).
    pub fn from_values(
        secret: Option<&str>,
        test_code: Option<&str>,
        app_env: &str,
    ) -> Result<Self, String> {
        let secret = secret
            .filter(|s| !s.is_empty())
            .ok_or("OTP_HMAC_SECRET wajib diisi")?;
        let fixed = test_code.filter(|c| !c.is_empty());
        if let Some(code) = fixed {
            if app_env.eq_ignore_ascii_case("prod") || app_env.eq_ignore_ascii_case("production") {
                return Err("OTP_TEST_CODE tidak boleh diatur di produksi (APP_ENV=prod)".into());
            }
            if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
                return Err("OTP_TEST_CODE harus 6 digit".into());
            }
        }
        Ok(Self {
            secret: secret.as_bytes().to_vec(),
            fixed_code: fixed.map(str::to_owned),
        })
    }
}

/// HMAC-SHA256(secret, `nomor|tujuan|kode`).
pub fn code_hash(secret: &[u8], phone: &str, purpose: OtpPurpose, code: &str) -> Vec<u8> {
    let mut mac =
        <Hmac<Sha256> as KeyInit>::new_from_slice(secret).expect("HMAC menerima kunci berapa pun");
    mac.update(phone.as_bytes());
    mac.update(b"|");
    mac.update(purpose.as_str().as_bytes());
    mac.update(b"|");
    mac.update(code.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

pub struct OtpService {
    pool: PgPool,
    limiter: RateLimiter,
    settings: SettingsService,
    clock: Arc<dyn Clock>,
    config: OtpConfig,
}

/// Baris `otp_requests`: id, hash, percobaan, kedaluwarsa, waktu terpakai.
type OtpRow = (Uuid, Vec<u8>, i32, DateTime<Utc>, Option<DateTime<Utc>>);

impl OtpService {
    pub fn new(
        pool: PgPool,
        limiter: RateLimiter,
        settings: SettingsService,
        clock: Arc<dyn Clock>,
        config: OtpConfig,
    ) -> Self {
        Self {
            pool,
            limiter,
            settings,
            clock,
            config,
        }
    }

    async fn setting(&self, key: &str) -> Result<i64, OtpError> {
        self.settings
            .get(key)
            .await
            .ok()
            .and_then(|v| v.as_i64())
            .ok_or_else(|| OtpError::Internal(format!("setting {key} tidak terbaca")))
    }

    fn new_code(&self) -> String {
        match &self.config.fixed_code {
            Some(c) => c.clone(),
            None => format!("{:06}", rand::random_range(0..1_000_000u32)),
        }
    }

    /// Minta OTP. `deliver=false` (akun tidak ada / tidak boleh) memproses semuanya sama persis
    /// (batas, cooldown, baris bayangan berhash acak) tetapi tidak mengirim apa pun.
    pub async fn request(
        &self,
        phone: &str,
        role: &str,
        purpose: OtpPurpose,
        ip: &str,
        device: &str,
        deliver: bool,
    ) -> Result<OtpIssued, OtpError> {
        let now = self.clock.now();
        let ttl = self.setting("otp_ttl_sec").await?;
        let cooldown = self.setting("otp_resend_cooldown_sec").await?;

        // 1. cooldown kirim ulang (DB; tidak memakai anggaran limiter)
        let last: Option<DateTime<Utc>> = sqlx::query_scalar(
            "SELECT max(created_at) FROM otp_requests WHERE phone_e164=$1 AND purpose=$2::otp_purpose",
        )
        .bind(phone)
        .bind(purpose.as_str())
        .fetch_one(&self.pool)
        .await?;
        if let Some(last) = last {
            let ready = last + Duration::seconds(cooldown);
            if now < ready {
                return Err(OtpError::RateLimited {
                    retry_after_secs: (ready - now).num_seconds().max(1) as u64,
                });
            }
        }

        // 2. batas per nomor, IP, dan perangkat (§6.10); nomor/perangkat hanya sebagai digest
        for (policy, subject) in [
            (policies::OTP_REQUEST_PHONE_HOURLY, Digest::of(phone)),
            (policies::OTP_REQUEST_IP_HOURLY, Digest::of(ip)),
            (policies::OTP_REQUEST_DEVICE_DAILY, Digest::of(device)),
        ] {
            if let Decision::Limited { retry_after_secs } =
                self.limiter.check(&policy, subject.as_str()).await.decision
            {
                return Err(OtpError::RateLimited { retry_after_secs });
            }
        }

        // 3. kode baru membatalkan yang lama; simpan HMAC (atau hash acak bila tidak dikirim)
        let code = self.new_code();
        let hash = if deliver {
            code_hash(&self.config.secret, phone, purpose, &code)
        } else {
            let mut junk = vec![0u8; 32];
            rand::fill(&mut junk[..]);
            junk
        };
        let ip_addr = ip.parse::<std::net::IpAddr>().ok().map(|a| a.to_string());
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "UPDATE otp_requests SET consumed_at=$3 WHERE phone_e164=$1 AND purpose=$2::otp_purpose AND consumed_at IS NULL",
        )
        .bind(phone)
        .bind(purpose.as_str())
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO otp_requests (id, phone_e164, role, purpose, code_hash, expires_at, ip, device_fingerprint, created_at)
             VALUES ($1,$2,$3::user_role,$4::otp_purpose,$5,$6,$7::inet,$8,$9)",
        )
        .bind(Uuid::new_v4())
        .bind(phone)
        .bind(role)
        .bind(purpose.as_str())
        .bind(&hash)
        .bind(now + Duration::seconds(ttl))
        .bind(ip_addr)
        .bind(Digest::of(device).as_str())
        .bind(now)
        .execute(&mut *tx)
        .await?;
        if deliver {
            sqlx::query(
                "INSERT INTO notification_outbox (id, channel, to_address, template, params)
                 VALUES ($1,'WHATSAPP',$2,'otp_verifikasi',$3)",
            )
            .bind(Uuid::new_v4())
            .bind(phone)
            .bind(serde_json::json!({ "code": code, "ttl_minutes": ttl / 60 }))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(OtpIssued {
            expires_in_secs: ttl,
            resend_after_secs: cooldown,
        })
    }

    /// Verifikasi dan habiskan OTP. Nomor tanpa OTP aktif dijawab seperti kode salah (tanpa bocor keberadaan).
    pub async fn verify(
        &self,
        phone: &str,
        purpose: OtpPurpose,
        code: &str,
    ) -> Result<(), OtpError> {
        let now = self.clock.now();
        let max = self.setting("otp_max_attempts").await?;
        let max_u = max.max(1) as u32;
        let row: Option<OtpRow> = sqlx::query_as(
            "SELECT id, code_hash, attempts, expires_at, consumed_at FROM otp_requests
             WHERE phone_e164=$1 AND purpose=$2::otp_purpose ORDER BY created_at DESC, id LIMIT 1",
        )
        .bind(phone)
        .bind(purpose.as_str())
        .fetch_optional(&self.pool)
        .await?;
        let Some((id, hash, attempts, expires_at, consumed_at)) = row else {
            return Err(OtpError::Invalid {
                attempts_left: max_u - 1,
            });
        };
        if consumed_at.is_some() {
            return Err(OtpError::Invalid {
                attempts_left: max_u - 1,
            });
        }
        if i64::from(attempts) >= max {
            return Err(OtpError::Locked);
        }
        if now >= expires_at {
            return Err(OtpError::Expired);
        }
        let expected = code_hash(&self.config.secret, phone, purpose, code);
        if bool::from(expected.ct_eq(&hash)) {
            let used = sqlx::query(
                "UPDATE otp_requests SET consumed_at=$2 WHERE id=$1 AND consumed_at IS NULL AND attempts < $3",
            )
            .bind(id)
            .bind(now)
            .bind(max as i32)
            .execute(&self.pool)
            .await?
            .rows_affected();
            return if used == 1 {
                Ok(())
            } else {
                Err(OtpError::Invalid {
                    attempts_left: max_u - 1,
                })
            };
        }
        let attempts: Option<i32> = sqlx::query_scalar(
            "UPDATE otp_requests SET attempts = attempts + 1 WHERE id=$1 AND consumed_at IS NULL RETURNING attempts",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        let attempts = attempts.unwrap_or(max as i32) as u32;
        if attempts >= max_u {
            Err(OtpError::Locked)
        } else {
            Err(OtpError::Invalid {
                attempts_left: max_u - attempts,
            })
        }
    }
}
