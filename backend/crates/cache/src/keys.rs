//! Registry kunci Redis (FRD §1.5). Satu-satunya tempat kunci dibuat; setiap kunci membawa TTL,
//! sehingga API tulis (`RedisCache::set`) tidak bisa menulis kunci tanpa kedaluwarsa.
//! Data pribadi (telepon, akun, fingerprint) hanya masuk kunci sebagai `Digest`, tidak pernah mentah.

use sha2::{Digest as _, Sha256};
use std::sync::OnceLock;
use std::time::Duration;

/// Kunci siap pakai: nama + TTL dasar + apakah di-jitter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    name: String,
    ttl_secs: u64,
    jitter: bool,
}

impl Key {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn ttl_secs(&self) -> u64 {
        self.ttl_secs
    }
    /// TTL dengan jitter +-10% (cegah stampede) untuk kunci cache; kunci jendela memakai TTL tepat.
    pub fn ttl_with_jitter(&self) -> Duration {
        if !self.jitter {
            return Duration::from_secs(self.ttl_secs);
        }
        let factor: f64 = rand::random_range(0.9..=1.1);
        Duration::from_secs_f64((self.ttl_secs as f64 * factor).max(1.0))
    }
}

pub struct CatalogEntry {
    pub prefix: &'static str,
    pub ttl: &'static str,
}

/// Semua awalan kunci yang boleh ada di Redis (tabel FRD §1.5 + `user:revoked:`).
pub const KEY_CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        prefix: "cfg:",
        ttl: "60s",
    },
    CatalogEntry {
        prefix: "cat:tree",
        ttl: "10m",
    },
    CatalogEntry {
        prefix: "store:",
        ttl: "60s card / 30s open",
    },
    CatalogEntry {
        prefix: "disc:",
        ttl: "30s",
    },
    CatalogEntry {
        prefix: "quote:",
        ttl: "300s",
    },
    CatalogEntry {
        prefix: "rl:",
        ttl: "jendela limit",
    },
    CatalogEntry {
        prefix: "otp:cool:",
        ttl: "60s",
    },
    CatalogEntry {
        prefix: "otp:cnt:",
        ttl: "1h",
    },
    CatalogEntry {
        prefix: "pin:fail:",
        ttl: "30m",
    },
    CatalogEntry {
        prefix: "login:fail:",
        ttl: "15m-24h",
    },
    CatalogEntry {
        prefix: "idem:",
        ttl: "24h",
    },
    CatalogEntry {
        prefix: "integ:nonce:",
        ttl: "3m",
    },
    CatalogEntry {
        prefix: "gps:last:",
        ttl: "10m",
    },
    CatalogEntry {
        prefix: "lock:order:",
        ttl: "10s",
    },
    CatalogEntry {
        prefix: "sess:revoked:",
        ttl: "<=15m",
    },
    CatalogEntry {
        prefix: "user:revoked:",
        ttl: "<=15m",
    },
    CatalogEntry {
        prefix: "dev:blocked:",
        ttl: "5m",
    },
    CatalogEntry {
        prefix: "seller:seen:",
        ttl: "120s",
    },
];

/// Saluran Pub/Sub (bukan kunci, tanpa TTL).
pub const CH_SETTINGS: &str = "ch:settings";
pub fn ch_orders(store_id: &str) -> String {
    format!("ch:orders:{store_id}")
}
pub const CH_ORDERS_ADMIN: &str = "ch:orders:admin";

static PEPPER: OnceLock<Vec<u8>> = OnceLock::new();

/// Dipanggil sekali saat bootstrap dengan rahasia dari env; tanpa itu hanya ada pemisah domain tetap
/// (cukup untuk tes, bukan untuk produksi).
pub fn init_pepper(pepper: &[u8]) {
    let _ = PEPPER.set(pepper.to_vec());
}

/// Hash pendek (32 hex) dari data pribadi agar aman dipakai di nama kunci.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digest(String);

impl Digest {
    pub fn of(input: &str) -> Self {
        let mut h = Sha256::new();
        h.update(b"daridanke:redis-key:");
        h.update(PEPPER.get().map_or(&[][..], Vec::as_slice));
        h.update(input.as_bytes());
        let hex: String = h
            .finalize()
            .iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect();
        Self(hex)
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn key(name: String, ttl_secs: u64, jitter: bool) -> Key {
    Key {
        name,
        ttl_secs,
        jitter,
    }
}

pub fn cfg(setting_key: &str) -> Key {
    key(format!("cfg:{setting_key}"), 60, true)
}
pub fn cat_tree() -> Key {
    key("cat:tree".into(), 600, true)
}
pub fn store_card(store_id: &str) -> Key {
    key(format!("store:{store_id}:card"), 60, true)
}
pub fn store_open(store_id: &str) -> Key {
    key(format!("store:{store_id}:open"), 30, true)
}
pub fn disc(geohash7: &str, radius_m: i32, filter_hash: &Digest) -> Key {
    key(
        format!("disc:{geohash7}:{radius_m}:{}", filter_hash.as_str()),
        30,
        true,
    )
}
pub fn quote(quote_id: &str) -> Key {
    key(format!("quote:{quote_id}"), 300, false)
}
/// Penghitung limiter: TTL = jendela (detik), tidak di-jitter.
pub fn rate_limit(bucket: &str, subject: &str, window_secs: u64) -> Key {
    key(format!("rl:{bucket}:{subject}"), window_secs.max(1), false)
}
pub fn otp_cooldown(phone: &Digest) -> Key {
    key(format!("otp:cool:{}", phone.as_str()), 60, false)
}
pub fn otp_count(phone: &Digest) -> Key {
    key(format!("otp:cnt:{}", phone.as_str()), 3600, false)
}
pub fn pin_fail(order_id: &str) -> Key {
    key(format!("pin:fail:{order_id}"), 1800, false)
}
/// TTL progresif 15 menit sampai 24 jam.
pub fn login_fail(account: &Digest, ttl_secs: u64) -> Key {
    key(
        format!("login:fail:{}", account.as_str()),
        ttl_secs.clamp(900, 86_400),
        false,
    )
}
pub fn idempotency(user_id: &str, endpoint: &str, idem_key: &str) -> Key {
    key(
        format!(
            "idem:{user_id}:{}:{idem_key}",
            Digest::of(endpoint).as_str()
        ),
        86_400,
        false,
    )
}
pub fn integrity_nonce(nonce_hash: &Digest) -> Key {
    key(format!("integ:nonce:{}", nonce_hash.as_str()), 180, false)
}
/// Fix terakhir pengguna untuk cek kecepatan (gps-integrity, [DERIVED] TTL 600 dtk). Hanya Digest, tanpa id mentah.
pub fn gps_last(user: &Digest) -> Key {
    key(format!("gps:last:{}", user.as_str()), 600, false)
}
pub fn order_lock(order_id: &str) -> Key {
    key(format!("lock:order:{order_id}"), 10, false)
}
/// Maksimum 15 menit (umur access token).
pub fn session_revoked(jti: &str, remaining_secs: u64) -> Key {
    key(
        format!("sess:revoked:{jti}"),
        remaining_secs.clamp(1, 900),
        false,
    )
}
pub fn user_revoked(user_id: &str, remaining_secs: u64) -> Key {
    key(
        format!("user:revoked:{user_id}"),
        remaining_secs.clamp(1, 900),
        false,
    )
}
pub fn device_blocked(fingerprint: &Digest) -> Key {
    key(format!("dev:blocked:{}", fingerprint.as_str()), 300, true)
}
pub fn seller_seen(store_id: &str) -> Key {
    key(format!("seller:seen:{store_id}"), 120, false)
}
