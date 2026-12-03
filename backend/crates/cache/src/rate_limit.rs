//! Rate limit terpusat (FRD §6.10, §1.5): GCRA di Redis lewat skrip Lua atomik.
//! Redis tidak terjangkau: kebijakan kritis (OTP/PIN/login) fail-closed; kebijakan umum fail-open
//! dengan GCRA lokal per-instance (pelindung dasar, bukan pengganti limit terpusat).

use crate::keys;
use crate::redis::RedisCache;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailMode {
    /// Tolak bila tidak bisa memeriksa.
    Closed,
    /// Lanjut dengan limit lokal.
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    pub bucket: &'static str,
    pub limit: u32,
    pub window_secs: u64,
    pub mode: FailMode,
}

impl Policy {
    /// Untuk kebijakan yang angkanya berasal dari `system_settings` (mis. `otp_max_attempts`).
    pub const fn with_limit(self, limit: u32) -> Self {
        Self { limit, ..self }
    }
}

/// Katalog kebijakan = tabel FRD §6.10 (satu-satunya sumber angka limit rute).
/// Angka yang punya padanan di `system_settings` (OTP, pesanan per hari) dipasang lewat `with_limit`.
pub mod policies {
    use super::{FailMode::*, Policy};

    const fn p(
        bucket: &'static str,
        limit: u32,
        window_secs: u64,
        mode: super::FailMode,
    ) -> Policy {
        Policy {
            bucket,
            limit,
            window_secs,
            mode,
        }
    }

    pub const OTP_REQUEST_PHONE_HOURLY: Policy = p("otp_request_phone_hourly", 5, 3600, Closed);
    pub const OTP_REQUEST_PHONE_COOLDOWN: Policy = p("otp_request_phone_cooldown", 1, 60, Closed);
    pub const OTP_REQUEST_IP_HOURLY: Policy = p("otp_request_ip_hourly", 10, 3600, Closed);
    pub const OTP_REQUEST_DEVICE_DAILY: Policy = p("otp_request_device_daily", 20, 86_400, Closed);
    pub const OTP_VERIFY: Policy = p("otp_verify", 5, 300, Closed);
    pub const LOGIN_FAILS: Policy = p("login_fails", 5, 900, Closed);
    pub const ORDER_CREATE_MINUTE: Policy = p("order_create_minute", 3, 60, Open);
    pub const ORDER_CREATE_DAY: Policy = p("order_create_day", 10, 86_400, Open);
    pub const PIN_VERIFY: Policy = p("pin_verify", 5, 1800, Closed);
    pub const DISCOVERY: Policy = p("discovery", 60, 60, Open);
    pub const UPLOAD_PRESIGN: Policy = p("upload_presign", 30, 3600, Open);
    pub const ADMIN_LOGIN: Policy = p("admin_login", 5, 900, Closed);
    pub const WEBHOOK: Policy = p("webhook", 600, 60, Open);
    pub const DEFAULT_USER: Policy = p("default_user", 120, 60, Open);
    pub const DEFAULT_IP: Policy = p("default_ip", 300, 60, Open);

    pub fn all() -> Vec<Policy> {
        vec![
            OTP_REQUEST_PHONE_HOURLY,
            OTP_REQUEST_PHONE_COOLDOWN,
            OTP_REQUEST_IP_HOURLY,
            OTP_REQUEST_DEVICE_DAILY,
            OTP_VERIFY,
            LOGIN_FAILS,
            ORDER_CREATE_MINUTE,
            ORDER_CREATE_DAY,
            PIN_VERIFY,
            DISCOVERY,
            UPLOAD_PRESIGN,
            ADMIN_LOGIN,
            WEBHOOK,
            DEFAULT_USER,
            DEFAULT_IP,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allowed {
        remaining: u32,
    },
    /// Tolak dengan `429 RATE_LIMITED` dan header `Retry-After` (detik).
    Limited {
        retry_after_secs: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub decision: Decision,
    /// True bila Redis tidak dapat dipakai (keputusan diambil dari mode degradasi).
    pub degraded: bool,
}

/// Retry-After saat fail-closed karena Redis mati.
const CLOSED_RETRY_SECS: u64 = 30;

pub struct RateLimiter {
    redis: Option<RedisCache>,
    script: redis::Script,
    local: Mutex<HashMap<String, f64>>,
    epoch: Instant,
}

impl RateLimiter {
    pub fn new(redis: Option<RedisCache>) -> Self {
        Self {
            redis,
            script: redis::Script::new(include_str!("lua/gcra.lua")),
            local: Mutex::new(HashMap::new()),
            epoch: Instant::now(),
        }
    }

    pub async fn check(&self, policy: &Policy, subject: &str) -> Outcome {
        self.check_inner(policy, subject, None).await
    }

    /// Seperti `check` dengan jam yang disuntikkan (ms). Hanya untuk tes: jam nyata membuat GCRA
    /// memulihkan slot di tengah tes yang lambat. Gunakan subjek unik per tes pada Redis yang bersih.
    #[doc(hidden)]
    pub async fn check_at(&self, policy: &Policy, subject: &str, now_ms: i64) -> Outcome {
        self.check_inner(policy, subject, Some(now_ms)).await
    }

    async fn check_inner(
        &self,
        policy: &Policy,
        subject: &str,
        now_override: Option<i64>,
    ) -> Outcome {
        let window_ms = policy.window_secs as f64 * 1000.0;
        let interval_ms = window_ms / f64::from(policy.limit.max(1));

        if let Some(redis) = &self.redis {
            if let Ok(mut conn) = redis.conn() {
                let key = keys::rate_limit(policy.bucket, subject, policy.window_secs);
                let mut invocation = self.script.key(key.name());
                invocation.arg(interval_ms).arg(window_ms);
                if let Some(now) = now_override {
                    invocation.arg(now);
                }
                let res: Result<(i64, i64, i64), _> = invocation.invoke_async(&mut conn).await;
                match res {
                    Ok((1, remaining, _)) => {
                        return Outcome {
                            decision: Decision::Allowed {
                                remaining: remaining.max(0) as u32,
                            },
                            degraded: false,
                        };
                    }
                    Ok((_, _, retry_ms)) => {
                        return Outcome {
                            decision: Decision::Limited {
                                retry_after_secs: ceil_secs(retry_ms as f64),
                            },
                            degraded: false,
                        };
                    }
                    Err(e) => tracing_warn(policy, &e.to_string()),
                }
            }
        }
        self.degraded(policy, subject, interval_ms, window_ms, now_override)
    }

    fn degraded(
        &self,
        policy: &Policy,
        subject: &str,
        interval_ms: f64,
        window_ms: f64,
        now_override: Option<i64>,
    ) -> Outcome {
        let decision = match policy.mode {
            FailMode::Closed => Decision::Limited {
                retry_after_secs: CLOSED_RETRY_SECS,
            },
            FailMode::Open => self.local_check(
                &format!("{}:{subject}", policy.bucket),
                interval_ms,
                window_ms,
                now_override,
            ),
        };
        Outcome {
            decision,
            degraded: true,
        }
    }

    /// GCRA di memori proses (per-instance).
    fn local_check(
        &self,
        key: &str,
        interval_ms: f64,
        window_ms: f64,
        now_override: Option<i64>,
    ) -> Decision {
        let now =
            now_override.map_or_else(|| self.epoch.elapsed().as_secs_f64() * 1000.0, |n| n as f64);
        let mut map = self.local.lock().expect("mutex limiter lokal");
        if map.len() > 10_000 {
            map.retain(|_, tat| *tat > now);
        }
        let tat = map.get(key).copied().unwrap_or(now).max(now);
        let new_tat = tat + interval_ms;
        let allow_at = new_tat - window_ms;
        if now < allow_at {
            return Decision::Limited {
                retry_after_secs: ceil_secs(allow_at - now),
            };
        }
        map.insert(key.to_owned(), new_tat);
        Decision::Allowed {
            remaining: ((window_ms - (new_tat - now)) / interval_ms + 1e-6)
                .floor()
                .max(0.0) as u32,
        }
    }
}

fn ceil_secs(ms: f64) -> u64 {
    ((ms / 1000.0).ceil() as u64).max(1)
}

fn tracing_warn(policy: &Policy, err: &str) {
    // `tracing` belum menjadi dependensi crate ini; stderr cukup sampai logging terpusat (tugas 4.3).
    eprintln!("rate limiter: Redis gagal untuk {}: {err}", policy.bucket);
}
