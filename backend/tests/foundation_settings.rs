//! Change platform-foundation, tugas 2.1: validasi rentang dan riwayat `system_settings`
//! (skenario C04 dan N03). Aturan rentang: `design.md` (katalog setting Gate 0).

mod common;

use common::exec;
use db::settings::{get_setting, update_setting, SettingsError};
use domain::settings_schema::{self, validate};
use serde_json::{json, Value};
use sqlx::migrate::Migrator;
use sqlx::PgPool;

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");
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

async fn history_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM system_settings_history")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Skema harus mencakup tepat 45 key yang disemai, dan setiap nilai seed lolos validasinya.
#[sqlx::test(migrations = false)]
async fn schema_covers_exactly_the_seeded_keys_and_accepts_defaults(pool: PgPool) {
    setup(&pool).await;
    let rows: Vec<(String, Value)> =
        sqlx::query_as("SELECT key, value FROM system_settings ORDER BY key")
            .fetch_all(&pool)
            .await
            .unwrap();
    let mut seeded: Vec<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
    let mut schema: Vec<&str> = settings_schema::KEYS.to_vec();
    seeded.sort_unstable();
    schema.sort_unstable();
    assert_eq!(seeded, schema, "registri skema harus sama dengan seed");
    for (k, v) in &rows {
        assert_eq!(validate(k, v), Ok(()), "nilai default {k} = {v} harus sah");
    }
}

#[test]
fn range_boundaries_are_inclusive() {
    assert_eq!(validate("radius_global_max_m", &json!(2000)), Ok(()));
    assert_eq!(validate("radius_global_max_m", &json!(25000)), Ok(()));
    assert!(validate("radius_global_max_m", &json!(1999)).is_err());
    assert!(validate("radius_global_max_m", &json!(25001)).is_err());
    assert!(validate("radius_global_max_m", &json!(30000)).is_err());
    assert_eq!(validate("platform_fee_percent", &json!(30)), Ok(()));
    assert!(validate("platform_fee_percent", &json!(31)).is_err());
    assert!(validate("platform_fee_percent", &json!(-1)).is_err());
    assert_eq!(validate("buyer_free_cancel_window_sec", &json!(0)), Ok(()));
}

#[test]
fn types_are_strict() {
    // uang/angka selalu bilangan bulat JSON, bukan float atau string
    assert!(validate("cod_max_amount_new_buyer", &json!(150000.5)).is_err());
    assert!(validate("cod_max_amount_new_buyer", &json!("150000")).is_err());
    assert!(validate("cod_max_amount_new_buyer", &json!(-1)).is_err());
    assert_eq!(validate("cod_max_amount_new_buyer", &json!(0)), Ok(()));
    assert!(validate("maintenance_mode", &json!("true")).is_err());
    assert_eq!(validate("maintenance_mode", &json!(true)), Ok(()));
    assert_eq!(validate("mock_gps_policy", &json!("WARN")), Ok(()));
    assert!(validate("mock_gps_policy", &json!("OFF")).is_err());
    assert!(validate("integrity_mode", &json!("real")).is_err());
    assert_eq!(validate("min_app_version.buyer", &json!("1.2.3")), Ok(()));
    for bad in ["1.0", "v1.0.0", "1.0.0.0", "", "a.b.c"] {
        assert!(
            validate("min_app_version.buyer", &json!(bad)).is_err(),
            "semver {bad:?}"
        );
    }
    assert_eq!(
        validate("buyer_radius_options_m", &json!([1000, 3000])),
        Ok(())
    );
    assert!(validate("buyer_radius_options_m", &json!([])).is_err());
    assert!(validate("buyer_radius_options_m", &json!([1000, "3000"])).is_err());
    assert!(validate("buyer_radius_options_m", &json!([0])).is_err());
    assert!(validate("tidak_ada", &json!(1)).is_err());
}

/// platform-foundation-C04: perubahan dalam rentang tersimpan dengan satu baris riwayat.
#[sqlx::test(migrations = false)]
async fn c04_in_range_update_is_stored_with_history(pool: PgPool) {
    let admin = setup(&pool).await;
    assert_eq!(history_count(&pool).await, 0);

    update_setting(&pool, "radius_global_max_m", json!(8000), admin)
        .await
        .unwrap();

    assert_eq!(
        get_setting(&pool, "radius_global_max_m").await.unwrap(),
        json!(8000)
    );
    let (old, new, by): (Value, Value, uuid::Uuid) =
        sqlx::query_as("SELECT old_value, new_value, changed_by FROM system_settings_history WHERE key = 'radius_global_max_m'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((old, new, by), (json!(10000), json!(8000), admin));
    let updated_by: uuid::Uuid = sqlx::query_scalar(
        "SELECT updated_by FROM system_settings WHERE key = 'radius_global_max_m'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(updated_by, admin);

    // nilai sama = tidak ada perubahan, tidak ada riwayat baru
    update_setting(&pool, "radius_global_max_m", json!(8000), admin)
        .await
        .unwrap();
    assert_eq!(history_count(&pool).await, 1);
}

/// platform-foundation-N03: di luar rentang ditolak; nilai dan riwayat tidak berubah.
#[sqlx::test(migrations = false)]
async fn n03_out_of_range_update_is_rejected_and_changes_nothing(pool: PgPool) {
    let admin = setup(&pool).await;
    let err = update_setting(&pool, "radius_global_max_m", json!(30000), admin)
        .await
        .unwrap_err();
    assert!(matches!(err, SettingsError::Validation(_)));
    assert_eq!(err.code(), "VALIDATION_ERROR");
    assert_eq!(err.to_string(), "Nilai di luar rentang yang diizinkan.");
    assert_eq!(
        get_setting(&pool, "radius_global_max_m").await.unwrap(),
        json!(10000)
    );
    assert_eq!(history_count(&pool).await, 0);
}

#[sqlx::test(migrations = false)]
async fn unknown_key_and_unknown_admin_are_refused(pool: PgPool) {
    let admin = setup(&pool).await;
    let err = update_setting(&pool, "tidak_ada", json!(1), admin)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "NOT_FOUND");
    assert_eq!(history_count(&pool).await, 0);
    // pengubah harus user yang ada (FK) dan tidak meninggalkan setengah perubahan
    let ghost = "00000000-0000-0000-0000-00000000ffff".parse().unwrap();
    assert!(
        update_setting(&pool, "radius_global_max_m", json!(8000), ghost)
            .await
            .is_err()
    );
    assert_eq!(
        get_setting(&pool, "radius_global_max_m").await.unwrap(),
        json!(10000),
        "transaksi dibatalkan"
    );
    assert_eq!(history_count(&pool).await, 0);
}
