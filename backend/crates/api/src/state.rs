use crate::config::Config;
use cache::rate_limit::RateLimiter;
use cache::redis::RedisCache;
use domain::clock::SystemClock;
use dto::PublicStats;
use services::auth::{AuthDeps, AuthService};
use services::crypto::Keyring;
use services::media::MediaService;
use services::otp::{OtpConfig, OtpService};
use services::settings::SettingsService;
use services::tokens::TokenService;
use sqlx::PgPool;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub struct Inner {
    pub config: Config,
    pub pool: PgPool,
    pub redis: Option<RedisCache>,
    pub settings: SettingsService,
    pub limiter: RateLimiter,
    pub auth: AuthService,
    pub onboarding: services::onboarding::OnboardingService,
    /// Dipakai juga oleh OTP bertujuan lain (mis. `ADD_STAFF_PHONE`).
    pub otp: Arc<OtpService>,
    pub gps: services::gps::GpsService,
    /// Kunci enkripsi PIN serah-terima (AES-GCM, `order_handovers.pin_encrypted`).
    pub keyring: Arc<Keyring>,
    pub metrics: Metrics,
    /// `None` bila S3 belum dikonfigurasi (endpoint media menjawab 503).
    pub media: Option<MediaService>,
    /// Cache statistik publik 10 menit (in-process).
    pub stats_cache: Mutex<Option<(Instant, PublicStats)>>,
    /// Injeksi galat untuk E2E; hanya dibaca bila `enable_test_routes`.
    pub fault_stats: AtomicBool,
}

#[derive(Default)]
pub struct Metrics {
    pub requests_total: AtomicU64,
    pub responses_5xx: AtomicU64,
    pub responses_4xx: AtomicU64,
    pub rate_limited: AtomicU64,
    /// Cache kandidat discovery `disc:*`: hit dan miss (alert bila hit-ratio < 50%).
    pub disc_cache_hit: AtomicU64,
    pub disc_cache_miss: AtomicU64,
}

pub type AppState = Arc<Inner>;

impl Inner {
    /// `config.auth` harus lolos `AuthSettings::validate` (dijamin `Config::from_env`).
    pub fn new(config: Config, pool: PgPool, redis: Option<RedisCache>) -> AppState {
        Self::new_with_s3(config, pool, redis, integrations::s3::S3Config::from_env())
    }

    pub fn new_with_s3(
        config: Config,
        pool: PgPool,
        redis: Option<RedisCache>,
        s3: Option<integrations::s3::S3Config>,
    ) -> AppState {
        let a = &config.auth;
        let clock: Arc<dyn domain::clock::Clock> = Arc::new(SystemClock);
        let otp = Arc::new(OtpService::new(
            pool.clone(),
            RateLimiter::new(redis.clone()),
            SettingsService::new(pool.clone(), redis.clone()),
            clock.clone(),
            OtpConfig::from_values(
                Some(&a.otp_hmac_secret),
                a.otp_test_code.as_deref(),
                &a.app_env,
            )
            .expect("konfigurasi OTP sudah divalidasi"),
        ));
        let tokens = Arc::new(
            TokenService::from_spec(&a.jwt_signing_keys, &a.jwt_current_kid, &a.jwt_issuer)
                .expect("kunci JWT sudah divalidasi"),
        );
        let auth = AuthService::new(AuthDeps {
            pool: pool.clone(),
            otp: otp.clone(),
            tokens,
            clock,
            settings: SettingsService::new(pool.clone(), redis.clone()),
            redis: redis.clone(),
            keyring: Arc::new(
                Keyring::from_spec(&a.kek_keys, &a.kek_current).expect("KEK sudah divalidasi"),
            ),
            pepper: config.password_pepper.as_bytes().to_vec(),
            tos_version: a.tos_version.clone(),
        });
        let media_clock: Arc<dyn domain::clock::Clock> = if config.notify.e2e_test_hooks {
            Arc::new(domain::clock::OffsetClock)
        } else {
            Arc::new(SystemClock)
        };
        let media = s3.map(|cfg| MediaService {
            pool: pool.clone(),
            s3: Arc::new(integrations::s3::S3Client::new(cfg)),
            settings: SettingsService::new(pool.clone(), redis.clone()),
            clock: media_clock,
        });
        let onboarding = services::onboarding::OnboardingService::new(
            pool.clone(),
            SettingsService::new(pool.clone(), redis.clone()),
            Arc::new(
                Keyring::from_spec(&a.kek_keys, &a.kek_current).expect("KEK sudah divalidasi"),
            ),
            config.password_pepper.as_bytes().to_vec(),
        );
        let gps = services::gps::GpsService::new(
            pool.clone(),
            redis.clone(),
            SettingsService::new(pool.clone(), redis.clone()),
            services::integrity::IntegrityService::new(
                config
                    .auth
                    .integrity_config()
                    .expect("konfigurasi integritas sudah divalidasi"),
                redis.clone(),
            ),
            Arc::new(SystemClock),
        );
        let keyring = Arc::new(
            Keyring::from_spec(&a.kek_keys, &a.kek_current).expect("KEK sudah divalidasi"),
        );
        Arc::new(Self {
            keyring,
            onboarding,
            otp,
            gps,
            media,
            auth,
            settings: SettingsService::new(pool.clone(), redis.clone()),
            limiter: RateLimiter::new(redis.clone()),
            config,
            pool,
            redis,
            metrics: Metrics::default(),
            stats_cache: Mutex::new(None),
            fault_stats: AtomicBool::new(false),
        })
    }
}
