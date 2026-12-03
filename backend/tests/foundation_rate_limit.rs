//! Change platform-foundation, tugas 2.4: limiter GCRA terpusat (skenario N06 dan E07).
//! Sumber angka: FRD §6.10. Limit kritis (OTP/PIN/login) fail-closed; limit umum fail-open dengan limit lokal.

mod common;

use cache::rate_limit::{policies, Decision, FailMode, Policy, RateLimiter};
use cache::redis::RedisCache;
use common::redis_url;
use std::time::Duration;

/// Redis (database 3) dipakai bersama; tes yang menyentuhnya berjalan bergantian.
static REDIS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// (bucket, limit, jendela detik, mode) menurut FRD §6.10.
const EXPECTED: [(&str, u32, u64, FailMode); 15] = [
    ("otp_request_phone_hourly", 5, 3600, FailMode::Closed),
    ("otp_request_phone_cooldown", 1, 60, FailMode::Closed),
    ("otp_request_ip_hourly", 10, 3600, FailMode::Closed),
    ("otp_request_device_daily", 20, 86_400, FailMode::Closed),
    ("otp_verify", 5, 300, FailMode::Closed),
    ("login_fails", 5, 900, FailMode::Closed),
    ("order_create_minute", 3, 60, FailMode::Open),
    ("order_create_day", 10, 86_400, FailMode::Open),
    ("pin_verify", 5, 1800, FailMode::Closed),
    ("discovery", 60, 60, FailMode::Open),
    ("upload_presign", 30, 3600, FailMode::Open),
    ("admin_login", 5, 900, FailMode::Closed),
    ("webhook", 600, 60, FailMode::Open),
    ("default_user", 120, 60, FailMode::Open),
    ("default_ip", 300, 60, FailMode::Open),
];

async fn limiter() -> (RateLimiter, RedisCache) {
    let redis = RedisCache::connect(&redis_url(3))
        .await
        .expect("Redis harus berjalan (docker compose up)");
    redis.flush_db().await.unwrap();
    (RateLimiter::new(Some(redis.clone())), redis)
}

#[test]
fn catalog_matches_frd_section_6_10() {
    let all = policies::all();
    assert_eq!(all.len(), EXPECTED.len());
    for (bucket, limit, window, mode) in EXPECTED {
        let p = all
            .iter()
            .find(|p| p.bucket == bucket)
            .unwrap_or_else(|| panic!("kebijakan {bucket} harus ada"));
        assert_eq!(
            (p.limit, p.window_secs, p.mode),
            (limit, window, mode),
            "{bucket}"
        );
    }
    // OTP, PIN, login, admin login fail-closed; sisanya fail-open
    for p in &all {
        let critical = p.bucket.starts_with("otp_")
            || p.bucket.starts_with("pin_")
            || p.bucket.contains("login");
        assert_eq!(
            p.mode == FailMode::Closed,
            critical,
            "{} mode salah",
            p.bucket
        );
    }
}

/// platform-foundation-N06: permintaan ke-121 per menit ditolak dengan Retry-After.
#[tokio::test]
async fn n06_default_user_limit_rejects_the_121st_request() {
    let _guard = REDIS_LOCK.lock().await;
    let (rl, _) = limiter().await;
    let p = policies::DEFAULT_USER;
    for i in 1..=120 {
        match rl.check(&p, "user-1").await.decision {
            Decision::Allowed { .. } => {}
            Decision::Limited { .. } => panic!("permintaan ke-{i} seharusnya lolos"),
        }
    }
    match rl.check(&p, "user-1").await.decision {
        Decision::Limited { retry_after_secs } => assert!(
            (1..=60).contains(&retry_after_secs),
            "Retry-After {retry_after_secs}"
        ),
        Decision::Allowed { .. } => panic!("permintaan ke-121 harus ditolak"),
    }
    // pengguna lain tidak terpengaruh
    assert!(matches!(
        rl.check(&p, "user-2").await.decision,
        Decision::Allowed { .. }
    ));
}

/// Setiap baris §6.10: tepat `limit` permintaan lolos, berikutnya ditolak.
#[tokio::test]
async fn every_policy_allows_exactly_its_limit() {
    let _guard = REDIS_LOCK.lock().await;
    let (rl, _) = limiter().await;
    for p in policies::all() {
        let subject = format!("s-{}", p.bucket);
        let mut allowed = 0;
        for _ in 0..(p.limit + 3) {
            if matches!(
                rl.check(&p, &subject).await.decision,
                Decision::Allowed { .. }
            ) {
                allowed += 1;
            }
        }
        assert_eq!(
            allowed, p.limit,
            "{}: harus tepat {} lolos",
            p.bucket, p.limit
        );
    }
}

#[tokio::test]
async fn remaining_counts_down_and_capacity_recovers_over_time() {
    let _guard = REDIS_LOCK.lock().await;
    let (rl, _) = limiter().await;
    let p = Policy {
        bucket: "uji_cepat",
        limit: 5,
        window_secs: 2,
        mode: FailMode::Open,
    };
    let mut remaining = vec![];
    for _ in 0..5 {
        match rl.check(&p, "x").await.decision {
            Decision::Allowed { remaining: r } => remaining.push(r),
            Decision::Limited { .. } => panic!("5 pertama harus lolos"),
        }
    }
    assert_eq!(remaining, [4, 3, 2, 1, 0]);
    assert!(matches!(
        rl.check(&p, "x").await.decision,
        Decision::Limited { .. }
    ));
    // GCRA memulihkan satu slot tiap window/limit = 400 ms
    tokio::time::sleep(Duration::from_millis(550)).await;
    assert!(
        matches!(rl.check(&p, "x").await.decision, Decision::Allowed { .. }),
        "satu slot pulih"
    );
    assert!(
        matches!(rl.check(&p, "x").await.decision, Decision::Limited { .. }),
        "hanya satu"
    );
}

/// Kunci penghitung selalu ber-TTL (tidak ada kunci abadi di Redis).
#[tokio::test]
async fn limiter_keys_always_expire() {
    let _guard = REDIS_LOCK.lock().await;
    let (rl, redis) = limiter().await;
    for p in policies::all() {
        rl.check(&p, "ttl-check").await;
    }
    let all = redis.scan_all().await.unwrap();
    assert_eq!(all.len(), policies::all().len());
    for (name, pttl, _) in all {
        assert!(name.starts_with("rl:"), "{name}");
        assert!(pttl > 0, "{name} tanpa TTL");
    }
}

/// platform-foundation-E07: Redis mati -> OTP fail-closed, discovery tetap melayani dengan limit lokal.
#[tokio::test]
async fn e07_redis_down_fails_closed_for_critical_and_open_for_general() {
    let rl = RateLimiter::new(Some(RedisCache::disconnected()));

    let otp = rl
        .check(&policies::OTP_REQUEST_PHONE_HOURLY, "hash-nomor")
        .await;
    assert!(
        matches!(otp.decision, Decision::Limited { .. }),
        "OTP ditolak saat Redis mati"
    );
    assert!(otp.degraded);
    let login = rl.check(&policies::LOGIN_FAILS, "akun").await;
    assert!(matches!(login.decision, Decision::Limited { .. }));
    let pin = rl.check(&policies::PIN_VERIFY, "order").await;
    assert!(matches!(pin.decision, Decision::Limited { .. }));

    // discovery: tetap melayani, tetapi dibatasi limit lokal 60/mnt
    let mut allowed = 0;
    for _ in 0..70 {
        let o = rl.check(&policies::DISCOVERY, "buyer-1").await;
        assert!(o.degraded);
        if matches!(o.decision, Decision::Allowed { .. }) {
            allowed += 1;
        }
    }
    assert_eq!(allowed, 60, "limit lokal tetap 60/mnt");

    // tanpa klien Redis sama sekali: perilaku identik
    let none = RateLimiter::new(None);
    assert!(matches!(
        none.check(&policies::OTP_VERIFY, "x").await.decision,
        Decision::Limited { .. }
    ));
    assert!(matches!(
        none.check(&policies::DEFAULT_IP, "1.2.3.4").await.decision,
        Decision::Allowed { .. }
    ));
}

/// Permintaan paralel tidak melampaui batas (skrip Lua atomik).
#[tokio::test]
async fn concurrent_requests_never_exceed_the_limit() {
    let _guard = REDIS_LOCK.lock().await;
    let (rl, _) = limiter().await;
    let rl = std::sync::Arc::new(rl);
    let p = Policy {
        bucket: "uji_paralel",
        limit: 20,
        window_secs: 60,
        mode: FailMode::Closed,
    };
    let mut tasks = vec![];
    for _ in 0..100 {
        let rl = rl.clone();
        tasks.push(tokio::spawn(async move {
            matches!(
                rl.check(&p, "same").await.decision,
                Decision::Allowed { .. }
            )
        }));
    }
    let mut allowed = 0;
    for t in tasks {
        if t.await.unwrap() {
            allowed += 1;
        }
    }
    assert_eq!(
        allowed, 20,
        "tepat 20 dari 100 permintaan paralel yang lolos"
    );
}
