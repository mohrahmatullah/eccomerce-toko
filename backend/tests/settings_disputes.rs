//! disputes-refunds 1.2: setting sengketa tersemai dengan nilai default dan rentang yang benar.

use domain::settings_schema::validate;
use serde_json::json;
use sqlx::migrate::Migrator;
use sqlx::PgPool;

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

#[sqlx::test(migrations = false)]
async fn default_sengketa_tersemai(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    for (k, v) in [
        ("complaint_window_hours", "24"),
        ("dispute_seller_response_hours", "24"),
        ("dispute_admin_sla_hours", "72"),
        ("refund_settlement_hours", "48"),
        ("delivery_failed_contest_hours", "24"),
        ("dispute_buyer_message_limit", "10"),
    ] {
        let got: String =
            sqlx::query_scalar("SELECT value::text FROM system_settings WHERE key = $1")
                .bind(k)
                .fetch_one(&pool)
                .await
                .unwrap_or_else(|_| panic!("{k} tidak ada"));
        assert_eq!(got, v, "{k}");
    }
}

#[test]
fn rentang_sengketa_mengikuti_frd() {
    for (k, lo, hi) in [
        ("complaint_window_hours", 6, 72),
        ("dispute_seller_response_hours", 6, 72),
        ("dispute_admin_sla_hours", 24, 168),
        ("refund_settlement_hours", 12, 120),
        ("dispute_buyer_message_limit", 1, 50),
    ] {
        assert!(validate(k, &json!(lo)).is_ok(), "{k} {lo}");
        assert!(validate(k, &json!(hi)).is_ok(), "{k} {hi}");
        assert!(validate(k, &json!(lo - 1)).is_err(), "{k} {}", lo - 1);
        assert!(validate(k, &json!(hi + 1)).is_err(), "{k} {}", hi + 1);
        assert!(validate(k, &json!("1")).is_err(), "{k} string");
    }
}
