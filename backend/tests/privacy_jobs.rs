//! buyer-profile-reviews-privacy 2.8-2.10: ekspor data, anonimisasi (idempoten) dan retensi (bukti sengketa 24 bulan,
//! KYC 24 bulan sejak `closed_at`, audit tidak tersentuh) pada database baru dengan waktu yang disuntikkan.

mod common;

use chrono::{DateTime, TimeZone, Utc};
use common::*;
use serde_json::Value;
use sqlx::migrate::Migrator;
use sqlx::PgPool;

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

const OTHER: &str = "00000000-0000-0000-0000-0000000000b2";

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 11, 3, 0, 0).unwrap()
}

async fn setup(pool: &PgPool) {
    MIGRATOR.run(pool).await.unwrap();
    seed_parties(pool).await;
    exec(pool, &format!(
        "INSERT INTO users (id, role, phone_e164, password_hash, full_name) VALUES ('{OTHER}', 'BUYER', '+6281200000009', 'x', 'Orang Lain')"
    )).await.unwrap();
    exec(pool, &format!(
        "INSERT INTO buyer_addresses (id, user_id, label, recipient_name, recipient_phone, address_text, landmark, location) \
         VALUES (gen_random_uuid(), '{BUYER}', 'Rumah', 'Budi', '+6281200000001', 'Jl. Mawar 5 RT 2', 'Pagar hijau', ST_SetSRID(ST_MakePoint(106.81,-6.21),4326)::geography)"
    )).await.unwrap();
    exec(pool, &order_sql(1, "COMPLETED")).await.unwrap();
    exec(
        pool,
        &order_sql(2, "COMPLETED")
            .replace(BUYER, OTHER)
            .replace("'+6281200000001'", "'+6281200000009'")
            .replace("'Budi'", "'Orang Lain'"),
    )
    .await
    .unwrap();
}

#[sqlx::test(migrations = false)]
async fn export_contains_only_own_data_and_no_secrets(pool: PgPool) {
    setup(&pool).await;
    exec(&pool, &format!(
        "INSERT INTO reviews (id, order_id, buyer_id, store_id, rating, comment) VALUES (gen_random_uuid(), '{}', '{BUYER}', '{STORE}', 5, 'Segar')",
        order_id(1)
    )).await.unwrap();
    let u: uuid::Uuid = BUYER.parse().unwrap();
    let v = db::privacy::build_export(&pool, u).await.unwrap();
    assert_eq!(v["profile"]["id"], BUYER);
    assert_eq!(v["orders"].as_array().unwrap().len(), 1);
    assert_eq!(v["addresses"].as_array().unwrap().len(), 1);
    assert_eq!(v["reviews"].as_array().unwrap().len(), 1);
    let text = v.to_string();
    assert!(
        !text.contains("Orang Lain") && !text.contains("+6281200000009"),
        "data pengguna lain bocor"
    );
    assert!(
        !text.to_lowercase().contains("pin"),
        "PIN tidak boleh ada di ekspor"
    );
    // E06: pengguna tanpa data -> profil dan array kosong
    let o: uuid::Uuid = OTHER.parse().unwrap();
    exec(
        &pool,
        &format!("DELETE FROM orders WHERE buyer_id = '{OTHER}'"),
    )
    .await
    .unwrap();
    let v = db::privacy::build_export(&pool, o).await.unwrap();
    for k in ["orders", "addresses", "disputes", "reviews", "consents"] {
        assert_eq!(v[k], serde_json::json!([]), "{k}");
    }
    assert_eq!(v["profile"]["full_name"], "Orang Lain");
}

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn snapshot(pool: &PgPool) -> Value {
    sqlx::query_scalar(
        "SELECT jsonb_build_object( \
           'user', (SELECT to_jsonb(u) - 'updated_at' FROM users u WHERE id = $1), \
           'orders', (SELECT jsonb_agg(to_jsonb(o) - 'updated_at' ORDER BY id) FROM orders o WHERE buyer_id = $1), \
           'addr', (SELECT jsonb_agg(to_jsonb(a) ORDER BY id) FROM buyer_addresses a WHERE user_id = $1))",
    )
    .bind(BUYER.parse::<uuid::Uuid>().unwrap())
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn anonymise_scrubs_keeps_totals_and_is_idempotent(pool: PgPool) {
    setup(&pool).await;
    let u: uuid::Uuid = BUYER.parse().unwrap();
    exec(&pool, &format!(
        "INSERT INTO reviews (id, order_id, buyer_id, store_id, rating) VALUES (gen_random_uuid(), '{}', '{BUYER}', '{STORE}', 4)", order_id(1)
    )).await.unwrap();
    exec(&pool, &format!(
        "INSERT INTO strikes (id, target, user_id, code, points, expires_at, created_by) VALUES (gen_random_uuid(), 'BUYER', '{BUYER}', 'BUYER_LATE_CANCEL', 1, now() + interval '30 days', 'SYSTEM')"
    )).await.unwrap();
    exec(&pool, &format!(
        "INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, fcm_token) VALUES (gen_random_uuid(), '{BUYER}', 'fp', 'android', 'com.daridanke.buyer', 'tok')"
    )).await.unwrap();
    exec(&pool, &format!(
        "INSERT INTO gps_integrity_events (user_id, event, point) VALUES ('{BUYER}', 'MOCK_FLAG', ST_SetSRID(ST_MakePoint(106.8,-6.2),4326)::geography)"
    )).await.unwrap();
    let total_before: i64 =
        sqlx::query_scalar("SELECT sum(total_amount)::bigint FROM orders WHERE buyer_id = $1")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();

    // akun belum dihapus -> tidak ada yang berubah
    let before = snapshot(&pool).await;
    let mut conn = pool.acquire().await.unwrap();
    assert!(!db::privacy::anonymise_user(&mut conn, u, now())
        .await
        .unwrap());
    assert_eq!(before, snapshot(&pool).await);

    exec(
        &pool,
        &format!("UPDATE users SET status = 'DELETED', deleted_at = now() WHERE id = '{BUYER}'"),
    )
    .await
    .unwrap();
    assert!(db::privacy::anonymise_user(&mut conn, u, now())
        .await
        .unwrap());
    let first = snapshot(&pool).await;
    let name = first["user"]["full_name"].as_str().unwrap();
    assert_eq!(
        (name, first["user"]["status"].as_str().unwrap()),
        ("Pengguna Terhapus", "DELETED")
    );
    assert_eq!(first["user"]["phone_e164"], "+620000000000");
    let o = &first["orders"][0];
    assert_eq!(
        (
            o["recipient_name"].as_str().unwrap(),
            o["address_text"].as_str().unwrap()
        ),
        ("Dihapus", "Dihapus")
    );
    assert_eq!(o["recipient_phone"], "+620000000000");
    assert!(o["landmark"].is_null());
    assert_eq!(o["delivery_point"], o["store_point_snapshot"]);
    assert_eq!(o["buyer_gps_point"], o["store_point_snapshot"]);
    assert_eq!(first["addr"][0]["address_text"], "Dihapus");
    // yang dipertahankan
    let total_after: i64 =
        sqlx::query_scalar("SELECT sum(total_amount)::bigint FROM orders WHERE buyer_id = $1")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(total_before, total_after);
    assert_eq!(count(&pool, "SELECT count(*) FROM reviews").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM strikes").await, 1);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM devices WHERE fcm_token IS NOT NULL"
        )
        .await,
        0
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM gps_integrity_events WHERE point IS NOT NULL"
        )
        .await,
        0
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM gps_integrity_events").await,
        1
    );
    // pengguna lain tidak tersentuh
    assert_eq!(count(&pool, &format!("SELECT count(*) FROM orders WHERE buyer_id = '{OTHER}' AND recipient_name = 'Orang Lain'")).await, 1);
    // E05: kedua kali -> hasil sama
    assert!(db::privacy::anonymise_user(&mut conn, u, now())
        .await
        .unwrap());
    assert_eq!(first, snapshot(&pool).await);
    // akun yang tidak ada -> false, tanpa galat
    assert!(
        !db::privacy::anonymise_user(&mut conn, uuid::Uuid::new_v4(), now())
            .await
            .unwrap()
    );
}

#[sqlx::test(migrations = false)]
async fn seller_anonymisation_marks_store_closed(pool: PgPool) {
    setup(&pool).await;
    exec(
        &pool,
        &format!("UPDATE users SET status = 'DELETED', deleted_at = now() WHERE id = '{SELLER}'"),
    )
    .await
    .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    assert!(
        db::privacy::anonymise_user(&mut conn, SELLER.parse().unwrap(), now())
            .await
            .unwrap()
    );
    assert_eq!(
        count(
            &pool,
            &format!(
                "SELECT count(*) FROM stores WHERE id = '{STORE}' AND closed_at = '{}'",
                now().to_rfc3339()
            )
        )
        .await,
        1
    );
    // idempoten: closed_at tidak bergeser
    assert!(db::privacy::anonymise_user(
        &mut conn,
        SELLER.parse().unwrap(),
        now() + chrono::Duration::days(3)
    )
    .await
    .unwrap());
    assert_eq!(
        count(
            &pool,
            &format!(
                "SELECT count(*) FROM stores WHERE id = '{STORE}' AND closed_at = '{}'",
                now().to_rfc3339()
            )
        )
        .await,
        1
    );
}

async fn media(pool: &PgPool, n: u32, purpose: &str) -> String {
    let id = format!("00000000-0000-0000-0003-{n:012}");
    exec(pool, &format!(
        "INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes) VALUES ('{id}', '{BUYER}', '{purpose}', 'k/{n}', 'image/jpeg', 10)"
    )).await.unwrap();
    id
}

#[sqlx::test(migrations = false)]
async fn dispute_evidence_retention_24_months(pool: PgPool) {
    setup(&pool).await;
    // sengketa lama (diputuskan 25 bulan lalu) dan baru (23 bulan lalu), plus satu terbuka
    for (n, decided) in [(1u32, Some("25 months")), (2, Some("23 months")), (3, None)] {
        let ord = if n == 3 { order_id(2) } else { order_id(1) };
        let status = if decided.is_some() {
            "RESOLVED_REJECTED"
        } else {
            "OPEN"
        };
        let dec = if decided.is_some() {
            ", decision, decided_at"
        } else {
            ""
        };
        let decv = decided
            .map(|d| {
                format!(
                    ", 'REJECT_COMPLAINT', '{}'::timestamptz - interval '{d}'",
                    now().to_rfc3339()
                )
            })
            .unwrap_or_default();
        // satu sengketa aktif per order: gunakan order berbeda untuk yang terbuka, riwayat keputusan boleh banyak
        exec(&pool, &format!(
            "INSERT INTO disputes (id, order_id, opened_by, reason, description, requested_amount, status, seller_deadline_at{dec}) \
             VALUES ('00000000-0000-0000-0002-{n:012}', '{ord}', (SELECT buyer_id FROM orders WHERE id = '{ord}'), 'DAMAGED', 'Telur pecah 4 butir', 1000, '{status}', now() + interval '1 day'{decv})"
        )).await.unwrap();
        let m = media(&pool, n, "DISPUTE_PHOTO").await;
        exec(&pool, &format!(
            "INSERT INTO dispute_evidence (id, dispute_id, submitted_by, media_id, side) VALUES (gen_random_uuid(), '00000000-0000-0000-0002-{n:012}', '{BUYER}', '{m}', 'BUYER')"
        )).await.unwrap();
    }
    exec(&pool, &format!(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, created_at) VALUES ((SELECT id FROM users WHERE id = '{SELLER}'), 'X', 'T', '1', now() - interval '3 years')"
    )).await.unwrap();
    let mut conn = pool.acquire().await.unwrap();
    assert_eq!(
        db::privacy::purge_dispute_evidence(&mut conn, now(), 24)
            .await
            .unwrap(),
        1
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM dispute_evidence WHERE dispute_id = '00000000-0000-0000-0002-000000000001'").await, 0);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM dispute_evidence").await,
        2
    );
    // dijalankan ulang: tidak ada lagi yang dihapus; audit tidak tersentuh
    assert_eq!(
        db::privacy::purge_dispute_evidence(&mut conn, now(), 24)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM admin_audit_logs").await,
        1
    );
}

#[sqlx::test(migrations = false)]
async fn kyc_retention_24_months_after_closed_at(pool: PgPool) {
    setup(&pool).await;
    exec(&pool, &format!(
        "UPDATE stores SET ktp_enc = '\\x01', ktp_last4 = '1234', ktp_hash = '\\x02' WHERE id = '{STORE}'"
    )).await.unwrap();
    for (n, dt) in [(1u32, "KTP"), (2, "SELFIE_KTP"), (3, "STORE_FRONT")] {
        let m = media(
            &pool,
            n,
            if dt == "STORE_FRONT" {
                "STORE"
            } else {
                dt.trim_end_matches("_KTP")
            },
        )
        .await;
        exec(&pool, &format!("INSERT INTO store_documents (id, store_id, doc_type, media_id) VALUES (gen_random_uuid(), '{STORE}', '{dt}', '{m}')")).await.unwrap();
    }
    let mut conn = pool.acquire().await.unwrap();
    // toko belum ditutup: tidak ada yang dihapus
    assert_eq!(
        db::privacy::purge_kyc(&mut conn, now(), 24).await.unwrap(),
        0
    );
    // ditutup 23 bulan lalu: masih tersimpan
    exec(&pool, &format!("UPDATE stores SET closed_at = '{}'::timestamptz - interval '23 months' WHERE id = '{STORE}'", now().to_rfc3339())).await.unwrap();
    assert_eq!(
        db::privacy::purge_kyc(&mut conn, now(), 24).await.unwrap(),
        0
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM store_documents").await,
        3
    );
    // 25 bulan lalu: KTP, selfie dan NIK terenkripsi dihapus; foto toko dan hash KTP dipertahankan
    exec(&pool, &format!("UPDATE stores SET closed_at = '{}'::timestamptz - interval '25 months' WHERE id = '{STORE}'", now().to_rfc3339())).await.unwrap();
    assert_eq!(
        db::privacy::purge_kyc(&mut conn, now(), 24).await.unwrap(),
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM store_documents WHERE doc_type = 'STORE_FRONT'"
        )
        .await,
        1
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM store_documents").await,
        1
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM stores WHERE ktp_enc IS NULL AND ktp_last4 IS NULL AND ktp_hash IS NOT NULL").await, 1);
    assert_eq!(
        db::privacy::purge_kyc(&mut conn, now(), 24).await.unwrap(),
        0
    );
}
