use crate::config::Config;
use cache::rate_limit::RateLimiter;
use cache::redis::RedisCache;
use dto::PublicStats;
use services::settings::SettingsService;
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
    pub metrics: Metrics,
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
}

pub type AppState = Arc<Inner>;

impl Inner {
    pub fn new(config: Config, pool: PgPool, redis: Option<RedisCache>) -> AppState {
        Arc::new(Self {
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
