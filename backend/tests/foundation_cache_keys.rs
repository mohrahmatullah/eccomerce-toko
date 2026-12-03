//! Change platform-foundation, tugas 2.2: registry kunci Redis (skenario M04).
//! FRD §1.5: semua kunci lewat registry, TTL wajib (jitter +-10% untuk cache), tanpa PII.

mod common;

use cache::keys::{self, Digest, Key, KEY_CATALOG};
use cache::redis::{CacheError, RedisCache};
use common::redis_url;

/// Awalan kunci pada tabel FRD §1.5 (kunci ber-TTL).
const FRD_PREFIXES: [&str; 17] = [
    "cfg:",
    "cat:tree",
    "store:",
    "store:",
    "disc:",
    "quote:",
    "rl:",
    "otp:cool:",
    "otp:cnt:",
    "pin:fail:",
    "login:fail:",
    "idem:",
    "integ:nonce:",
    "lock:order:",
    "sess:revoked:",
    "dev:blocked:",
    "seller:seen:",
];

fn sample_keys() -> Vec<Key> {
    let phone = Digest::of("+6281234567890");
    let account = Digest::of("budi@example.test");
    vec![
        keys::cfg("radius_global_max_m"),
        keys::cat_tree(),
        keys::store_card("11111111-1111-1111-1111-111111111111"),
        keys::store_open("11111111-1111-1111-1111-111111111111"),
        keys::disc("qqguwvw", 3000, &Digest::of("filter")),
        keys::quote("22222222-2222-2222-2222-222222222222"),
        keys::rate_limit("default_user", "33333333-3333-3333-3333-333333333333", 60),
        keys::otp_cooldown(&phone),
        keys::otp_count(&phone),
        keys::pin_fail("44444444-4444-4444-4444-444444444444"),
        keys::login_fail(&account, 900),
        keys::idempotency(
            "55555555-5555-5555-5555-555555555555",
            "POST /buyer/orders",
            "66666666-6666-6666-6666-666666666666",
        ),
        keys::integrity_nonce(&Digest::of("nonce")),
        keys::order_lock("44444444-4444-4444-4444-444444444444"),
        keys::session_revoked("jti-abc", 900),
        keys::user_revoked("33333333-3333-3333-3333-333333333333", 900),
        keys::device_blocked(&Digest::of("fingerprint")),
        keys::seller_seen("11111111-1111-1111-1111-111111111111"),
    ]
}

#[test]
fn catalog_matches_the_frd_table_and_every_key_has_ttl() {
    let catalog_prefixes: Vec<&str> = KEY_CATALOG.iter().map(|e| e.prefix).collect();
    for p in FRD_PREFIXES {
        assert!(
            catalog_prefixes.contains(&p),
            "awalan {p} dari FRD §1.5 harus ada di registry"
        );
    }
    for key in sample_keys() {
        assert!(key.ttl_secs() > 0, "{} harus punya TTL > 0", key.name());
        assert!(
            KEY_CATALOG.iter().any(|e| key.name().starts_with(e.prefix)),
            "{} harus terdaftar di KEY_CATALOG",
            key.name()
        );
    }
}

#[test]
fn ttl_values_follow_the_frd_table() {
    assert_eq!(keys::cfg("k").ttl_secs(), 60);
    assert_eq!(keys::cat_tree().ttl_secs(), 600);
    assert_eq!(keys::store_card("s").ttl_secs(), 60);
    assert_eq!(keys::store_open("s").ttl_secs(), 30);
    assert_eq!(keys::disc("g", 1000, &Digest::of("f")).ttl_secs(), 30);
    assert_eq!(keys::quote("q").ttl_secs(), 300);
    assert_eq!(
        keys::rate_limit("b", "k", 90).ttl_secs(),
        90,
        "limiter: TTL = jendela"
    );
    assert_eq!(keys::otp_cooldown(&Digest::of("p")).ttl_secs(), 60);
    assert_eq!(keys::otp_count(&Digest::of("p")).ttl_secs(), 3600);
    assert_eq!(keys::pin_fail("o").ttl_secs(), 1800);
    assert_eq!(keys::idempotency("u", "e", "k").ttl_secs(), 86_400);
    assert_eq!(keys::integrity_nonce(&Digest::of("n")).ttl_secs(), 180);
    assert_eq!(keys::order_lock("o").ttl_secs(), 10);
    assert_eq!(keys::device_blocked(&Digest::of("f")).ttl_secs(), 300);
    assert_eq!(keys::seller_seen("s").ttl_secs(), 120);
    // TTL variabel dibatasi: login 15 mnt - 24 jam, sesi dicabut <= 15 mnt
    assert_eq!(
        keys::login_fail(&Digest::of("a"), 10).ttl_secs(),
        900,
        "dinaikkan ke minimum 15 mnt"
    );
    assert_eq!(
        keys::login_fail(&Digest::of("a"), 999_999).ttl_secs(),
        86_400,
        "dipotong ke maksimum 24 jam"
    );
    assert_eq!(
        keys::session_revoked("j", 99_999).ttl_secs(),
        900,
        "dipotong ke umur access token"
    );
}

#[test]
fn jitter_stays_within_ten_percent_for_cache_keys_only() {
    let cache_key = keys::cfg("radius_global_max_m");
    let mut seen_different = false;
    for _ in 0..500 {
        let t = cache_key.ttl_with_jitter().as_secs_f64();
        assert!((54.0..=66.0).contains(&t), "jitter {t} di luar 60 +-10%");
        if (t - 60.0).abs() > f64::EPSILON {
            seen_different = true;
        }
    }
    assert!(seen_different, "jitter harus benar-benar bervariasi");
    // penghitung, kunci anti-replay, lock, dan idempotensi memakai jendela tepat
    for k in [
        keys::rate_limit("b", "k", 60),
        keys::order_lock("o"),
        keys::integrity_nonce(&Digest::of("n")),
        keys::idempotency("u", "e", "k"),
    ] {
        assert_eq!(
            k.ttl_with_jitter().as_secs(),
            k.ttl_secs(),
            "{} tidak boleh di-jitter",
            k.name()
        );
    }
}

#[test]
fn digest_hides_the_input() {
    let a = Digest::of("+6281234567890");
    let b = Digest::of("+6281234567891");
    assert_eq!(a, Digest::of("+6281234567890"), "deterministik");
    assert_ne!(a, b);
    assert_eq!(a.as_str().len(), 32);
    assert!(a.as_str().bytes().all(|c| c.is_ascii_hexdigit()));
    assert!(!a.as_str().contains("6281234567890"));
    let k = keys::otp_cooldown(&a);
    assert!(
        !k.name().contains("81234567890"),
        "nomor telepon utuh tidak boleh ada di kunci: {}",
        k.name()
    );
}

/// platform-foundation-M04: semua kunci di Redis ber-TTL dan tanpa PII.
#[tokio::test]
async fn m04_every_stored_key_has_a_ttl_and_no_pii() {
    let redis = RedisCache::connect(&redis_url(1))
        .await
        .expect("Redis harus berjalan (docker compose up)");
    redis.flush_db().await.unwrap();

    // jalankan alur cache: tulis lewat satu-satunya API tulis (butuh `Key`, jadi selalu ber-TTL)
    for (i, key) in sample_keys().into_iter().enumerate() {
        redis.set(&key, &format!("nilai-{i}")).await.unwrap();
    }
    assert!(
        redis.set_nx(&keys::quote("nx-1"), "1").await.unwrap(),
        "NX pertama berhasil"
    );
    assert!(
        !redis.set_nx(&keys::quote("nx-1"), "2").await.unwrap(),
        "NX kedua ditolak"
    );
    assert_eq!(
        redis.getdel(&keys::quote("nx-1")).await.unwrap().as_deref(),
        Some("1")
    );

    let all = redis.scan_all().await.unwrap();
    assert!(all.len() >= 18, "ditemukan {} kunci", all.len());
    let pii = regex_lite_phone();
    for (name, pttl, value) in all {
        assert!(pttl > 0, "kunci {name} tanpa TTL (pttl={pttl})");
        assert!(
            KEY_CATALOG.iter().any(|e| name.starts_with(e.prefix)),
            "kunci {name} tidak terdaftar di registry"
        );
        assert!(!pii(&name), "kunci mengandung PII: {name}");
        assert!(!pii(&value), "nilai mengandung PII: {value}");
    }
    redis.flush_db().await.unwrap();
}

/// Pemeriksa PII sederhana: token numerik murni yang berbentuk nomor telepon Indonesia
/// (+62 / 62 / 08, 10-14 digit) atau NIK 16 digit. Token alfanumerik (UUID, hash) diabaikan.
fn regex_lite_phone() -> impl Fn(&str) -> bool {
    |s: &str| {
        s.split(|c: char| !c.is_ascii_alphanumeric() && c != '+')
            .filter(|t| !t.is_empty())
            .any(|token| {
                let t = token.trim_start_matches('+');
                if !t.bytes().all(|b| b.is_ascii_digit()) {
                    return false;
                }
                (t.starts_with("62") && (10..=14).contains(&t.len()))
                    || (t.starts_with("08") && (10..=13).contains(&t.len()))
                    || t.len() == 16
            })
    }
}

#[test]
fn pii_detector_catches_real_phone_numbers_and_ignores_uuids() {
    let pii = regex_lite_phone();
    for bad in [
        "+6281234567890",
        "081234567890",
        "6281234567890",
        "otp:cool:+6281234567890",
        "3174012345678901",
    ] {
        assert!(pii(bad), "harus terdeteksi: {bad}");
    }
    for ok in [
        "33333333-3333-3333-3333-333333333333",
        "cfg:radius_global_max_m",
        "9f8e7d6c5b4a39281706f5e4d3c2b1a0",
        "nilai-3",
    ] {
        assert!(!pii(ok), "tidak boleh terdeteksi: {ok}");
    }
}

#[tokio::test]
async fn redis_down_is_reported_as_unavailable_quickly() {
    let started = std::time::Instant::now();
    let err = RedisCache::connect("redis://127.0.0.1:1/0")
        .await
        .err()
        .expect("harus gagal");
    assert!(matches!(err, CacheError::Unavailable(_)), "{err:?}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "gagal cepat, bukan menggantung"
    );
}
