//! Konfigurasi dari lingkungan (`.env.example`). Rahasia hanya dari env, tidak pernah dari berkas repo.

use std::net::SocketAddr;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub redis_url: Option<String>,
    pub bind_addr: SocketAddr,
    pub password_pepper: String,
    /// Percayai `X-Forwarded-For` (di belakang proxy tepercaya) untuk IP klien.
    pub trust_proxy: bool,
    pub cors_allowed_origins: Vec<String>,
    /// `user:password` untuk `/metrics`; kosong = `/metrics` selalu 401.
    pub metrics_basic_auth: Option<String>,
    /// Rute `/api/v1/_test/*` (hanya E2E).
    pub enable_test_routes: bool,
    /// [DERIVED] URL ToS dari env (FRD §6.4 menyebut URL ToS tanpa sumbernya).
    pub tos_url: String,
    pub auth: AuthSettings,
    pub notify: NotifySettings,
}

/// Pengaturan notifikasi/webhook WhatsApp dan hook uji (notifications-worker).
#[derive(Clone)]
pub struct NotifySettings {
    /// `WA_APP_SECRET`: kunci HMAC tanda tangan webhook. Kosong = webhook POST selalu 401.
    pub wa_app_secret: Option<String>,
    /// `WA_VERIFY_TOKEN`: token verifikasi webhook GET. Kosong = selalu 403.
    pub wa_verify_token: Option<String>,
    /// `APP_URL`: dasar tautan deep link.
    pub app_url: String,
    /// `E2E_TEST_HOOKS=1`: pasang `POST /__test__/clock/advance` (hanya E2E; ditolak bila `APP_ENV=prod`).
    pub e2e_test_hooks: bool,
    /// `WA_PHONE_NUMBER_ID` + `WA_ACCESS_TOKEN` (+ `WA_API_BASE`): klien untuk balasan bantuan dan uji kirim admin.
    pub wa: Option<integrations::whatsapp::WaConfig>,
    /// `WA_ADMIN_TEST_PHONE`: nomor tujuan uji kirim template dari admin.
    pub wa_admin_test_phone: Option<String>,
}

impl Default for NotifySettings {
    fn default() -> Self {
        Self {
            wa_app_secret: None,
            wa_verify_token: None,
            app_url: "https://app.daridanke.id".into(),
            e2e_test_hooks: false,
            wa: None,
            wa_admin_test_phone: None,
        }
    }
}

/// Rahasia dan parameter autentikasi (semua dari lingkungan).
#[derive(Clone)]
pub struct AuthSettings {
    /// `OTP_HMAC_SECRET`.
    pub otp_hmac_secret: String,
    /// `OTP_TEST_CODE`: kode OTP tetap, hanya dev/test; ditolak bila `APP_ENV=prod`.
    pub otp_test_code: Option<String>,
    /// `APP_ENV` (`dev` bila kosong).
    pub app_env: String,
    /// `JWT_SIGNING_KEYS`: `kid:base64(seed 32 byte),...`.
    pub jwt_signing_keys: String,
    /// `JWT_CURRENT_KID`.
    pub jwt_current_kid: String,
    /// `JWT_ISSUER`.
    pub jwt_issuer: String,
    /// [DERIVED] versi ToS/Privasi yang disimpan saat registrasi (`TOS_VERSION`).
    pub tos_version: String,
    /// `KEK_KEYS`: `versi:base64(32 byte),...` (enkripsi kolom sensitif, mis. rahasia TOTP).
    pub kek_keys: String,
    /// `KEK_CURRENT`: versi kunci yang dipakai mengenkripsi.
    pub kek_current: String,
    /// `INTEGRITY_MODE` (`STUB`/`REAL`); bawaan `REAL` di prod, `STUB` di dev/test. STUB dilarang di prod (M06).
    pub integrity_mode: String,
    /// `PLAY_INTEGRITY_CERT_SHA256_BUYER/SELLER` digabung, dipisah koma.
    pub integrity_certs: String,
}

impl AuthSettings {
    /// Periksa konfigurasi sebelum server naik (kunci terbaca, `OTP_TEST_CODE` aman).
    pub fn validate(&self) -> Result<(), String> {
        services::otp::OtpConfig::from_values(
            Some(&self.otp_hmac_secret),
            self.otp_test_code.as_deref(),
            &self.app_env,
        )?;
        services::tokens::TokenService::from_spec(
            &self.jwt_signing_keys,
            &self.jwt_current_kid,
            &self.jwt_issuer,
        )?;
        services::crypto::Keyring::from_spec(&self.kek_keys, &self.kek_current)?;
        self.integrity_config()?;
        Ok(())
    }

    /// Konfigurasi Play Integrity; galat bila mode tidak dikenal atau STUB di prod.
    pub fn integrity_config(&self) -> Result<services::integrity::IntegrityConfig, String> {
        let mode = services::integrity::IntegrityMode::parse(&self.integrity_mode)
            .ok_or("INTEGRITY_MODE harus STUB atau REAL")?;
        mode.validate_for_env(&self.app_env)?;
        Ok(services::integrity::IntegrityConfig {
            mode,
            cert_allowlist: self
                .integrity_certs
                .split(',')
                .map(|c| c.trim().to_owned())
                .filter(|c| !c.is_empty())
                .collect(),
        })
    }

    /// Placeholder untuk proses tanpa HTTP (worker); tidak valid dan tidak boleh dipakai melayani permintaan.
    pub fn unused() -> Self {
        Self {
            otp_hmac_secret: String::new(),
            otp_test_code: None,
            app_env: String::new(),
            jwt_signing_keys: String::new(),
            jwt_current_kid: String::new(),
            jwt_issuer: String::new(),
            tos_version: String::new(),
            kek_keys: String::new(),
            kek_current: String::new(),
            integrity_mode: "REAL".into(),
            integrity_certs: String::new(),
        }
    }

    /// Nilai tetap untuk tes integrasi; kunci ini bukan rahasia dan tidak pernah dipakai di luar tes.
    pub fn insecure_for_tests() -> Self {
        Self {
            otp_hmac_secret: "otp-rahasia-uji".into(),
            otp_test_code: Some("123456".into()),
            app_env: "test".into(),
            jwt_signing_keys: format!(
                "k1:{}",
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32])
            ),
            jwt_current_kid: "k1".into(),
            jwt_issuer: "daridanke-test".into(),
            tos_version: "test-1".into(),
            kek_keys: format!(
                "1:{}",
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [9u8; 32])
            ),
            kek_current: "1".into(),
            integrity_mode: "STUB".into(),
            integrity_certs: String::new(),
        }
    }
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn flag(name: &str) -> bool {
    matches!(var(name).as_deref(), Some("true" | "1"))
}

/// Flag khusus E2E tidak boleh menyala di produksi: rute `/_test/*` dan jam yang bisa digeser
/// adalah pintu belakang bila bocor lewat environment.
fn reject_test_flags_in_prod(
    app_env: &str,
    e2e_test_hooks: bool,
    enable_test_routes: bool,
) -> Result<(), String> {
    if app_env != "prod" {
        return Ok(());
    }
    if e2e_test_hooks {
        return Err("E2E_TEST_HOOKS tidak boleh aktif bila APP_ENV=prod".into());
    }
    if enable_test_routes {
        return Err("ENABLE_TEST_ROUTES tidak boleh aktif bila APP_ENV=prod".into());
    }
    Ok(())
}

impl Config {
    /// Konfigurasi penuh untuk proses yang melayani HTTP (rahasia auth wajib).
    pub fn from_env() -> Result<Self, String> {
        Self::from_env_with(true)
    }

    /// `require_auth=false` untuk mode `worker` (tanpa HTTP): rahasia OTP/JWT tidak diwajibkan dan tidak dipakai.
    pub fn from_env_with(require_auth: bool) -> Result<Self, String> {
        let database_url =
            var("DATABASE_URL").ok_or("variabel lingkungan DATABASE_URL wajib diisi")?;
        let password_pepper =
            var("PASSWORD_PEPPER").ok_or("variabel lingkungan PASSWORD_PEPPER wajib diisi")?;
        let bind_addr = var("BIND_ADDR")
            .unwrap_or_else(|| "0.0.0.0:8080".into())
            .parse()
            .map_err(|e| format!("BIND_ADDR tidak valid: {e}"))?;
        let config = Self {
            database_url,
            redis_url: var("REDIS_URL"),
            bind_addr,
            password_pepper,
            trust_proxy: flag("TRUST_PROXY"),
            cors_allowed_origins: var("CORS_ALLOWED_ORIGINS")
                .map(|v| {
                    v.split(',')
                        .map(|s| s.trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            metrics_basic_auth: var("METRICS_BASIC_AUTH"),
            enable_test_routes: flag("ENABLE_TEST_ROUTES"),
            notify: NotifySettings {
                wa_app_secret: var("WA_APP_SECRET"),
                wa_verify_token: var("WA_VERIFY_TOKEN"),
                app_url: var("APP_URL").unwrap_or_else(|| "https://app.daridanke.id".into()),
                e2e_test_hooks: flag("E2E_TEST_HOOKS"),
                wa: match (var("WA_PHONE_NUMBER_ID"), var("WA_ACCESS_TOKEN")) {
                    (Some(phone_number_id), Some(access_token)) => {
                        Some(integrations::whatsapp::WaConfig {
                            base_url: var("WA_API_BASE")
                                .unwrap_or_else(|| "https://graph.facebook.com/v21.0".into()),
                            phone_number_id,
                            access_token,
                        })
                    }
                    _ => None,
                },
                wa_admin_test_phone: var("WA_ADMIN_TEST_PHONE"),
            },
            tos_url: var("TOS_URL")
                .unwrap_or_else(|| "https://daridanke.id/syarat-ketentuan".into()),
            auth: if require_auth {
                AuthSettings {
                    otp_hmac_secret: var("OTP_HMAC_SECRET")
                        .ok_or("variabel lingkungan OTP_HMAC_SECRET wajib diisi")?,
                    otp_test_code: var("OTP_TEST_CODE"),
                    app_env: var("APP_ENV").unwrap_or_else(|| "dev".into()),
                    jwt_signing_keys: var("JWT_SIGNING_KEYS")
                        .ok_or("variabel lingkungan JWT_SIGNING_KEYS wajib diisi")?,
                    jwt_current_kid: var("JWT_CURRENT_KID")
                        .ok_or("variabel lingkungan JWT_CURRENT_KID wajib diisi")?,
                    jwt_issuer: var("JWT_ISSUER").unwrap_or_else(|| "daridanke".into()),
                    tos_version: var("TOS_VERSION").unwrap_or_else(|| "2026-12-01".into()),
                    kek_keys: var("KEK_KEYS").ok_or("variabel lingkungan KEK_KEYS wajib diisi")?,
                    kek_current: var("KEK_CURRENT")
                        .ok_or("variabel lingkungan KEK_CURRENT wajib diisi")?,
                    integrity_mode: var("INTEGRITY_MODE").unwrap_or_else(|| {
                        if var("APP_ENV").as_deref() == Some("prod") {
                            "REAL".into()
                        } else {
                            "STUB".into()
                        }
                    }),
                    integrity_certs: [
                        var("PLAY_INTEGRITY_CERT_SHA256_BUYER"),
                        var("PLAY_INTEGRITY_CERT_SHA256_SELLER"),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(","),
                }
            } else {
                AuthSettings::unused()
            },
        };
        if require_auth {
            config.auth.validate()?;
            reject_test_flags_in_prod(
                &config.auth.app_env,
                config.notify.e2e_test_hooks,
                config.enable_test_routes,
            )?;
        }
        Ok(config)
    }
}

#[cfg(test)]
mod prod_guard_tests {
    use super::reject_test_flags_in_prod;

    #[test]
    fn prod_rejects_each_test_flag() {
        let hooks = reject_test_flags_in_prod("prod", true, false).unwrap_err();
        assert!(hooks.contains("E2E_TEST_HOOKS"), "{hooks}");
        let routes = reject_test_flags_in_prod("prod", false, true).unwrap_err();
        assert!(routes.contains("ENABLE_TEST_ROUTES"), "{routes}");
    }

    #[test]
    fn prod_without_test_flags_is_ok() {
        assert!(reject_test_flags_in_prod("prod", false, false).is_ok());
    }

    #[test]
    fn non_prod_allows_test_flags() {
        for env in ["dev", "test", "staging"] {
            assert!(reject_test_flags_in_prod(env, true, true).is_ok(), "{env}");
        }
    }
}
