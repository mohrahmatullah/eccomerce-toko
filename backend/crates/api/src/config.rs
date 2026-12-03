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
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn flag(name: &str) -> bool {
    matches!(var(name).as_deref(), Some("true" | "1"))
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let database_url =
            var("DATABASE_URL").ok_or("variabel lingkungan DATABASE_URL wajib diisi")?;
        let password_pepper =
            var("PASSWORD_PEPPER").ok_or("variabel lingkungan PASSWORD_PEPPER wajib diisi")?;
        let bind_addr = var("BIND_ADDR")
            .unwrap_or_else(|| "0.0.0.0:8080".into())
            .parse()
            .map_err(|e| format!("BIND_ADDR tidak valid: {e}"))?;
        Ok(Self {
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
            tos_url: var("TOS_URL")
                .unwrap_or_else(|| "https://daridanke.id/syarat-ketentuan".into()),
        })
    }
}
