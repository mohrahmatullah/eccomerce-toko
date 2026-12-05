//! Runner job (FRD §1.4, G1): ambil batch jatuh tempo dengan `FOR UPDATE SKIP LOCKED`, jalankan handler
//! idempoten, retry eksponensial maksimal 8 kali, lalu dead-letter `FAILED`.

use chrono::{DateTime, Duration, Utc};
use domain::clock::{Clock, SystemClock};
use serde_json::Value;
use sqlx::PgPool;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use uuid::Uuid;

/// Ukuran batch per putaran (FRD §1.4).
pub const BATCH_SIZE: i64 = 50;
/// Jumlah percobaan maksimum sebelum dead-letter (FRD §1.4).
pub const MAX_ATTEMPTS: i32 = 8;
/// Jeda dasar retry; berlipat tiap percobaan (5s, 10s, 20s, ...), dibatasi `MAX_BACKOFF`.
pub const BASE_BACKOFF_SECS: i64 = 5;
pub const MAX_BACKOFF_SECS: i64 = 3600;
/// Job `RUNNING` lebih lama dari ini dianggap macet (worker mati) dan dikembalikan ke antrean.
pub const STALE_AFTER_SECS: i64 = 300;

/// Hasil handler yang sukses: `Skipped` = status order sudah berubah, tanpa efek samping (SYS-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Skipped,
}

pub type HandlerFuture = Pin<Box<dyn Future<Output = Result<Outcome, String>> + Send>>;
pub type HandlerFn = Arc<dyn Fn(Value) -> HandlerFuture + Send + Sync>;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RunReport {
    pub done: usize,
    pub skipped: usize,
    pub retried: usize,
    /// Job yang masuk dead-letter pada putaran ini.
    pub failed: usize,
}

pub struct Runner {
    pool: PgPool,
    handlers: HashMap<String, HandlerFn>,
    clock: Arc<dyn Clock>,
    /// Metrik alert: total job yang masuk dead-letter sejak proses mulai.
    pub dead_letters: Arc<AtomicU64>,
}

fn backoff(attempts: i32) -> Duration {
    let exp = u32::try_from(attempts.saturating_sub(1))
        .unwrap_or(0)
        .min(20);
    Duration::seconds((BASE_BACKOFF_SECS << exp).min(MAX_BACKOFF_SECS))
}

impl Runner {
    pub fn new(pool: PgPool) -> Self {
        Self::with_clock(pool, Arc::new(SystemClock))
    }

    pub fn with_clock(pool: PgPool, clock: Arc<dyn Clock>) -> Self {
        Self {
            pool,
            handlers: HashMap::new(),
            clock,
            dead_letters: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn register<F, Fut>(&mut self, job_type: &str, f: F)
    where
        F: Fn(Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        self.register_outcome(job_type, move |p| {
            let fut = f(p);
            async move { fut.await.map(|()| Outcome::Done) }
        });
    }

    /// Handler yang dapat melaporkan `Outcome::Skipped`.
    pub fn register_outcome<F, Fut>(&mut self, job_type: &str, f: F)
    where
        F: Fn(Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Outcome, String>> + Send + 'static,
    {
        self.handlers
            .insert(job_type.to_owned(), Arc::new(move |p| Box::pin(f(p))));
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Satu putaran: kembalikan job macet, ambil batch jatuh tempo, jalankan, catat hasilnya.
    pub async fn run_once(&self) -> Result<RunReport, sqlx::Error> {
        let now = self.clock.now();
        self.reclaim_stale(now).await?;
        self.record_lag(now).await?;
        let claimed = self.claim(now).await?;
        let mut report = RunReport::default();
        for (id, job_type, payload, attempts) in claimed {
            let result = match self.handlers.get(&job_type) {
                Some(h) => h(payload).await,
                None => {
                    // Tipe tak dikenal tidak akan pernah sukses: dead-letter langsung, job lain jalan terus.
                    sqlx::query("UPDATE jobs SET status='FAILED', locked_at=NULL, last_error='UNKNOWN_JOB_TYPE' WHERE id=$1")
                        .bind(id)
                        .execute(&self.pool)
                        .await?;
                    self.dead_letters.fetch_add(1, Ordering::Relaxed);
                    crate::metrics::inc_job_failed();
                    tracing::error!(%id, job_type, "tipe job tidak dikenal");
                    report.failed += 1;
                    continue;
                }
            };
            match result {
                Ok(outcome) => {
                    let status = if outcome == Outcome::Skipped {
                        "SKIPPED"
                    } else {
                        "DONE"
                    };
                    sqlx::query("UPDATE jobs SET status=$2::job_status, locked_at=NULL, last_error=NULL WHERE id=$1")
                        .bind(id)
                        .bind(status)
                        .execute(&self.pool)
                        .await?;
                    if outcome == Outcome::Skipped {
                        report.skipped += 1;
                    } else {
                        report.done += 1;
                    }
                }
                Err(err) if attempts >= MAX_ATTEMPTS => {
                    sqlx::query("UPDATE jobs SET status='FAILED', locked_at=NULL, last_error=$2 WHERE id=$1")
                        .bind(id)
                        .bind(&err)
                        .execute(&self.pool)
                        .await?;
                    self.dead_letters.fetch_add(1, Ordering::Relaxed);
                    crate::metrics::inc_job_failed();
                    tracing::error!(%id, job_type, attempts, error = %err, "job masuk dead-letter");
                    report.failed += 1;
                }
                Err(err) => {
                    sqlx::query(
                        "UPDATE jobs SET status='PENDING', locked_at=NULL, last_error=$2, run_at=$3 WHERE id=$1",
                    )
                    .bind(id)
                    .bind(&err)
                    .bind(now + backoff(attempts))
                    .execute(&self.pool)
                    .await?;
                    tracing::warn!(%id, job_type, attempts, error = %err, "job gagal, dijadwalkan ulang");
                    report.retried += 1;
                }
            }
        }
        Ok(report)
    }

    /// Klaim atomik: baris yang dikunci worker lain dilewati (`SKIP LOCKED`), sisanya ditandai RUNNING.
    async fn claim(
        &self,
        now: DateTime<Utc>,
    ) -> Result<Vec<(Uuid, String, Value, i32)>, sqlx::Error> {
        sqlx::query_as(
            "WITH due AS (
               SELECT id FROM jobs WHERE status = 'PENDING' AND run_at <= $1
               ORDER BY run_at LIMIT $2 FOR UPDATE SKIP LOCKED)
             UPDATE jobs SET status='RUNNING', locked_at=$1, attempts = attempts + 1
             FROM due WHERE jobs.id = due.id
             RETURNING jobs.id, jobs.job_type, jobs.payload, jobs.attempts",
        )
        .bind(now)
        .bind(BATCH_SIZE)
        .fetch_all(&self.pool)
        .await
    }

    async fn record_lag(&self, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
        let oldest: Option<DateTime<Utc>> = sqlx::query_scalar(
            "SELECT min(run_at) FROM jobs WHERE status='PENDING' AND run_at <= $1",
        )
        .bind(now)
        .fetch_one(&self.pool)
        .await?;
        crate::metrics::set_job_lag(oldest.map_or(0, |t| (now - t).num_seconds()));
        Ok(())
    }

    async fn reclaim_stale(&self, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE jobs SET status='PENDING', locked_at=NULL
             WHERE status='RUNNING' AND locked_at < $1",
        )
        .bind(now - Duration::seconds(STALE_AFTER_SECS))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Putaran berkala tiap `interval` (FRD: 5 detik) sampai `shutdown` terpicu.
    pub async fn run_forever(
        &self,
        interval: std::time::Duration,
        mut shutdown: tokio::sync::watch::Receiver<bool>,
    ) {
        loop {
            if let Err(e) = self.run_once().await {
                tracing::error!(error = %e, "putaran runner gagal");
            }
            tokio::select! {
                _ = tokio::time::sleep(interval) => {}
                _ = shutdown.changed() => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_and_is_capped() {
        assert_eq!(backoff(1), Duration::seconds(5));
        assert_eq!(backoff(2), Duration::seconds(10));
        assert_eq!(backoff(3), Duration::seconds(20));
        assert_eq!(backoff(8), Duration::seconds(640));
        assert_eq!(backoff(40), Duration::seconds(MAX_BACKOFF_SECS));
    }
}
