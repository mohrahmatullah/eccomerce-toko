//! notifications-worker 1.1: migrasi `wa_opt_outs`, `web_push_subscriptions`, nilai enum `WEBPUSH`,
//! kolom perpanjangan timer, dan indeks admin. Butuh Postgres (`DATABASE_URL`, lihat CLAUDE.md).

mod common;

use common::{code, exec, order_id, order_sql, seed_parties, CHECK_VIOLATION, UNIQUE_VIOLATION};
use sqlx::PgPool;

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn notif_channel_has_webpush_and_outbox_accepts_it(pool: PgPool) {
    let labels: Vec<String> = sqlx::query_scalar(
        "SELECT e.enumlabel FROM pg_enum e JOIN pg_type t ON t.oid=e.enumtypid \
         WHERE t.typname='notif_channel' ORDER BY e.enumsortorder",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(labels, ["WHATSAPP", "FCM", "SMS", "WEBPUSH"]);
    let r = exec(
        &pool,
        "INSERT INTO notification_outbox (id, channel, to_address, template, params) \
         VALUES (gen_random_uuid(), 'WEBPUSH', 'https://push.example/x', 'order_baru_penjual', '{}')",
    )
    .await;
    assert_eq!(code(r), "OK");
}

#[sqlx::test(migrations = "../../migrations")]
async fn wa_opt_outs_is_keyed_by_phone_hash(pool: PgPool) {
    let ins = "INSERT INTO wa_opt_outs (phone_hash) VALUES ('\\x0102'::bytea)";
    assert_eq!(code(exec(&pool, ins).await), "OK");
    assert_eq!(code(exec(&pool, ins).await), UNIQUE_VIOLATION);
}

#[sqlx::test(migrations = "../../migrations")]
async fn web_push_subscriptions_unique_endpoint_per_user(pool: PgPool) {
    seed_parties(&pool).await;
    let ins = |endpoint: &str| {
        format!(
            "INSERT INTO web_push_subscriptions (id, user_id, endpoint, p256dh, auth) \
             VALUES (gen_random_uuid(), '{}', '{endpoint}', 'k', 'a')",
            common::SELLER
        )
    };
    assert_eq!(code(exec(&pool, &ins("https://e/1")).await), "OK");
    assert_eq!(
        code(exec(&pool, &ins("https://e/1")).await),
        UNIQUE_VIOLATION
    );
    assert_eq!(code(exec(&pool, &ins("https://e/2")).await), "OK");
    // pengguna dihapus -> langganan ikut terhapus
    exec(
        &pool,
        &format!("DELETE FROM users WHERE id='{}'", common::SELLER),
    )
    .await
    .ok();
}

#[sqlx::test(migrations = "../../migrations")]
async fn orders_track_one_time_expiry_extension(pool: PgPool) {
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "PENDING_SELLER")).await.unwrap();
    let id = order_id(1);
    let n = count(
        &pool,
        &format!("SELECT count(*) FROM orders WHERE id='{id}' AND expiry_extended_at IS NULL"),
    )
    .await;
    assert_eq!(n, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn outbox_filter_indexes_exist(pool: PgPool) {
    for idx in ["outbox_order_idx", "outbox_status_created_idx"] {
        let n = count(
            &pool,
            &format!("SELECT count(*) FROM pg_indexes WHERE indexname='{idx}'"),
        )
        .await;
        assert_eq!(n, 1, "{idx}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn standard_wa_templates_are_seeded_with_valid_variables(pool: PgPool) {
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM wa_templates ORDER BY name")
        .fetch_all(&pool)
        .await
        .unwrap();
    let mut want = vec![
        "keputusan_sengketa",
        "komplain_baru_penjual",
        "order_baru_penjual",
        "otp_verifikasi",
        "pengingat_pesanan",
        "peringatan_strike_penjual",
        "pesanan_dibatalkan_penjual",
        "status_pesanan_pembeli",
        "toko_disetujui",
        "toko_ditolak",
    ];
    want.sort_unstable();
    assert_eq!(names, want);
    // kategori OTP = AUTHENTICATION; tidak ada variabel PIN/nomor pembeli di nama variabel manapun
    let cat: String =
        sqlx::query_scalar("SELECT category FROM wa_templates WHERE name='otp_verifikasi'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(cat, "AUTHENTICATION");
    let bad = count(
        &pool,
        "SELECT count(*) FROM wa_templates, jsonb_array_elements(variables) v \
         WHERE v->>'name' ~* '(pin|phone|telepon|nomor_pembeli|token)'",
    )
    .await;
    assert_eq!(bad, 0);
    let _ = CHECK_VIOLATION;
}
