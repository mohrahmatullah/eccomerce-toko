//! order-lifecycle-handover 2.1–2.3: kolom turunan, trigger 22 pasangan (UPDATE langsung), bukti permanen
//! (REVOKE DELETE bagi role aplikasi) dan seed setting baru, pada database baru.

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
async fn kolom_turunan_ada_dan_setting_baru_tersemai(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    for (t, c) in [
        ("order_handovers", "view_count"),
        ("order_handovers", "lockout_flagged_at"),
        ("order_handovers", "issued_at"),
        ("orders", "seller_last_gps"),
        ("orders", "seller_arrived_at"),
        ("orders", "delivery_failed_at"),
        ("order_delivery_failures", "failed_at"),
    ] {
        assert!(has_column(&pool, t, c).await, "{t}.{c}");
    }
    for (k, v) in [
        ("delivery_failed_min_wait_min", "15"),
        ("cancel_during_delivery_min_seller_distance_m", "300"),
        ("delivery_failed_contest_hours", "24"),
        ("dispatch_radius_tolerance_m", "100"),
        ("require_handover_photo", "false"),
        ("mask_phone", "true"),
        ("strike_expiry_days", "90"),
    ] {
        let got: String =
            sqlx::query_scalar("SELECT value::text FROM system_settings WHERE key = $1")
                .bind(k)
                .fetch_one(&pool)
                .await
                .unwrap_or_else(|_| panic!("setting {k} tidak ada"));
        assert_eq!(got, v, "{k}");
    }
}

#[sqlx::test(migrations = false)]
async fn update_langsung_pasangan_tak_valid_ditolak_dan_valid_menaikkan_versi(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "COMPLETED")).await.unwrap();
    exec(&pool, &order_sql(2, "PENDING_SELLER")).await.unwrap();
    let id = |n: u32| format!("00000000-0000-0000-0001-{n:012}");
    // T-tidak-ada: COMPLETED -> ACCEPTED, PENDING_SELLER -> OUT_FOR_DELIVERY
    for (n, to) in [(1, "ACCEPTED"), (2, "OUT_FOR_DELIVERY")] {
        let r = exec(
            &pool,
            &format!("UPDATE orders SET status = '{to}' WHERE id = '{}'", id(n)),
        )
        .await;
        assert_eq!(code(r), RAISE_EXCEPTION, "{to}");
    }
    exec(
        &pool,
        &format!(
            "UPDATE orders SET status = 'ACCEPTED' WHERE id = '{}'",
            id(2)
        ),
    )
    .await
    .unwrap();
    let v: i32 = sqlx::query_scalar("SELECT version FROM orders WHERE id = $1::uuid")
        .bind(id(2))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(v, 2);
}

#[sqlx::test(migrations = false)]
async fn bukti_serah_terima_tidak_dapat_dihapus_aplikasi(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "OUT_FOR_DELIVERY"))
        .await
        .unwrap();
    exec(
        &pool,
        "INSERT INTO order_handovers (order_id, pin_hash, pin_encrypted, expires_at) \
         VALUES ('00000000-0000-0000-0001-000000000001', 'h', '\\x00', now() + interval '1 hour')",
    )
    .await
    .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    sqlx::query("SET ROLE daridanke_app")
        .execute(&mut *conn)
        .await
        .unwrap();
    let del = sqlx::query("DELETE FROM order_handovers")
        .execute(&mut *conn)
        .await;
    assert_eq!(code(del.map(|_| ())), "42501", "DELETE bukti harus ditolak");
    let upd = sqlx::query("UPDATE order_handovers SET attempts = 1")
        .execute(&mut *conn)
        .await;
    assert!(upd.is_ok(), "UPDATE percobaan PIN tetap diizinkan");
}
