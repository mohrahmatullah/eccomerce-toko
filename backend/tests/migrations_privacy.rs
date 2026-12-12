//! buyer-profile-reviews-privacy 1.1: `consent_log`, `user_exports`, `stores.closed_at`, kolom moderasi ulasan
//! dan setting kebijakan tersemai, pada database baru.

mod common;

use common::*;
use sqlx::migrate::Migrator;
use sqlx::PgPool;

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

async fn has_column(pool: &PgPool, table: &str, col: &str) -> bool {
    sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM information_schema.columns WHERE table_schema = 'public' AND table_name = $1 AND column_name = $2",
    )
    .bind(table)
    .bind(col)
    .fetch_one(pool)
    .await
    .unwrap()
        == 1
}

#[sqlx::test(migrations = false)]
async fn tables_columns_and_settings_exist(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    for (t, c) in [
        ("consent_log", "version"),
        ("consent_log", "accepted_at"),
        ("user_exports", "object_key"),
        ("user_exports", "expires_at"),
        ("stores", "closed_at"),
        ("reviews", "hidden_at"),
        ("reviews", "hidden_reason"),
    ] {
        assert!(has_column(&pool, t, c).await, "{t}.{c}");
    }
    let want = [
        ("tos_version", serde_json::json!("1")),
        ("privacy_version", serde_json::json!("1")),
        ("export_cooldown_hours", serde_json::json!(24)),
        ("export_file_ttl_hours", serde_json::json!(24)),
        ("retention_dispute_evidence_months", serde_json::json!(24)),
        ("retention_kyc_months", serde_json::json!(24)),
        ("retention_audit_years", serde_json::json!(5)),
        ("dpo_contact", serde_json::json!("")),
    ];
    for (k, v) in want {
        let got: serde_json::Value =
            sqlx::query_scalar("SELECT value FROM system_settings WHERE key = $1")
                .bind(k)
                .fetch_one(&pool)
                .await
                .unwrap_or_else(|_| panic!("setting {k} harus ada"));
        assert_eq!(got, v, "{k}");
    }
}

#[sqlx::test(migrations = false)]
async fn constraints_hold(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    // jenis konsen dibatasi
    let r = exec(
        &pool,
        &format!(
            "INSERT INTO consent_log (user_id, kind, version) VALUES ('{BUYER}', 'LAIN', '1')"
        ),
    )
    .await;
    assert_eq!(code(r), CHECK_VIOLATION);
    exec(
        &pool,
        &format!("INSERT INTO consent_log (user_id, kind, version) VALUES ('{BUYER}', 'TOS', '1')"),
    )
    .await
    .unwrap();
    // ekspor READY wajib punya kunci objek dan kedaluwarsa
    let r = exec(&pool, &format!("INSERT INTO user_exports (id, user_id, status) VALUES (gen_random_uuid(), '{BUYER}', 'READY')")).await;
    assert_eq!(code(r), CHECK_VIOLATION);
    exec(
        &pool,
        &format!("INSERT INTO user_exports (id, user_id) VALUES (gen_random_uuid(), '{BUYER}')"),
    )
    .await
    .unwrap();
    // ulasan: satu per order, rating 1-5
    exec(&pool, &order_sql(1, "COMPLETED")).await.unwrap();
    let ins = |rating: i32| {
        format!(
        "INSERT INTO reviews (id, order_id, buyer_id, store_id, rating) VALUES (gen_random_uuid(), '{}', '{BUYER}', '{STORE}', {rating})",
        order_id(1)
    )
    };
    assert_eq!(code(exec(&pool, &ins(6)).await), CHECK_VIOLATION);
    exec(&pool, &ins(5)).await.unwrap();
    assert_eq!(code(exec(&pool, &ins(4)).await), UNIQUE_VIOLATION);
}
