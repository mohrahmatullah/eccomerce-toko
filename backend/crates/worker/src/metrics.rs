//! Metrik worker (notifications-worker 2.8): job lag/failed, kedalaman outbox, rasio gagal WhatsApp.
//! Counter proses disimpan di atomik global; nilai berbasis data dihitung dari DB saat di-scrape.

use sqlx::PgPool;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

static JOB_FAILED_TOTAL: AtomicU64 = AtomicU64::new(0);
static JOB_LAG_SECONDS: AtomicI64 = AtomicI64::new(0);
static PLATFORM_NOTIFY_FAILURE_TOTAL: AtomicU64 = AtomicU64::new(0);

/// Job yang masuk dead-letter (`FAILED`) sejak proses mulai.
pub fn job_failed_total() -> u64 {
    JOB_FAILED_TOTAL.load(Ordering::Relaxed)
}

pub(crate) fn inc_job_failed() {
    JOB_FAILED_TOTAL.fetch_add(1, Ordering::Relaxed);
}

/// Selisih detik antara sekarang dan `run_at` job `PENDING` tertua yang sudah jatuh tempo (0 bila kosong).
pub fn job_lag_seconds() -> i64 {
    JOB_LAG_SECONDS.load(Ordering::Relaxed)
}

pub(crate) fn set_job_lag(secs: i64) {
    JOB_LAG_SECONDS.store(secs.max(0), Ordering::Relaxed);
}

/// Kejadian pengecualian adil (perpanjangan timer karena kegagalan notifikasi platform); sinyal ke admin.
pub fn platform_notify_failure_total() -> u64 {
    PLATFORM_NOTIFY_FAILURE_TOTAL.load(Ordering::Relaxed)
}

pub(crate) fn inc_platform_notify_failure() {
    PLATFORM_NOTIFY_FAILURE_TOTAL.fetch_add(1, Ordering::Relaxed);
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub job_lag_seconds: i64,
    pub job_failed_total: u64,
    pub outbox_queue_depth: i64,
    /// Rasio WhatsApp `FAILED` dari (`SENT`+`DELIVERED`+`READ`+`FAILED`) satu jam terakhir; 0 bila tanpa data.
    pub wa_failure_ratio: f64,
}

pub async fn snapshot(pool: &PgPool) -> Result<Snapshot, sqlx::Error> {
    let depth: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notification_outbox WHERE status IN ('QUEUED','SENDING')",
    )
    .fetch_one(pool)
    .await?;
    let (failed, total): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE status='FAILED'), \
                count(*) FILTER (WHERE status IN ('SENT','DELIVERED','READ','FAILED')) \
         FROM notification_outbox \
         WHERE channel='WHATSAPP' AND created_at > now() - interval '1 hour'",
    )
    .fetch_one(pool)
    .await?;
    Ok(Snapshot {
        job_lag_seconds: job_lag_seconds(),
        job_failed_total: job_failed_total(),
        outbox_queue_depth: depth,
        wa_failure_ratio: if total == 0 {
            0.0
        } else {
            failed as f64 / total as f64
        },
    })
}

impl Snapshot {
    /// Format teks Prometheus.
    pub fn render(&self) -> String {
        format!(
            "# TYPE job_lag_seconds gauge\njob_lag_seconds {}\n\
             # TYPE job_failed_total counter\njob_failed_total {}\n\
             # TYPE outbox_queue_depth gauge\noutbox_queue_depth {}\n\
             # TYPE wa_failure_ratio gauge\nwa_failure_ratio {:.4}\n\
             # TYPE platform_notify_failure_total counter\nplatform_notify_failure_total {}\n",
            self.job_lag_seconds,
            self.job_failed_total,
            self.outbox_queue_depth,
            self.wa_failure_ratio,
            platform_notify_failure_total(),
        )
    }
}
