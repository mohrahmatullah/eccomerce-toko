//! Change platform-foundation, tugas 1.4: tabel order dan trigger `enforce_order_transition`
//! (skenario C02 dan N01). Sumber daftar 22 pasangan: `design.md` (Gate 0) = FRD §5.2.

mod common;

use common::*;
use sqlx::migrate::Migrator;
use sqlx::PgPool;

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// Urutan enum `order_status` (FRD §5.2).
const STATUSES: [&str; 13] = [
    "PENDING_SELLER",
    "ACCEPTED",
    "PREPARING",
    "OUT_FOR_DELIVERY",
    "DELIVERED_PAID",
    "COMPLETED",
    "REJECTED_BY_SELLER",
    "CANCELLED_BY_BUYER",
    "CANCELLED_BY_SELLER",
    "AUTO_CANCELLED",
    "DELIVERY_FAILED",
    "DISPUTED",
    "REFUNDED",
];

/// 22 pasangan sah, satu tabel sumber untuk C02 dan N01.
const VALID: [(&str, &str); 22] = [
    ("PENDING_SELLER", "ACCEPTED"),
    ("PENDING_SELLER", "REJECTED_BY_SELLER"),
    ("PENDING_SELLER", "CANCELLED_BY_BUYER"),
    ("PENDING_SELLER", "AUTO_CANCELLED"),
    ("ACCEPTED", "PREPARING"),
    ("ACCEPTED", "CANCELLED_BY_BUYER"),
    ("ACCEPTED", "CANCELLED_BY_SELLER"),
    ("ACCEPTED", "AUTO_CANCELLED"),
    ("PREPARING", "OUT_FOR_DELIVERY"),
    ("PREPARING", "CANCELLED_BY_BUYER"),
    ("PREPARING", "CANCELLED_BY_SELLER"),
    ("PREPARING", "AUTO_CANCELLED"),
    ("OUT_FOR_DELIVERY", "DELIVERED_PAID"),
    ("OUT_FOR_DELIVERY", "DELIVERY_FAILED"),
    ("OUT_FOR_DELIVERY", "CANCELLED_BY_BUYER"),
    ("OUT_FOR_DELIVERY", "DISPUTED"),
    ("DELIVERED_PAID", "COMPLETED"),
    ("DELIVERED_PAID", "DISPUTED"),
    ("DISPUTED", "REFUNDED"),
    ("DISPUTED", "COMPLETED"),
    ("DISPUTED", "DELIVERY_FAILED"),
    ("DELIVERY_FAILED", "DISPUTED"),
];

async fn state(pool: &PgPool, n: u32) -> (String, i32) {
    sqlx::query_as("SELECT status::text, version FROM orders WHERE id = $1::uuid")
        .bind(order_id(n))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// platform-foundation-C02: semua 22 pasangan sah diterima dan menaikkan version 1.
#[sqlx::test(migrations = false)]
async fn c02_all_22_valid_pairs_accepted_and_bump_version(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    assert_eq!(VALID.len(), 22);

    for (i, (from, to)) in VALID.iter().enumerate() {
        let n = i as u32 + 1;
        exec(&pool, &order_sql(n, from)).await.unwrap();
        assert_eq!(state(&pool, n).await, (from.to_string(), 1));

        let upd = format!(
            "UPDATE orders SET status = '{to}' WHERE id = '{}'",
            order_id(n)
        );
        assert_eq!(
            code(exec(&pool, &upd).await),
            "OK",
            "{from} -> {to} harus sah"
        );
        assert_eq!(
            state(&pool, n).await,
            (to.to_string(), 2),
            "{from} -> {to}: version harus naik 1"
        );
    }
}

/// platform-foundation-N01: setiap pasangan di luar tabel ditolak `INVALID_STATE_TRANSITION`.
#[sqlx::test(migrations = false)]
async fn n01_every_pair_outside_the_table_is_rejected(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;

    // Kasus yang disebut di spec.
    exec(&pool, &order_sql(1, "COMPLETED")).await.unwrap();
    let bad = format!(
        "UPDATE orders SET status = 'PENDING_SELLER' WHERE id = '{}'",
        order_id(1)
    );
    let res = exec(&pool, &bad).await;
    assert_eq!(
        message(Err(res.unwrap_err())),
        "INVALID_STATE_TRANSITION COMPLETED -> PENDING_SELLER"
    );
    assert_eq!(
        state(&pool, 1).await,
        ("COMPLETED".into(), 1),
        "baris tidak berubah"
    );
    let sqlstate = code(exec(&pool, &bad).await);
    assert_eq!(sqlstate, RAISE_EXCEPTION, "SQLSTATE P0001");

    // Matriks penuh 13 x 13: sah -> OK +1; status sama -> OK tanpa naik; selain itu -> P0001.
    let (mut accepted, mut rejected, mut same) = (0, 0, 0);
    let mut n = 100u32;
    for from in STATUSES {
        for to in STATUSES {
            n += 1;
            exec(&pool, &order_sql(n, from)).await.unwrap();
            let upd = format!(
                "UPDATE orders SET status = '{to}' WHERE id = '{}'",
                order_id(n)
            );
            let got = code(exec(&pool, &upd).await);
            let (status_after, version_after) = state(&pool, n).await;
            if from == to {
                same += 1;
                assert_eq!(
                    (got.as_str(), status_after.as_str(), version_after),
                    ("OK", from, 1),
                    "{from} -> {to}"
                );
            } else if VALID.contains(&(from, to)) {
                accepted += 1;
                assert_eq!(
                    (got.as_str(), status_after.as_str(), version_after),
                    ("OK", to, 2),
                    "{from} -> {to}"
                );
            } else {
                rejected += 1;
                assert_eq!(got, RAISE_EXCEPTION, "{from} -> {to} harus ditolak");
                assert_eq!(
                    (status_after.as_str(), version_after),
                    (from, 1),
                    "{from} -> {to}: baris tidak berubah"
                );
            }
        }
    }
    assert_eq!((accepted, same, rejected), (22, 13, 169 - 22 - 13));
}

#[sqlx::test(migrations = false)]
async fn order_defaults_and_money_constraints(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    assert_eq!(
        code(exec(&pool, &order_sql(1, "PENDING_SELLER")).await),
        "OK"
    );

    let (method, revealed, integrity, version): (String, bool, bool, i32) = sqlx::query_as(
        "SELECT payment_method, seller_phone_revealed, buyer_integrity_ok, version FROM orders WHERE id = $1::uuid",
    )
    .bind(order_id(1))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (method.as_str(), revealed, integrity, version),
        ("COD", false, true, 1)
    );
    let fee: i64 = sqlx::query_scalar("SELECT platform_fee FROM orders WHERE id = $1::uuid")
        .bind(order_id(1))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(fee, 0);

    // total harus = subtotal + ongkir
    assert_eq!(
        code(
            exec(
                &pool,
                &order_sql_with(2, "PENDING_SELLER", "100000", "10000", "109999")
            )
            .await
        ),
        CHECK_VIOLATION
    );
    // uang negatif ditolak
    assert_eq!(
        code(exec(&pool, &order_sql_with(3, "PENDING_SELLER", "-1", "1", "0")).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &order_sql_with(4, "PENDING_SELLER", "5", "-5", "0")).await),
        CHECK_VIOLATION
    );
    // hanya COD
    let non_cod = format!(
        "UPDATE orders SET payment_method = 'TRANSFER' WHERE id = '{}'",
        order_id(1)
    );
    assert_eq!(code(exec(&pool, &non_cod).await), CHECK_VIOLATION);
    // catatan pembeli maks 200 karakter
    let note = |len: usize| {
        format!(
            "UPDATE orders SET buyer_note = '{}' WHERE id = '{}'",
            "n".repeat(len),
            order_id(1)
        )
    };
    assert_eq!(code(exec(&pool, &note(201)).await), CHECK_VIOLATION);
    assert_eq!(code(exec(&pool, &note(200)).await), "OK");
    // jarak tidak negatif
    let dist = format!(
        "UPDATE orders SET distance_m = -1 WHERE id = '{}'",
        order_id(1)
    );
    assert_eq!(code(exec(&pool, &dist).await), CHECK_VIOLATION);
}

#[sqlx::test(migrations = false)]
async fn order_uniqueness_and_updated_at(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "PENDING_SELLER")).await.unwrap();

    // order_code dan short_code unik
    let dup_code = order_sql(2, "PENDING_SELLER").replace("DDK-20261203-0002", "DDK-20261203-0001");
    assert_eq!(code(exec(&pool, &dup_code).await), UNIQUE_VIOLATION);
    let dup_short = order_sql(2, "PENDING_SELLER").replace("s0000002", "s0000001");
    assert_eq!(code(exec(&pool, &dup_short).await), UNIQUE_VIOLATION);
    // (buyer_id, idempotency_key) unik
    let key: String =
        sqlx::query_scalar("SELECT idempotency_key::text FROM orders WHERE id = $1::uuid")
            .bind(order_id(1))
            .fetch_one(&pool)
            .await
            .unwrap();
    let dup_idem = order_sql(2, "PENDING_SELLER").replace("gen_random_uuid()", &format!("'{key}'"));
    assert_eq!(code(exec(&pool, &dup_idem).await), UNIQUE_VIOLATION);

    // updated_at diperbarui trigger
    exec(
        &pool,
        &format!(
            "UPDATE orders SET updated_at = now() - interval '1 day' WHERE id = '{}'",
            order_id(1)
        ),
    )
    .await
    .unwrap();
    exec(
        &pool,
        &format!(
            "UPDATE orders SET buyer_note = 'halo' WHERE id = '{}'",
            order_id(1)
        ),
    )
    .await
    .unwrap();
    let fresh: bool = sqlx::query_scalar(
        "SELECT updated_at > now() - interval '1 minute' FROM orders WHERE id = $1::uuid",
    )
    .bind(order_id(1))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(fresh);
}

#[sqlx::test(migrations = false)]
async fn order_children_constraints_and_cascade(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "PENDING_SELLER")).await.unwrap();
    let oid = order_id(1);

    // produk untuk item
    exec(&pool, "INSERT INTO categories (id, name, slug) VALUES ('00000000-0000-0000-0000-0000000000c1', 'Sayur', 'sayur')").await.unwrap();
    exec(
        &pool,
        &format!(
            "INSERT INTO products (id, store_id, category_id, name, price, unit) \
             VALUES ('00000000-0000-0000-0000-0000000000f1', '{STORE}', '00000000-0000-0000-0000-0000000000c1', 'Bayam', 5000, 'kg')"
        ),
    )
    .await
    .unwrap();

    let item = |price: &str, qty: &str, total: &str| {
        format!(
            "INSERT INTO order_items (id, order_id, product_id, product_name, unit, unit_price, qty, line_total) \
             VALUES (gen_random_uuid(), '{oid}', '00000000-0000-0000-0000-0000000000f1', 'Bayam', 'kg', {price}, {qty}, {total})"
        )
    };
    assert_eq!(code(exec(&pool, &item("5000", "2.5", "12500")).await), "OK");
    assert_eq!(
        code(exec(&pool, &item("0", "1", "0")).await),
        CHECK_VIOLATION
    ); // harga > 0
    assert_eq!(
        code(exec(&pool, &item("5000", "0", "0")).await),
        CHECK_VIOLATION
    ); // qty > 0
    assert_eq!(
        code(exec(&pool, &item("5000", "1", "-1")).await),
        CHECK_VIOLATION
    ); // total >= 0
    let deducted: bool = sqlx::query_scalar("SELECT stock_deducted FROM order_items LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!deducted);

    // riwayat status: id berurutan, meta default {}
    let hist = |to: &str| {
        format!("INSERT INTO order_status_history (order_id, from_status, to_status, actor) VALUES ('{oid}', NULL, '{to}', 'SYSTEM')")
    };
    assert_eq!(code(exec(&pool, &hist("PENDING_SELLER")).await), "OK");
    assert_eq!(code(exec(&pool, &hist("ACCEPTED")).await), "OK");
    let (ids, meta): (Vec<i64>, String) = sqlx::query_as(
        "SELECT array_agg(id ORDER BY id), min(meta::text) FROM order_status_history",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ids.len(), 2);
    assert!(ids[0] < ids[1]);
    assert_eq!(meta, "{}");

    // pesan order: 1..300 karakter
    let msg = |len: usize| {
        format!("INSERT INTO order_messages (order_id, sender_id, body) VALUES ('{oid}', '{BUYER}', '{}')", "m".repeat(len))
    };
    assert_eq!(code(exec(&pool, &msg(0)).await), CHECK_VIOLATION);
    assert_eq!(code(exec(&pool, &msg(301)).await), CHECK_VIOLATION);
    assert_eq!(code(exec(&pool, &msg(300)).await), "OK");

    // kegagalan antar: satu per order
    let fail = format!(
        "INSERT INTO order_delivery_failures (order_id, seller_gps, distance_m, waited_minutes) \
         VALUES ('{oid}', ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography, 40, 16)"
    );
    assert_eq!(code(exec(&pool, &fail).await), "OK");
    assert_eq!(code(exec(&pool, &fail).await), UNIQUE_VIOLATION);

    // hapus order menghapus anak-anaknya
    exec(&pool, &format!("DELETE FROM orders WHERE id = '{oid}'"))
        .await
        .unwrap();
    for (name, sql) in [
        ("order_items", "SELECT count(*) FROM order_items"),
        (
            "order_status_history",
            "SELECT count(*) FROM order_status_history",
        ),
        ("order_messages", "SELECT count(*) FROM order_messages"),
        (
            "order_delivery_failures",
            "SELECT count(*) FROM order_delivery_failures",
        ),
    ] {
        let n: i64 = sqlx::query_scalar(sql).fetch_one(&pool).await.unwrap();
        assert_eq!(n, 0, "{name} harus ikut terhapus");
    }
}

#[sqlx::test(migrations = false)]
async fn order_tables_and_indexes_exist(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    for t in [
        "orders",
        "order_items",
        "order_status_history",
        "order_handovers",
        "order_delivery_failures",
        "order_messages",
    ] {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_name = $1")
            .bind(t)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 1, "tabel {t} harus ada");
    }
    for i in [
        "orders_buyer_idx",
        "orders_store_idx",
        "orders_status_idx",
        "order_items_order_idx",
        "osh_order_idx",
    ] {
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_indexes WHERE schemaname = 'public' AND indexname = $1",
        )
        .bind(i)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(n, 1, "indeks {i} harus ada");
    }
    // order_code_seq dibuang (frd-review A13)
    let seq: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pg_class WHERE relname = 'order_code_seq'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(seq, 0, "order_code_seq tidak boleh ada");
    // uang BIGINT
    for col in [
        "subtotal_amount",
        "delivery_fee",
        "platform_fee",
        "total_amount",
    ] {
        let ty: String = sqlx::query_scalar("SELECT data_type FROM information_schema.columns WHERE table_name = 'orders' AND column_name = $1")
            .bind(col)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(ty, "bigint", "orders.{col}");
    }
}

/// hardening-release E03 (DOD-03): domain `OrderStateMachine` dan trigger DB sepakat pada ke-169 pasangan
/// (termasuk T21 `DELIVERY_FAILED -> DISPUTED`).
#[sqlx::test(migrations = false)]
async fn e03_domain_and_trigger_agree_on_every_pair(pool: PgPool) {
    use domain::order_state::{OrderStateMachine, Status};
    MIGRATOR.run(&pool).await.unwrap();
    seed_parties(&pool).await;
    let mut n = 1000u32;
    for from in Status::ALL {
        for to in Status::ALL {
            if from == to {
                continue;
            }
            n += 1;
            exec(&pool, &order_sql(n, from.as_str())).await.unwrap();
            let upd = format!(
                "UPDATE orders SET status = '{}' WHERE id = '{}'",
                to.as_str(),
                order_id(n)
            );
            let db_ok = code(exec(&pool, &upd).await) == "OK";
            assert_eq!(
                db_ok,
                OrderStateMachine::is_valid_pair(from, to),
                "{from:?} -> {to:?}: DB dan domain berbeda"
            );
        }
    }
    assert!(OrderStateMachine::is_valid_pair(
        Status::DeliveryFailed,
        Status::Disputed
    ));
}
