//! Proses worker: runner job tiap 5 detik (FRD §1.4) + penjadwalan housekeeping harian.

use crate::handlers::housekeeping;
use crate::runner::Runner;
use domain::clock::{Clock, SystemClock};
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

/// Interval runner (FRD §1.4).
pub const POLL_INTERVAL: Duration = Duration::from_secs(5);

/// Jalankan worker sampai `shutdown` bernilai true. Galat sementara dicatat, tidak menghentikan proses.
pub async fn run(pool: PgPool, mut shutdown: watch::Receiver<bool>) {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let mut runner = Runner::with_clock(pool.clone(), clock.clone());
    housekeeping::register(&mut runner, clock.clone());
    tracing::info!("worker berjalan");
    let mut scheduled_day = None;
    loop {
        let now = clock.now();
        let day = now.date_naive();
        if scheduled_day != Some(day) {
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
        tokio::select! {
            _ = tokio::time::sleep(POLL_INTERVAL) => {}
            _ = shutdown.changed() => return,
        }
    }
}
