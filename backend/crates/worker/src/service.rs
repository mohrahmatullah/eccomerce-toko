//! Proses worker: runner job tiap 5 detik (FRD §1.4) + penjadwalan housekeeping harian.

use crate::handlers::outbox_sender::{self, OutboxCtx, Senders};
use crate::handlers::{disputes, housekeeping, orders, privacy, strikes};
use crate::runner::Runner;
use domain::clock::{Clock, OffsetClock, SystemClock};
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

/// Interval runner (FRD §1.4).
pub const POLL_INTERVAL: Duration = Duration::from_secs(5);

/// Jalankan worker sampai `shutdown` bernilai true. Galat sementara dicatat, tidak menghentikan proses.
pub async fn run(pool: PgPool, mut shutdown: watch::Receiver<bool>) {
    let cfg = NotifyEnv::from_env();
    // Hook E2E memajukan jam proses-lebar; tanpa flag, jam sistem murni.
    let clock: Arc<dyn Clock> = if cfg.e2e_test_hooks {
        Arc::new(OffsetClock)
    } else {
        Arc::new(SystemClock)
    };
    let mut runner = Runner::with_clock(pool.clone(), clock.clone());
    housekeeping::register(&mut runner, clock.clone());
    housekeeping::register_media(
        &mut runner,
        clock.clone(),
        integrations::s3::S3Config::from_env()
            .map(|c| Arc::new(integrations::s3::S3Client::new(c))),
    );
    let redis = match var("REDIS_URL") {
        Some(url) => cache::redis::RedisCache::connect(&url).await.ok(),
        None => None,
    };
    let order_ctx = Arc::new(orders::OrderCtx {
        pool: pool.clone(),
        clock: clock.clone(),
        app_url: cfg.app_url.clone(),
        redis,
    });
    orders::register(&mut runner, order_ctx.clone());
    disputes::register(&mut runner, order_ctx);
    strikes::register(&mut runner, pool.clone(), clock.clone());
    privacy::register(
        &mut runner,
        pool.clone(),
        clock.clone(),
        integrations::s3::S3Config::from_env()
            .map(|c| Arc::new(integrations::s3::S3Client::new(c))),
    );
    let outbox = OutboxCtx {
        pool: pool.clone(),
        clock: clock.clone(),
        senders: cfg.senders(),
    };
    tracing::info!("worker berjalan");
    let mut scheduled_day = None;
    loop {
        let now = clock.now();
        let day = now.date_naive();
        if scheduled_day != Some(day) {
            if let Err(e) = privacy::ensure_scheduled(&pool, now).await {
                tracing::error!(error = %e, "gagal menjadwalkan retensi privasi");
            }
            match housekeeping::ensure_scheduled(&pool, now).await {
                Ok(n) => {
                    scheduled_day = Some(day);
                    tracing::info!(new_jobs = n, "housekeeping harian dijadwalkan");
                }
                Err(e) => tracing::error!(error = %e, "gagal menjadwalkan housekeeping"),
            }
        }
        if let Err(e) = runner.run_once().await {
            tracing::error!(error = %e, "putaran runner gagal");
        }
        if let Err(e) = outbox_sender::send_due(&outbox).await {
            tracing::error!(error = %e, "putaran outbox gagal");
        }
        tokio::select! {
            _ = tokio::time::sleep(POLL_INTERVAL) => {}
            _ = shutdown.changed() => return,
        }
    }
}

/// Konfigurasi notifikasi dari lingkungan (WA/FCM/VAPID). Kanal tanpa kredensial dianggap belum
/// dikonfigurasi: barisnya `FAILED` dengan `CHANNEL_NOT_CONFIGURED`, bukan hilang diam-diam.
pub struct NotifyEnv {
    pub app_url: String,
    pub e2e_test_hooks: bool,
    wa: Option<integrations::whatsapp::WaConfig>,
    fcm: Option<integrations::fcm::FcmConfig>,
    vapid: Option<integrations::webpush::VapidKeys>,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

impl NotifyEnv {
    pub fn from_env() -> Self {
        let wa = match (var("WA_PHONE_NUMBER_ID"), var("WA_ACCESS_TOKEN")) {
            (Some(phone_number_id), Some(access_token)) => Some(integrations::whatsapp::WaConfig {
                base_url: var("WA_API_BASE")
                    .unwrap_or_else(|| "https://graph.facebook.com/v21.0".into()),
                phone_number_id,
                access_token,
            }),
            _ => None,
        };
        // TODO(verify): token OAuth2 akun layanan FCM diperbarui di luar proses (deploy, tugas 10.x).
        let fcm = match (var("FCM_PROJECT_ID"), var("FCM_ACCESS_TOKEN")) {
            (Some(project_id), Some(access_token)) => Some(integrations::fcm::FcmConfig {
                base_url: var("FCM_API_BASE")
                    .unwrap_or_else(|| "https://fcm.googleapis.com".into()),
                project_id,
                access_token,
            }),
            _ => None,
        };
        let vapid = var("VAPID_PRIVATE_KEY").and_then(|k| {
            integrations::webpush::VapidKeys::from_private_b64url(
                &k,
                &var("VAPID_SUBJECT").unwrap_or_else(|| "mailto:ops@daridanke.id".into()),
            )
            .map_err(|e| tracing::error!(error = %e, "VAPID_PRIVATE_KEY tidak valid"))
            .ok()
        });
        Self {
            app_url: var("APP_URL").unwrap_or_else(|| "https://app.daridanke.id".into()),
            e2e_test_hooks: matches!(var("E2E_TEST_HOOKS").as_deref(), Some("1" | "true")),
            wa,
            fcm,
            vapid,
        }
    }

    pub fn senders(&self) -> Senders {
        Senders {
            wa: self.wa.clone().map(integrations::whatsapp::WaClient::new),
            fcm: self.fcm.clone().map(integrations::fcm::FcmClient::new),
            push: self
                .vapid
                .clone()
                .map(integrations::webpush::WebPushClient::new),
        }
    }
}
