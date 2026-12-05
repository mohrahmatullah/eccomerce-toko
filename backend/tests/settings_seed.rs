//! store-onboarding-kyc 1.2: seed tiga setting turunan toko (`[DERIVED]`, FRD §4.0).

use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn seed_setting_toko_ada_dengan_nilai_dan_deskripsi(pool: PgPool) {
    for (key, want) in [
        ("store_location_change_cooldown_days", json!(30)),
        ("seller_offline_after_min", json!(120)),
        ("auto_close_after_missed_orders", json!(2)),
    ] {
        let (value, desc): (serde_json::Value, Option<String>) =
            sqlx::query_as("SELECT value, description FROM system_settings WHERE key = $1")
                .bind(key)
                .fetch_one(&pool)
                .await
                .unwrap_or_else(|_| panic!("key {key} harus ada"));
        assert_eq!(value, want, "nilai default {key}");
        assert!(desc.is_some_and(|d| !d.is_empty()), "{key} butuh deskripsi");
    }
    // Seed bukan perubahan oleh admin: tanpa riwayat.
    let h: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM system_settings_history WHERE key IN \
         ('store_location_change_cooldown_days','seller_offline_after_min','auto_close_after_missed_orders')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(h, 0);
}
