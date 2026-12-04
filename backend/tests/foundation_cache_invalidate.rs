//! Change platform-foundation, tugas 2.3: invalidasi cache setting lewat `ch:settings` dan
//! fallback ke DB saat Redis tidak ada (skenario C09 tingkat layanan dan E07 bagian baca).

mod common;

use cache::keys::{self, CH_SETTINGS};
use cache::pubsub;
use cache::redis::RedisCache;
use common::{exec, redis_url};
use serde_json::json;
use services::settings::SettingsService;
use sqlx::migrate::Migrator;
use sqlx::PgPool;
use std::time::{Duration, Instant};

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// Redis (database 2 dan saluran Pub/Sub) dipakai bersama; tes yang menyentuhnya berjalan bergantian.
static REDIS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const ADMIN: &str = "00000000-0000-0000-0000-0000000000ad";

async fn setup(pool: &PgPool) -> uuid::Uuid {
    MIGRATOR.run(pool).await.unwrap();
    exec(
        pool,
        &format!(
            "INSERT INTO users (id, role, admin_role, email, password_hash, full_name) \
             VALUES ('{ADMIN}', 'ADMIN', 'SUPER_ADMIN', 'ops@example.test', 'h', 'Ops')"
        ),
    )
    .await
    .unwrap();
    ADMIN.parse().unwrap()
}

async fn redis() -> RedisCache {
    let r = RedisCache::connect(&redis_url(2))
        .await
        .expect("Redis harus berjalan (docker compose up)");
    r.flush_db().await.unwrap();
    r
}

/// Membaca mengisi cache `cfg:{key}` dengan TTL ~60 detik (jitter +-10%).
#[sqlx::test(migrations = false)]
async fn read_populates_cache_with_ttl(pool: PgPool) {
    let _guard = REDIS_LOCK.lock().await;
    setup(&pool).await;
    let redis = redis().await;
    let svc = SettingsService::new(pool, Some(redis.clone()));

    let started = std::time::Instant::now();
    assert_eq!(svc.get("radius_global_max_m").await.unwrap(), json!(10000));
    let cached = redis.get(&keys::cfg("radius_global_max_m")).await.unwrap();
    assert_eq!(
        cached.as_deref(),
        Some("10000"),
        "nilai ada di cache setelah miss"
    );
    let entries = redis.scan_all().await.unwrap();
    let (_, pttl, _) = entries
        .iter()
        .find(|(n, _, _)| n == "cfg:radius_global_max_m")
        .expect("kunci cfg");
    // TTL awal 60 dtk +-10% (jitter); PTTL yang terbaca sudah berkurang sebesar waktu yang berlalu
    // sejak penulisan, sehingga batas bawah memperhitungkannya (mesin sibuk membuat tes ini flaky).
    let elapsed_ms = i64::try_from(started.elapsed().as_millis()).unwrap();
    assert!(
        (54_000 - elapsed_ms..=66_000).contains(pttl),
        "PTTL {pttl} ms harus 60 dtk +-10% (berlalu {elapsed_ms} ms)"
    );
}

/// platform-foundation-C09 (tingkat layanan): perubahan terlihat segera, cache dihapus, `ch:settings` dipublikasi.
#[sqlx::test(migrations = false)]
async fn c09_update_invalidates_cache_and_publishes(pool: PgPool) {
    let _guard = REDIS_LOCK.lock().await;
    let admin = setup(&pool).await;
    let redis = redis().await;
    let svc = SettingsService::new(pool, Some(redis.clone()));

    // cache terisi nilai lama
    assert_eq!(svc.get("radius_global_max_m").await.unwrap(), json!(10000));
    assert!(redis
        .get(&keys::cfg("radius_global_max_m"))
        .await
        .unwrap()
        .is_some());

    // langganan sebelum ada perubahan
    let mut rx = pubsub::subscribe(redis.client(), CH_SETTINGS)
        .await
        .unwrap();

    let started = Instant::now();
    svc.update("radius_global_max_m", json!(8000), admin)
        .await
        .unwrap();

    assert!(
        redis
            .get(&keys::cfg("radius_global_max_m"))
            .await
            .unwrap()
            .is_none(),
        "cfg:* dihapus"
    );
    assert_eq!(
        svc.get("radius_global_max_m").await.unwrap(),
        json!(8000),
        "pembaca langsung melihat nilai baru"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "nilai baru terlihat <= 1 detik"
    );

    let msg = tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("pesan ch:settings")
        .expect("saluran terbuka");
    assert_eq!(msg, "radius_global_max_m");
    assert_eq!(
        redis
            .get(&keys::cfg("radius_global_max_m"))
            .await
            .unwrap()
            .as_deref(),
        Some("8000"),
        "diisi ulang dengan nilai baru"
    );
}

/// Perubahan yang ditolak validasi tidak menyentuh cache dan tidak mempublikasikan apa pun.
#[sqlx::test(migrations = false)]
async fn rejected_update_leaves_cache_untouched_and_publishes_nothing(pool: PgPool) {
    let _guard = REDIS_LOCK.lock().await;
    let admin = setup(&pool).await;
    let redis = redis().await;
    let svc = SettingsService::new(pool, Some(redis.clone()));
    svc.get("radius_global_max_m").await.unwrap();
    let mut rx = pubsub::subscribe(redis.client(), CH_SETTINGS)
        .await
        .unwrap();

    let err = svc
        .update("radius_global_max_m", json!(30000), admin)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "VALIDATION_ERROR");
    assert_eq!(
        redis
            .get(&keys::cfg("radius_global_max_m"))
            .await
            .unwrap()
            .as_deref(),
        Some("10000")
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(300), rx.recv())
            .await
            .is_err(),
        "tidak ada pesan"
    );
}

/// platform-foundation-E07 (bagian baca): tanpa Redis, setting tetap terbaca dan dapat diubah via DB.
#[sqlx::test(migrations = false)]
async fn e07_without_redis_reads_and_writes_fall_back_to_the_database(pool: PgPool) {
    let admin = setup(&pool).await;
    let svc = SettingsService::new(pool, None);

    assert_eq!(svc.get("radius_global_max_m").await.unwrap(), json!(10000));
    svc.update("radius_global_max_m", json!(9000), admin)
        .await
        .unwrap();
    assert_eq!(svc.get("radius_global_max_m").await.unwrap(), json!(9000));
    assert_eq!(svc.get("tidak_ada").await.unwrap_err().code(), "NOT_FOUND");
}

/// Redis yang tadinya ada lalu tidak terjangkau tidak boleh mematahkan pembacaan.
#[sqlx::test(migrations = false)]
async fn unreachable_redis_degrades_to_the_database(pool: PgPool) {
    let admin = setup(&pool).await;
    let svc = SettingsService::new(pool, Some(RedisCache::disconnected()));
    assert_eq!(svc.get("radius_global_max_m").await.unwrap(), json!(10000));
    svc.update("radius_global_max_m", json!(7000), admin)
        .await
        .expect("tulis DB tetap berhasil");
    assert_eq!(svc.get("radius_global_max_m").await.unwrap(), json!(7000));
}
