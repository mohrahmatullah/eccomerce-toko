//! store-onboarding-kyc 1.1: constraint skema toko (migrasi 0019-0022) pada database baru.

use sqlx::PgPool;
use uuid::Uuid;

async fn user(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) \
         VALUES ($1, 'SELLER', $2, 'argon2id$x', 'Uji', 'ACTIVE')",
    )
    .bind(id)
    .bind(format!("+62812{:08}", id.as_u128() % 100_000_000))
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn store(pool: &PgPool, owner: Uuid, hash: Option<&[u8]>) -> Result<(), sqlx::Error> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, ktp_hash) \
         VALUES ($1, $2, 'Warung Uji', $3, 'Jl. Uji 1', ST_SetSRID(ST_MakePoint(106.83, -6.18), 4326)::geography, \
                 1500, 'PENDING_REVIEW', $4)",
    )
    .bind(id)
    .bind(owner)
    .bind(format!("warung-{id}"))
    .bind(hash)
    .execute(pool)
    .await
    .map(|_| ())
}

fn constraint(e: sqlx::Error) -> (String, String) {
    match e {
        sqlx::Error::Database(d) => (
            d.code().unwrap_or_default().to_string(),
            d.constraint().unwrap_or_default().to_string(),
        ),
        other => panic!("bukan galat database: {other}"),
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn ktp_hash_unik_dan_satu_toko_per_pemilik(pool: PgPool) {
    let (a, b) = (user(&pool).await, user(&pool).await);
    store(&pool, a, Some(b"hash-1")).await.unwrap();
    let (code, c) = constraint(store(&pool, b, Some(b"hash-1")).await.unwrap_err());
    assert_eq!(code, "23505");
    assert!(c.contains("ktp_hash"), "constraint: {c}");
    let (code, c) = constraint(store(&pool, a, Some(b"hash-2")).await.unwrap_err());
    assert_eq!(code, "23505");
    assert!(c.contains("owner_id"), "constraint: {c}");
    // Beberapa toko tanpa ktp_hash (NULL) tidak saling bentrok.
    let (c1, c2) = (user(&pool).await, user(&pool).await);
    store(&pool, c1, None).await.unwrap();
    store(&pool, c2, None).await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn draft_pk_per_pemilik_dan_rentang_langkah(pool: PgPool) {
    let u = user(&pool).await;
    for bad in [0_i16, 5] {
        let r = sqlx::query("INSERT INTO store_onboarding_drafts (owner_id, step) VALUES ($1, $2)")
            .bind(u)
            .bind(bad)
            .execute(&pool)
            .await;
        assert_eq!(constraint(r.unwrap_err()).0, "23514", "step {bad}");
    }
    sqlx::query("INSERT INTO store_onboarding_drafts (owner_id, step) VALUES ($1, 2)")
        .bind(u)
        .execute(&pool)
        .await
        .unwrap();
    let dup = sqlx::query("INSERT INTO store_onboarding_drafts (owner_id, step) VALUES ($1, 3)")
        .bind(u)
        .execute(&pool)
        .await;
    assert_eq!(constraint(dup.unwrap_err()).0, "23505");
    let data: serde_json::Value =
        sqlx::query_scalar("SELECT data FROM store_onboarding_drafts WHERE owner_id = $1")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(data, serde_json::json!({}), "data default objek kosong");
    // Draft ikut terhapus bersama pengguna.
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(u)
        .execute(&pool)
        .await
        .unwrap();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM store_onboarding_drafts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn kolom_tambahan_toko_dan_telepon_notifikasi(pool: PgPool) {
    let u = user(&pool).await;
    store(&pool, u, None).await.unwrap();
    let (missed, req, closed): (i32, Option<chrono::DateTime<chrono::Utc>>, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as(
            "SELECT consecutive_missed_orders, location_requested_at, auto_closed_at FROM stores WHERE owner_id = $1",
        )
        .bind(u)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((missed, req, closed), (0, None, None));
    let neg = sqlx::query("UPDATE stores SET consecutive_missed_orders = -1 WHERE owner_id = $1")
        .bind(u)
        .execute(&pool)
        .await;
    assert_eq!(constraint(neg.unwrap_err()).0, "23514");

    let sid: Uuid = sqlx::query_scalar("SELECT id FROM stores WHERE owner_id = $1")
        .bind(u)
        .fetch_one(&pool)
        .await
        .unwrap();
    let add = |phone: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query("INSERT INTO store_notify_phones (store_id, phone_e164) VALUES ($1, $2)")
                .bind(sid)
                .bind(phone)
                .execute(&pool)
                .await
        }
    };
    add("+628123456789").await.unwrap();
    assert_eq!(
        constraint(add("+628123456789").await.unwrap_err()).0,
        "23505"
    );
    assert_eq!(constraint(add("08123456789").await.unwrap_err()).0, "23514");
}
