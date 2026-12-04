//! Change auth-rbac-isolation, tugas 1.4: OTP (CSPRNG, HMAC, TTL, 5 percobaan, cooldown) — N01, N02, E01, E02, E09 (SEC-04).

mod common;

use cache::keys;
use cache::rate_limit::RateLimiter;
use cache::redis::RedisCache;
use chrono::{Duration, TimeZone, Utc};
use common::redis_url;
use domain::clock::FixedClock;
use services::otp::{OtpConfig, OtpError, OtpPurpose, OtpService};
use services::settings::SettingsService;
use sqlx::PgPool;
use std::sync::Arc;

/// Redis (database 4) dipakai bersama; tes yang menyentuhnya berjalan bergantian.
static REDIS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const SECRET: &[u8] = b"rahasia-otp-uji";

struct Ctx {
    otp: OtpService,
    clock: Arc<FixedClock>,
}

fn t0() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 3, 1, 9, 0, 0).unwrap()
}

async fn ctx(pool: PgPool, fixed_code: Option<&str>, redis: Option<RedisCache>) -> Ctx {
    let clock = Arc::new(FixedClock::new(t0()));
    let settings = SettingsService::new(pool.clone(), None);
    let otp = OtpService::new(
        pool.clone(),
        RateLimiter::new(redis),
        settings,
        clock.clone(),
        OtpConfig {
            secret: SECRET.to_vec(),
            fixed_code: fixed_code.map(str::to_owned),
        },
    );
    Ctx { otp, clock }
}

async fn redis4() -> RedisCache {
    let r = RedisCache::connect(&redis_url(4))
        .await
        .expect("Redis harus berjalan");
    r.flush_db().await.unwrap();
    r
}

/// Kode OTP terakhir untuk nomor, dibaca dari outbox (yang akan dikirim worker WA).
async fn sent_code(pool: &PgPool, phone: &str) -> String {
    sqlx::query_scalar("SELECT params->>'code' FROM notification_outbox WHERE to_address=$1 ORDER BY created_at DESC, id LIMIT 1")
        .bind(phone)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

const PHONE: &str = "+6281234500001";
const P: OtpPurpose = OtpPurpose::Register;

#[sqlx::test(migrations = "../../migrations")]
async fn request_creates_a_six_digit_hmac_stored_code_and_queues_whatsapp(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), None, Some(redis4().await)).await;
    let issued = c
        .otp
        .request(PHONE, "BUYER", P, "10.0.0.1", "dev-1", true)
        .await
        .unwrap();
    assert_eq!(
        (issued.expires_in_secs, issued.resend_after_secs),
        (300, 60)
    );

    let code = sent_code(&pool, PHONE).await;
    assert_eq!(code.len(), 6);
    assert!(code.chars().all(|ch| ch.is_ascii_digit()), "{code}");

    // outbox: WhatsApp, template otp_verifikasi, QUEUED
    let row: (String, String, String) = sqlx::query_as(
        "SELECT channel::text, template, status::text FROM notification_outbox WHERE to_address=$1",
    )
    .bind(PHONE)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        row,
        ("WHATSAPP".into(), "otp_verifikasi".into(), "QUEUED".into())
    );

    // DB hanya menyimpan HMAC (32 byte), bukan kode; nomor lain dengan kode sama -> hash lain
    let hash: Vec<u8> =
        sqlx::query_scalar("SELECT code_hash FROM otp_requests WHERE phone_e164=$1")
            .bind(PHONE)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(hash.len(), 32);
    assert_ne!(hash, code.as_bytes());
    assert_eq!(hash, services::otp::code_hash(SECRET, PHONE, P, &code));
    assert_ne!(
        hash,
        services::otp::code_hash(SECRET, "+6281234500002", P, &code)
    );
    assert_ne!(
        hash,
        services::otp::code_hash(b"rahasia-lain", PHONE, P, &code)
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn codes_are_random_not_constant(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), None, Some(redis4().await)).await;
    let mut seen = std::collections::HashSet::new();
    for i in 0..12 {
        let phone = format!("+62812345001{i:02}");
        c.otp
            .request(
                &phone,
                "BUYER",
                P,
                &format!("10.0.1.{i}"),
                &format!("dev-r{i}"),
                true,
            )
            .await
            .unwrap();
        seen.insert(sent_code(&pool, &phone).await);
    }
    assert!(seen.len() > 6, "kode harus acak: {seen:?}");
}

/// auth-rbac-isolation-N01: kode salah -> OTP_INVALID dengan sisa percobaan, tanpa efek lain.
#[sqlx::test(migrations = "../../migrations")]
async fn n01_wrong_code_is_invalid_with_attempts_left(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), Some("123456"), Some(redis4().await)).await;
    c.otp
        .request(PHONE, "BUYER", P, "10.0.0.3", "dev-3", true)
        .await
        .unwrap();
    assert_eq!(
        c.otp.verify(PHONE, P, "000000").await,
        Err(OtpError::Invalid { attempts_left: 4 })
    );
    assert_eq!(
        c.otp.verify(PHONE, P, "000001").await,
        Err(OtpError::Invalid { attempts_left: 3 })
    );
    // kode benar masih diterima dan menghabiskan OTP
    assert_eq!(c.otp.verify(PHONE, P, "123456").await, Ok(()));
    assert_eq!(
        c.otp.verify(PHONE, P, "123456").await,
        Err(OtpError::Invalid { attempts_left: 4 }),
        "sekali pakai"
    );
}

/// auth-rbac-isolation-N02: 5 salah -> OTP_LOCKED; kode benar sesudahnya tetap ditolak.
#[sqlx::test(migrations = "../../migrations")]
async fn n02_five_wrong_codes_lock_the_otp(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), Some("123456"), Some(redis4().await)).await;
    c.otp
        .request(PHONE, "BUYER", P, "10.0.0.4", "dev-4", true)
        .await
        .unwrap();
    for left in [4, 3, 2, 1] {
        assert_eq!(
            c.otp.verify(PHONE, P, "999999").await,
            Err(OtpError::Invalid {
                attempts_left: left
            })
        );
    }
    assert_eq!(
        c.otp.verify(PHONE, P, "999999").await,
        Err(OtpError::Locked)
    );
    assert_eq!(
        c.otp.verify(PHONE, P, "123456").await,
        Err(OtpError::Locked),
        "kode benar pun ditolak"
    );
    // minta kode baru membuka lagi (dengan cooldown lewat)
    c.clock.advance(Duration::seconds(61));
    c.otp
        .request(PHONE, "BUYER", P, "10.0.0.4", "dev-4", true)
        .await
        .unwrap();
    assert_eq!(c.otp.verify(PHONE, P, "123456").await, Ok(()));
}

/// auth-rbac-isolation-E01: kode benar pada detik ke-301 -> OTP_INVALID kedaluwarsa.
#[sqlx::test(migrations = "../../migrations")]
async fn e01_code_is_expired_after_300_seconds(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), Some("123456"), Some(redis4().await)).await;
    c.otp
        .request(PHONE, "BUYER", P, "10.0.0.5", "dev-5", true)
        .await
        .unwrap();
    c.clock.advance(Duration::seconds(299));
    assert_eq!(
        c.otp.verify(PHONE, P, "123456").await,
        Ok(()),
        "detik 299 masih berlaku"
    );

    c.clock.advance(Duration::seconds(2)); // OTP lain, kini 301 detik setelah diminta
    c.otp
        .request(PHONE, "BUYER", P, "10.0.0.5", "dev-5", true)
        .await
        .unwrap();
    c.clock.advance(Duration::seconds(301));
    assert_eq!(
        c.otp.verify(PHONE, P, "123456").await,
        Err(OtpError::Expired)
    );
}

/// auth-rbac-isolation-E02: minta lagi < 60 detik -> RATE_LIMITED + Retry-After, OTP baru tidak dibuat.
#[sqlx::test(migrations = "../../migrations")]
async fn e02_resend_within_cooldown_is_limited_and_creates_nothing(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), Some("123456"), Some(redis4().await)).await;
    c.otp
        .request(PHONE, "BUYER", P, "10.0.0.6", "dev-6", true)
        .await
        .unwrap();
    c.clock.advance(Duration::seconds(30));
    match c
        .otp
        .request(PHONE, "BUYER", P, "10.0.0.6", "dev-6", true)
        .await
    {
        Err(OtpError::RateLimited { retry_after_secs }) => {
            assert!((1..=60).contains(&retry_after_secs), "{retry_after_secs}")
        }
        other => panic!("harus RateLimited: {other:?}"),
    }
    assert_eq!(count(&pool, "SELECT count(*) FROM otp_requests").await, 1);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM notification_outbox").await,
        1
    );
    c.clock.advance(Duration::seconds(31)); // total 61 detik
    assert!(c
        .otp
        .request(PHONE, "BUYER", P, "10.0.0.6", "dev-6", true)
        .await
        .is_ok());
    assert_eq!(count(&pool, "SELECT count(*) FROM otp_requests").await, 2);
}

/// Kode baru membatalkan kode lama.
#[sqlx::test(migrations = "../../migrations")]
async fn a_new_request_supersedes_the_previous_code(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), None, Some(redis4().await)).await;
    c.otp
        .request(PHONE, "BUYER", P, "10.0.0.7", "dev-7", true)
        .await
        .unwrap();
    let first = sent_code(&pool, PHONE).await;
    c.clock.advance(Duration::seconds(61));
    c.otp
        .request(PHONE, "BUYER", P, "10.0.0.7", "dev-7", true)
        .await
        .unwrap();
    let second = sent_code(&pool, PHONE).await;
    if first != second {
        assert!(
            c.otp.verify(PHONE, P, &first).await.is_err(),
            "kode lama tidak boleh berlaku"
        );
    }
    assert_eq!(c.otp.verify(PHONE, P, &second).await, Ok(()));
}

/// OTP terikat pada tujuan: kode REGISTER tidak berlaku untuk RESET_PASSWORD.
#[sqlx::test(migrations = "../../migrations")]
async fn code_is_bound_to_its_purpose(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), Some("123456"), Some(redis4().await)).await;
    c.otp
        .request(PHONE, "BUYER", P, "10.0.0.8", "dev-8", true)
        .await
        .unwrap();
    assert!(c
        .otp
        .verify(PHONE, OtpPurpose::ResetPassword, "123456")
        .await
        .is_err());
    assert_eq!(c.otp.verify(PHONE, P, "123456").await, Ok(()));
}

/// auth-rbac-isolation-E09: respons seragam untuk nomor yang ada vs tidak (deliver=false: tidak mengirim WhatsApp).
#[sqlx::test(migrations = "../../migrations")]
async fn e09_uniform_response_without_side_effects_when_not_delivering(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), None, Some(redis4().await)).await;
    let known = c
        .otp
        .request(
            PHONE,
            "BUYER",
            OtpPurpose::ResetPassword,
            "10.0.0.9",
            "dev-9",
            true,
        )
        .await
        .unwrap();
    let unknown = c
        .otp
        .request(
            "+6281234599999",
            "BUYER",
            OtpPurpose::ResetPassword,
            "10.0.0.9",
            "dev-9",
            false,
        )
        .await
        .unwrap();
    assert_eq!(known, unknown);
    // baris bayangan (hash acak, tanpa outbox) menjaga cooldown/percobaan tetap seragam
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM otp_requests WHERE phone_e164 = '+6281234599999'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM notification_outbox WHERE to_address = '+6281234599999'"
        )
        .await,
        0
    );
    // verifikasi untuk nomor tanpa OTP: galat sama seperti kode salah (tidak membocorkan keberadaan)
    assert_eq!(
        c.otp
            .verify("+6281234599999", OtpPurpose::ResetPassword, "123456")
            .await,
        Err(OtpError::Invalid { attempts_left: 4 })
    );
}

/// Batas per jam (5/nomor) dan per IP dari §6.10.
#[sqlx::test(migrations = "../../migrations")]
async fn hourly_phone_limit_applies_after_five_requests(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), Some("123456"), Some(redis4().await)).await;
    for i in 0..5 {
        c.otp
            .request(
                PHONE,
                "BUYER",
                P,
                &format!("10.1.0.{i}"),
                &format!("dev-h{i}"),
                true,
            )
            .await
            .unwrap();
        c.clock.advance(Duration::seconds(61));
    }
    assert!(matches!(
        c.otp
            .request(PHONE, "BUYER", P, "10.1.0.9", "dev-h9", true)
            .await,
        Err(OtpError::RateLimited { .. })
    ));
    assert_eq!(count(&pool, "SELECT count(*) FROM otp_requests").await, 5);
}

#[sqlx::test(migrations = "../../migrations")]
async fn ip_hourly_limit_is_ten_requests(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    let c = ctx(pool.clone(), Some("123456"), Some(redis4().await)).await;
    for i in 0..10 {
        c.otp
            .request(
                &format!("+62812346{i:05}"),
                "BUYER",
                P,
                "10.2.0.1",
                &format!("dev-i{i}"),
                true,
            )
            .await
            .unwrap();
    }
    assert!(matches!(
        c.otp
            .request("+6281234699999", "BUYER", P, "10.2.0.1", "dev-i99", true)
            .await,
        Err(OtpError::RateLimited { .. })
    ));
}

/// Redis mati -> fail-closed: OTP ditolak (FRD §6.10), tidak ada kode dibuat.
#[sqlx::test(migrations = "../../migrations")]
async fn redis_down_fails_closed(pool: PgPool) {
    let c = ctx(
        pool.clone(),
        Some("123456"),
        Some(RedisCache::disconnected()),
    )
    .await;
    assert!(matches!(
        c.otp
            .request(PHONE, "BUYER", P, "10.3.0.1", "dev-x", true)
            .await,
        Err(OtpError::RateLimited { .. })
    ));
    assert_eq!(count(&pool, "SELECT count(*) FROM otp_requests").await, 0);
}

/// Kunci Redis yang dibuat limiter tidak memuat nomor telepon utuh.
#[sqlx::test(migrations = "../../migrations")]
async fn redis_keys_never_contain_the_phone_number(pool: PgPool) {
    let _g = REDIS_LOCK.lock().await;
    keys::init_pepper(b"pepper-uji");
    let redis = redis4().await;
    let c = ctx(pool, Some("123456"), Some(redis.clone())).await;
    c.otp
        .request(PHONE, "BUYER", P, "10.4.0.1", "dev-k", true)
        .await
        .unwrap();
    for (name, _, _) in redis.scan_all().await.unwrap() {
        assert!(!name.contains("81234500001"), "{name}");
    }
}
