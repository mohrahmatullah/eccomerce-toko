//! Autentikasi admin (tugas 3.1-3.2): password + TOTP (atau kode pemulihan), sesi cookie 8 jam,
//! CSRF, re-auth, audit. Sesi admin = baris `refresh_tokens` (audience `daridanke-admin-web`) dengan
//! token opak di cookie `HttpOnly`; tidak ada token di penyimpanan peramban.

use super::{hex, AuthError, AuthService, ClientCtx};
use crate::tokens::{generate_refresh_token, hash_refresh_token, Audience};
use crate::totp;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use domain::permissions::{can, AdminRole, Permission};
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const TOTP_ISSUER: &str = "DariDanKe";
const RECOVERY_CODE_COUNT: usize = 8;

pub struct EnrollInfo {
    pub secret_base32: String,
    pub otpauth_uri: String,
}

pub struct AdminLoginOutcome {
    pub mfa_token: String,
    /// Hanya pada login pertama (TOTP belum aktif): rahasia untuk didaftarkan di autentikator.
    pub enrollment: Option<EnrollInfo>,
}

#[derive(Debug, Clone)]
pub struct AdminUser {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub admin_role: &'static str,
}

pub struct AdminSession {
    pub session_token: String,
    pub csrf_token: String,
    pub expires_at: DateTime<Utc>,
    /// Umur cookie sesi (detik).
    pub max_age_secs: i64,
    pub user: AdminUser,
    /// Kode pemulihan, ditampilkan sekali saat TOTP diaktifkan.
    pub recovery_codes: Vec<String>,
}

/// Sesi admin yang sudah terverifikasi (dari cookie).
#[derive(Debug, Clone)]
pub struct AdminCtx {
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub role: AdminRole,
    pub csrf_token: String,
}

impl AdminCtx {
    pub fn can(&self, perm: Permission) -> bool {
        can(self.role, perm)
    }
}

fn role_str(r: &str) -> Option<&'static str> {
    match r {
        "SUPER_ADMIN" => Some("SUPER_ADMIN"),
        "OPS_ADMIN" => Some("OPS_ADMIN"),
        "DISPUTE_MEDIATOR" => Some("DISPUTE_MEDIATOR"),
        "SUPPORT_VIEWER" => Some("SUPPORT_VIEWER"),
        _ => None,
    }
}

type AdminRow = (
    Uuid,
    String,
    String,
    String,
    String,
    Option<DateTime<Utc>>,
    bool,
    Option<Vec<u8>>,
);

impl AuthService {
    fn derived_key(&self, label: &str) -> Vec<u8> {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.pepper)
            .expect("HMAC menerima kunci apa pun");
        mac.update(label.as_bytes());
        mac.finalize().into_bytes().to_vec()
    }

    fn sign(&self, label: &str, payload: &str) -> Vec<u8> {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.derived_key(label))
            .expect("HMAC menerima kunci apa pun");
        mac.update(payload.as_bytes());
        mac.finalize().into_bytes().to_vec()
    }

    /// `mfa_token` stateless: `base64(uid.exp).base64(HMAC)`.
    fn mfa_token(&self, user_id: Uuid, exp: i64) -> String {
        let payload = B64.encode(format!("{user_id}.{exp}"));
        format!(
            "{payload}.{}",
            B64.encode(self.sign("mfa-token-v1", &payload))
        )
    }

    fn open_mfa_token(&self, token: &str, now: i64) -> Option<Uuid> {
        let (payload, sig) = token.split_once('.')?;
        let mut mac =
            <Hmac<Sha256> as KeyInit>::new_from_slice(&self.derived_key("mfa-token-v1")).ok()?;
        mac.update(payload.as_bytes());
        mac.verify_slice(&B64.decode(sig).ok()?).ok()?;
        let raw = String::from_utf8(B64.decode(payload).ok()?).ok()?;
        let (uid, exp) = raw.split_once('.')?;
        (exp.parse::<i64>().ok()? > now)
            .then(|| Uuid::parse_str(uid).ok())
            .flatten()
    }

    fn csrf_for(&self, session_id: Uuid) -> String {
        hex(&self.sign("csrf-v1", &session_id.to_string()))
    }

    fn totp_aad(user_id: Uuid) -> Vec<u8> {
        format!("totp:{user_id}").into_bytes()
    }

    async fn audit(&self, admin_id: Uuid, action: &str, ip: &str, detail: Option<&str>) {
        let ip: Option<String> = ip.parse::<std::net::IpAddr>().ok().map(|i| i.to_string());
        let r = sqlx::query(
            "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, reason, ip) \
             VALUES ($1, $2, 'ADMIN', $1::text, $3, $4::inet)",
        )
        .bind(admin_id)
        .bind(action)
        .bind(detail)
        .bind(ip)
        .execute(&self.pool)
        .await;
        if let Err(e) = r {
            tracing::error!(error = %e, "gagal menulis audit admin");
        }
    }

    /// Langkah 1: email + password. Mengembalikan `mfa_token`; pada login pertama juga rahasia TOTP untuk didaftarkan.
    pub async fn admin_login(
        &self,
        email: &str,
        password: String,
        ctx: &ClientCtx,
    ) -> Result<AdminLoginOutcome, AuthError> {
        let now = self.clock.now();
        let row: Option<AdminRow> = sqlx::query_as(
            "SELECT id, password_hash, full_name, status::text, admin_role::text, locked_until, totp_enabled, totp_secret_enc \
             FROM users WHERE role='ADMIN' AND email=$1::citext AND deleted_at IS NULL",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await?;
        let Some((id, hash, _name, status, _role, locked_until, totp_enabled, _enc)) = row else {
            let subject = format!("ADMIN|{}", email.to_lowercase());
            if let Some(retry_after_secs) = self.ghost_lock_remaining(&subject, now).await {
                return Err(AuthError::Locked { retry_after_secs });
            }
            self.verify_pw(self.dummy_hash.clone(), password).await?;
            self.ghost_record_failure(&subject, now).await?;
            return Err(AuthError::InvalidCredentials);
        };
        if let Some(l) = locked_until.filter(|l| *l > now) {
            return Err(AuthError::Locked {
                retry_after_secs: u64::try_from((l - now).num_seconds().max(1)).unwrap_or(1),
            });
        }
        if !self.verify_pw(hash, password).await? {
            self.record_failure(id, now).await?;
            self.audit(id, "ADMIN_LOGIN_FAILED", &ctx.ip, Some("password"))
                .await;
            return Err(AuthError::InvalidCredentials);
        }
        if status != "ACTIVE" {
            return Err(AuthError::InvalidCredentials);
        }
        let enrollment = if totp_enabled {
            None
        } else {
            let mut secret = [0u8; 20];
            rand::fill(&mut secret);
            let enc = self
                .keyring
                .encrypt(&secret, &Self::totp_aad(id))
                .map_err(|e| AuthError::Internal(e.to_string()))?;
            sqlx::query("UPDATE users SET totp_secret_enc=$2, totp_last_step=NULL WHERE id=$1")
                .bind(id)
                .bind(enc)
                .execute(&self.pool)
                .await?;
            let b32 = totp::base32_encode(&secret);
            Some(EnrollInfo {
                otpauth_uri: totp::otpauth_uri(TOTP_ISSUER, email, &b32),
                secret_base32: b32,
            })
        };
        let ttl = self.setting_i64("admin_mfa_token_ttl_sec").await?;
        Ok(AdminLoginOutcome {
            mfa_token: self.mfa_token(id, now.timestamp() + ttl),
            enrollment,
        })
    }

    /// Langkah 2: `mfa_token` + kode TOTP (atau kode pemulihan) -> sesi admin.
    pub async fn admin_mfa_verify(
        &self,
        mfa_token: &str,
        totp_code: Option<&str>,
        recovery_code: Option<&str>,
        ctx: &ClientCtx,
    ) -> Result<AdminSession, AuthError> {
        let now = self.clock.now();
        let id = self
            .open_mfa_token(mfa_token, now.timestamp())
            .ok_or(AuthError::Unauthenticated)?;
        type Row = (
            String,
            String,
            String,
            String,
            Option<DateTime<Utc>>,
            bool,
            Option<Vec<u8>>,
            Option<i64>,
        );
        let row: Option<Row> = sqlx::query_as(
            "SELECT email::text, full_name, status::text, admin_role::text, locked_until, totp_enabled, totp_secret_enc, totp_last_step \
             FROM users WHERE id=$1 AND role='ADMIN' AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        let Some((email, full_name, status, admin_role, locked_until, enabled, enc, last_step)) =
            row
        else {
            return Err(AuthError::Unauthenticated);
        };
        if status != "ACTIVE" {
            return Err(AuthError::Unauthenticated);
        }
        let admin_role = role_str(&admin_role).ok_or(AuthError::Unauthenticated)?;
        if let Some(l) = locked_until.filter(|l| *l > now) {
            return Err(AuthError::Locked {
                retry_after_secs: u64::try_from((l - now).num_seconds().max(1)).unwrap_or(1),
            });
        }

        let mut recovery_codes = vec![];
        let ok = if let Some(code) = recovery_code.filter(|_| enabled) {
            self.consume_recovery_code(id, code, now).await?
        } else if let (Some(code), Some(enc)) = (totp_code, enc.as_deref()) {
            let secret = self
                .keyring
                .decrypt(enc, &Self::totp_aad(id))
                .map_err(|e| AuthError::Internal(e.to_string()))?;
            match totp::matching_step(&secret, code, now.timestamp()) {
                Some(step) if last_step.is_none_or(|l| step > l) => {
                    sqlx::query("UPDATE users SET totp_last_step=$2 WHERE id=$1")
                        .bind(id)
                        .bind(step)
                        .execute(&self.pool)
                        .await?;
                    if !enabled {
                        sqlx::query("UPDATE users SET totp_enabled=true WHERE id=$1")
                            .bind(id)
                            .execute(&self.pool)
                            .await?;
                        recovery_codes = self.issue_recovery_codes(id).await?;
                    }
                    true
                }
                _ => false,
            }
        } else {
            false
        };
        if !ok {
            self.record_failure(id, now).await?;
            self.audit(id, "ADMIN_LOGIN_FAILED", &ctx.ip, Some("totp"))
                .await;
            return Err(AuthError::InvalidMfaCode);
        }

        let ttl_h = self.setting_i64("admin_session_ttl_hours").await?;
        let expires_at = now + Duration::hours(ttl_h);
        let fingerprint = hex(&Sha256::digest(ctx.device_id.as_bytes()));
        let (raw, token_hash) = generate_refresh_token();
        let mut tx = self.pool.begin().await?;
        let device_id: Uuid = sqlx::query_scalar(
            "INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, app_version, first_seen_at, last_seen_at) \
             VALUES ($1, $2, $3, 'web', $4, $5, $6, $6) \
             ON CONFLICT (user_id, device_fingerprint) DO UPDATE SET last_seen_at = EXCLUDED.last_seen_at RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(id)
        .bind(&fingerprint)
        .bind(&ctx.app_pkg)
        .bind(&ctx.app_version)
        .bind(now)
        .fetch_one(&mut *tx)
        .await?;
        let session_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) \
             VALUES ($1, $2, $3, $1, $4, $5, $6)",
        )
        .bind(session_id)
        .bind(id)
        .bind(device_id)
        .bind(token_hash)
        .bind(Audience::AdminWeb.as_str())
        .bind(expires_at)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE users SET failed_login_count=0, last_failed_login_at=NULL, locked_until=NULL, last_login_at=$2, reauth_at=$2 WHERE id=$1",
        )
        .bind(id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.audit(id, "ADMIN_LOGIN", &ctx.ip, None).await;
        Ok(AdminSession {
            session_token: raw,
            csrf_token: self.csrf_for(session_id),
            expires_at,
            max_age_secs: ttl_h * 3600,
            user: AdminUser {
                id,
                email,
                full_name,
                admin_role,
            },
            recovery_codes,
        })
    }

    async fn issue_recovery_codes(&self, user_id: Uuid) -> Result<Vec<String>, AuthError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM admin_recovery_codes WHERE user_id=$1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        let mut codes = Vec::with_capacity(RECOVERY_CODE_COUNT);
        for _ in 0..RECOVERY_CODE_COUNT {
            let mut b = [0u8; 5];
            rand::fill(&mut b);
            let h = hex(&b);
            let code = format!("{}-{}", &h[..5], &h[5..]);
            sqlx::query(
                "INSERT INTO admin_recovery_codes (id, user_id, code_hash) VALUES ($1, $2, $3)",
            )
            .bind(Uuid::new_v4())
            .bind(user_id)
            .bind(Sha256::digest(h.as_bytes()).to_vec())
            .execute(&mut *tx)
            .await?;
            codes.push(code);
        }
        tx.commit().await?;
        Ok(codes)
    }

    async fn consume_recovery_code(
        &self,
        user_id: Uuid,
        code: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, AuthError> {
        let norm: String = code
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        let used: Option<Uuid> = sqlx::query_scalar(
            "UPDATE admin_recovery_codes SET used_at=$3 WHERE user_id=$1 AND code_hash=$2 AND used_at IS NULL RETURNING id",
        )
        .bind(user_id)
        .bind(Sha256::digest(norm.as_bytes()).to_vec())
        .bind(now)
        .fetch_optional(&self.pool)
        .await?;
        Ok(used.is_some())
    }

    /// Autentikasi cookie sesi admin.
    pub async fn admin_authenticate(&self, session_token: &str) -> Result<AdminCtx, AuthError> {
        let now = self.clock.now();
        let row: Option<(Uuid, Uuid, String)> = sqlx::query_as(
            "SELECT r.id, r.user_id, u.admin_role::text FROM refresh_tokens r JOIN users u ON u.id = r.user_id \
             WHERE r.token_hash=$1 AND r.audience=$2 AND r.revoked_at IS NULL AND r.expires_at > $3 \
               AND u.role='ADMIN' AND u.status='ACTIVE' AND u.deleted_at IS NULL",
        )
        .bind(hash_refresh_token(session_token))
        .bind(Audience::AdminWeb.as_str())
        .bind(now)
        .fetch_optional(&self.pool)
        .await?;
        let (session_id, user_id, role) = row.ok_or(AuthError::Unauthenticated)?;
        Ok(AdminCtx {
            user_id,
            session_id,
            role: AdminRole::parse(&role).ok_or(AuthError::Unauthenticated)?,
            csrf_token: self.csrf_for(session_id),
        })
    }

    pub async fn admin_logout(&self, ctx: &AdminCtx) -> Result<(), AuthError> {
        sqlx::query("UPDATE refresh_tokens SET revoked_at=$2 WHERE id=$1 AND revoked_at IS NULL")
            .bind(ctx.session_id)
            .bind(self.clock.now())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Re-auth dengan password: membuka jendela aksi sensitif.
    pub async fn admin_reauth(&self, ctx: &AdminCtx, password: String) -> Result<(), AuthError> {
        let now = self.clock.now();
        let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id=$1")
            .bind(ctx.user_id)
            .fetch_one(&self.pool)
            .await?;
        if !self.verify_pw(hash, password).await? {
            self.record_failure(ctx.user_id, now).await?;
            return Err(AuthError::InvalidCredentials);
        }
        sqlx::query("UPDATE users SET reauth_at=$2 WHERE id=$1")
            .bind(ctx.user_id)
            .bind(now)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Aksi sensitif (ubah setting, putus sengketa) butuh re-auth dalam jendela.
    pub async fn require_reauth(&self, ctx: &AdminCtx) -> Result<(), AuthError> {
        let window = self.setting_i64("admin_reauth_window_sec").await?;
        let at: Option<DateTime<Utc>> =
            sqlx::query_scalar("SELECT reauth_at FROM users WHERE id=$1")
                .bind(ctx.user_id)
                .fetch_one(&self.pool)
                .await?;
        let now = self.clock.now();
        match at {
            Some(t) if (now - t).num_seconds() <= window => Ok(()),
            _ => Err(AuthError::ReauthRequired),
        }
    }

    /// Profil admin untuk `GET /me`.
    pub async fn admin_me(&self, ctx: &AdminCtx) -> Result<AdminUser, AuthError> {
        let (email, full_name, role): (String, String, String) = sqlx::query_as(
            "SELECT email::text, full_name, admin_role::text FROM users WHERE id=$1",
        )
        .bind(ctx.user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(AdminUser {
            id: ctx.user_id,
            email,
            full_name,
            admin_role: role_str(&role).ok_or(AuthError::Unauthenticated)?,
        })
    }
}
