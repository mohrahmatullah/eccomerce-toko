//! Jam yang dapat disuntikkan: tes memajukan waktu tanpa menunggu (FRD SYS-05).

use chrono::{DateTime, Duration, Utc};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// Jam manual untuk tes: bisa dimajukan.
pub struct FixedClock(Mutex<DateTime<Utc>>);

impl FixedClock {
    pub fn new(at: DateTime<Utc>) -> Self {
        Self(Mutex::new(at))
    }
    pub fn advance(&self, by: Duration) {
        let mut t = self.0.lock().expect("mutex jam");
        *t += by;
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("mutex jam")
    }
}

static TEST_OFFSET_SECS: AtomicI64 = AtomicI64::new(0);

/// Jam proses-lebar yang dapat dimajukan lewat hook E2E (`E2E_TEST_HOOKS=1`). Offset 0 = jam sistem.
/// API dan worker dalam satu proses (`--mode all`) berbagi offset yang sama.
pub struct OffsetClock;

impl OffsetClock {
    /// Majukan jam `secs` detik; mengembalikan offset total.
    pub fn advance(secs: i64) -> i64 {
        TEST_OFFSET_SECS.fetch_add(secs, Ordering::SeqCst) + secs
    }
    pub fn offset_secs() -> i64 {
        TEST_OFFSET_SECS.load(Ordering::SeqCst)
    }
}

impl Clock for OffsetClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now() + Duration::seconds(Self::offset_secs())
    }
}
