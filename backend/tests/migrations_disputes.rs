//! disputes-refunds 1.1: kolom turunan, constraint nominal, indeks sengketa aktif unik dan append-only
//! `order_status_history`, pada database baru.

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

const ORDER: &str = "00000000-0000-0000-0001-000000000001";

async fn dispute(pool: &PgPool, n: u32, status: &str, extra: &str) -> Result<(), sqlx::Error> {
    exec(
        pool,
        &format!(
            "INSERT INTO disputes (id, order_id, opened_by, reason, description, requested_amount, status, seller_deadline_at{}) \
             VALUES ('00000000-0000-0000-0002-{n:012}', '{ORDER}', (SELECT buyer_id FROM orders WHERE id = '{ORDER}'), 'DAMAGED', 'Telur pecah 4 butir', 1000, '{status}', now() + interval '1 day'{})",
            if extra.is_empty() { "" } else { ", decision, decision_amount" },
            if extra.is_empty() { String::new() } else { format!(", {extra}") },
        ),
    )
    .await
}

#[sqlx::test(migrations = false)]
async fn kolom_turunan_ada_dan_setting_tersemai(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    for (t, c) in [
        ("disputes", "contest_deadline_at"),
        ("disputes", "return_status"),
        ("disputes", "seller_action"),
        ("disputes", "seller_responded_at"),
        ("disputes", "sla_alerted_at"),
        ("disputes", "false_claim"),
        ("refund_ledger", "buyer_reported_not_received"),
        ("refund_ledger", "buyer_report_note"),
        ("refund_ledger", "claimed_paid_at"),
        ("refund_ledger", "due_flagged_at"),
        ("dispute_messages", "to_role"),
        ("orders", "delivery_failed_final_at"),
    ] {
        assert!(has_column(&pool, t, c).await, "{t}.{c}");
    }
}

#[sqlx::test(migrations = false)]
async fn constraint_nominal_dan_satu_sengketa_aktif(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "DISPUTED")).await.unwrap();
    // PARTIAL tanpa nominal ditolak; refund dengan nominal 0 ditolak
    assert!(
        dispute(&pool, 1, "RESOLVED_REFUND", "'REFUND_PARTIAL', NULL")
            .await
            .is_err()
    );
    assert!(dispute(&pool, 1, "RESOLVED_REFUND", "'REFUND_FULL', 0")
        .await
        .is_err());
    assert!(
        dispute(&pool, 1, "RESOLVED_REFUND", "'REFUND_PARTIAL', 9000")
            .await
            .is_ok()
    );
    // REJECT tanpa nominal sah
    assert!(
        dispute(&pool, 2, "RESOLVED_REJECTED", "'REJECT_COMPLAINT', NULL")
            .await
            .is_ok()
    );
    // satu sengketa aktif per order
    assert!(dispute(&pool, 3, "OPEN", "").await.is_ok());
    assert!(dispute(&pool, 4, "SELLER_RESPONDED", "").await.is_err());
    // status retur dibatasi
    let r = exec(&pool, "UPDATE disputes SET return_status = 'LAIN' WHERE id = '00000000-0000-0000-0002-000000000003'").await;
    assert!(r.is_err());
}

#[sqlx::test(migrations = false)]
async fn ledger_satu_per_sengketa_dan_nominal_positif(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "DISPUTED")).await.unwrap();
    dispute(&pool, 1, "RESOLVED_REFUND", "'REFUND_FULL', 30000")
        .await
        .unwrap();
    let ins = |amount: i64| {
        format!(
            "INSERT INTO refund_ledger (id, dispute_id, order_id, buyer_id, store_id, amount, due_at) \
             SELECT gen_random_uuid(), '00000000-0000-0000-0002-000000000001', o.id, o.buyer_id, o.store_id, {amount}, now() + interval '48 hours' FROM orders o WHERE o.id = '{ORDER}'"
        )
    };
    assert!(exec(&pool, &ins(0)).await.is_err());
    assert!(exec(&pool, &ins(30000)).await.is_ok());
    assert!(exec(&pool, &ins(30000)).await.is_err(), "dispute_id unik");
    let st: String = sqlx::query_scalar("SELECT status::text FROM refund_ledger")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(st, "PENDING");
}
