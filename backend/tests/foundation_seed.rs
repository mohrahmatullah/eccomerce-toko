//! Change platform-foundation, tugas 1.7: seed `9000_seed` (skenario C03).
//! Sumber nilai: `design.md` (katalog setting Gate 0) = FRD §4.0 + 7 key `[DERIVED]`.

use serde_json::{json, Value};
use sqlx::migrate::Migrator;
use sqlx::PgPool;

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

fn expected_settings() -> Vec<(&'static str, Value)> {
    vec![
        ("radius_global_min_m", json!(500)),
        ("radius_global_max_m", json!(10000)),
        ("buyer_radius_options_m", json!([1000, 3000, 5000, 10000])),
        ("seller_response_timeout_sec", json!(600)),
        ("dispatch_deadline_min", json!(90)),
        ("out_for_delivery_max_min", json!(180)),
        ("buyer_free_cancel_window_sec", json!(300)),
        ("complaint_window_hours", json!(24)),
        ("dispute_seller_response_hours", json!(24)),
        ("dispute_admin_sla_hours", json!(72)),
        ("refund_settlement_hours", json!(48)),
        ("handover_max_distance_m", json!(150)),
        ("address_gps_mismatch_m", json!(500)),
        ("cod_max_amount_new_buyer", json!(150000)),
        ("cod_max_amount_trusted", json!(1000000)),
        ("max_active_orders_per_buyer", json!(3)),
        ("max_orders_per_buyer_per_day", json!(10)),
        ("strike_threshold_cod_ban", json!(3)),
        ("strike_threshold_suspend", json!(5)),
        ("otp_ttl_sec", json!(300)),
        ("otp_max_attempts", json!(5)),
        ("otp_resend_cooldown_sec", json!(60)),
        ("maintenance_mode", json!(false)),
        ("min_app_version.buyer", json!("1.0.0")),
        ("min_app_version.seller", json!("1.0.0")),
        ("mock_gps_policy", json!("BLOCK")),
        ("platform_fee_percent", json!(0)),
        // [DERIVED]
        ("integrity_mode", json!("REAL")),
        ("delivery_failed_contest_hours", json!(24)),
        ("cancel_during_delivery_min_seller_distance_m", json!(300)),
        ("seller_address_visible_days", json!(7)),
        ("seller_offline_after_min", json!(120)),
        ("auto_close_after_missed_orders", json!(2)),
        ("delivery_failed_min_wait_min", json!(15)),
        // auth-rbac-isolation 2.2 (migrasi 0010) [DERIVED]
        ("login_max_failures", json!(5)),
        ("login_fail_window_sec", json!(900)),
        ("login_lock_base_sec", json!(900)),
        ("login_lock_max_sec", json!(86400)),
        // auth-rbac-isolation 2.8 (migrasi 0012) [DERIVED]
        ("device_max_buyer_accounts", json!(3)),
        // auth-rbac-isolation 3.1-3.2 (migrasi 0013) [DERIVED]
        ("admin_session_ttl_hours", json!(8)),
        ("admin_reauth_window_sec", json!(300)),
        ("admin_mfa_token_ttl_sec", json!(300)),
        // notifications-worker (migrasi 0016) [DERIVED]
        ("seller_notify_extension_sec", json!(300)),
        ("seller_notify_last_seen_sec", json!(60)),
        ("strike_seller_auto_cancel_days", json!(30)),
        // media-upload-pipeline (migrasi 0017) [DERIVED]
        ("media_presign_ttl_sec", json!(300)),
        ("media_signed_url_ttl_sec", json!(60)),
        ("store_location_change_cooldown_days", json!(30)),
        // gps-integrity (migrasi 0018) [DERIVED]
        ("gps_risk_challenge_min", json!(30)),
        ("gps_risk_block_min", json!(70)),
        // catalog-products (migrasi 0023) [VERIFY frd-review A6]
        ("prohibited_keywords", json!([])),
        // discovery-radius (migrasi 0024)
        ("allow_non_id", json!(false)),
        ("cod_max_amount_regular", json!(500000)),
        ("order_max_lines", json!(30)),
        // order-lifecycle-handover (migrasi 0026) [DERIVED]
        ("dispatch_radius_tolerance_m", json!(100)),
        ("require_handover_photo", json!(false)),
        ("mask_phone", json!(true)),
        ("strike_expiry_days", json!(90)),
        // buyer-profile-reviews-privacy (migrasi 0030) [DERIVED]/[VERIFY]
        ("tos_version", json!("1")),
        ("privacy_version", json!("1")),
        ("export_cooldown_hours", json!(24)),
        ("export_file_ttl_hours", json!(24)),
        ("retention_dispute_evidence_months", json!(24)),
        ("retention_kyc_months", json!(24)),
        ("retention_audit_years", json!(5)),
        ("dpo_contact", json!("")),
        // disputes-refunds (migrasi 0027) [DERIVED]
        ("dispute_buyer_message_limit", json!(10)),
        // fraud-reputation (migrasi 0028) [DERIVED]/[VERIFY]
        ("strike_threshold_blacklist", json!(7)),
        ("cod_ban_days", json!(7)),
        ("strike_window_days", json!(30)),
        ("buyer_suspend_days", json!(14)),
        ("seller_demote_ratio_pct", json!(30)),
        ("seller_demote_min_orders", json!(10)),
        ("seller_demote_window_days", json!(14)),
        ("seller_strike_warn_threshold", json!(3)),
        ("seller_strike_suspend_threshold", json!(5)),
        ("regular_min_orders", json!(5)),
        ("trusted_min_orders", json!(20)),
        ("trusted_min_avg_rating_x10", json!(45)),
        ("pattern_cancel_per_device_24h", json!(5)),
        ("pattern_accounts_per_device", json!(3)),
        ("pattern_repeat_store_cancel", json!(3)),
        ("mock_gps_strike_incidents", json!(3)),
        // hardening-release (migrasi 0032) [DERIVED]
        ("auth_min_iat", json!(0)),
        // mobile-maps (migrasi 0033) [DERIVED]
        ("store_map_precision_m", json!(100)),
    ]
}

/// platform-foundation-C03: seed lengkap, 7 kategori, tanpa akun admin.
#[sqlx::test(migrations = false)]
async fn c03_seed_is_complete(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();

    let want = expected_settings();
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM system_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        total as usize,
        want.len(),
        "jumlah key setting harus tepat {}",
        want.len()
    );
    for (key, value) in &want {
        let got: Value = sqlx::query_scalar("SELECT value FROM system_settings WHERE key = $1")
            .bind(key)
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|_| panic!("key {key} harus ada"));
        assert_eq!(&got, value, "nilai default {key}");
    }
    let undocumented: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM system_settings WHERE description IS NULL OR description = ''",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(undocumented, 0, "setiap key punya deskripsi");

    let cats: Vec<String> =
        sqlx::query_scalar("SELECT name FROM categories ORDER BY sort_order, name")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        cats,
        [
            "Sayur & Buah",
            "Makanan & Minuman",
            "Sembako",
            "Kebutuhan Rumah",
            "Daging & Ikan",
            "Jajanan",
            "Lainnya"
        ]
    );
    let bad: i64 = sqlx::query_scalar("SELECT count(*) FROM categories WHERE NOT is_active OR is_prohibited OR parent_id IS NOT NULL")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(bad, 0);

    let admins: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE role = 'ADMIN'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(admins, 0, "tidak ada akun ADMIN dari seed");
    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(users, 0);
    let history: i64 = sqlx::query_scalar("SELECT count(*) FROM system_settings_history")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(history, 0, "seed bukan perubahan oleh admin");
}
