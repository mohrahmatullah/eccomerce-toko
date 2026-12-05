//! Helper bersama untuk tes integrasi foundation. Fixture SQL dirangkai dari konstanta literal
//! (bukan input pengguna), sehingga dibungkus `AssertSqlSafe`.
#![allow(dead_code)]

use sqlx::PgPool;

pub const CHECK_VIOLATION: &str = "23514";
pub const UNIQUE_VIOLATION: &str = "23505";
pub const RAISE_EXCEPTION: &str = "P0001";

pub async fn exec(pool: &PgPool, sql: &str) -> Result<(), sqlx::Error> {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(pool)
        .await
        .map(|_| ())
}

/// SQLSTATE dari galat database; `OK` bila sukses.
pub fn code(r: Result<(), sqlx::Error>) -> String {
    match r {
        Ok(()) => "OK".into(),
        Err(sqlx::Error::Database(e)) => e.code().map(|c| c.into_owned()).unwrap_or_default(),
        Err(e) => format!("BUKAN-DB: {e}"),
    }
}

pub fn message(r: Result<(), sqlx::Error>) -> String {
    match r {
        Err(sqlx::Error::Database(e)) => e.message().to_owned(),
        other => format!("bukan galat database: {other:?}"),
    }
}

pub const BUYER: &str = "00000000-0000-0000-0000-0000000000b1";
pub const SELLER: &str = "00000000-0000-0000-0000-0000000000a1";
pub const STORE: &str = "00000000-0000-0000-0000-0000000000a5";

/// Pembeli, penjual, dan toko minimum untuk memenuhi FK order.
pub async fn seed_parties(pool: &PgPool) {
    for (id, role, phone) in [
        (BUYER, "BUYER", "+6281200000001"),
        (SELLER, "SELLER", "+6281200000002"),
    ] {
        exec(
            pool,
            &format!(
                "INSERT INTO users (id, role, phone_e164, password_hash, full_name) \
                 VALUES ('{id}', '{role}', '{phone}', 'argon2id$x', 'Pengguna Uji')"
            ),
        )
        .await
        .unwrap();
    }
    exec(
        pool,
        &format!(
            "INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m) \
             VALUES ('{STORE}', '{SELLER}', 'Toko Uji', 'toko-uji', 'Jl. Pasar 1', \
                     ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography, 3000)"
        ),
    )
    .await
    .unwrap();
}

/// INSERT order dengan status awal tertentu (INSERT tidak memicu trigger transisi).
pub fn order_sql(n: u32, status: &str) -> String {
    order_sql_with(n, status, "100000", "10000", "110000")
}

pub fn order_sql_with(n: u32, status: &str, subtotal: &str, fee: &str, total: &str) -> String {
    format!(
        "INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, \
                total_amount, recipient_name, recipient_phone, address_text, delivery_point, buyer_gps_point, \
                store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key) \
         VALUES ('00000000-0000-0000-0001-{n:012}', 'DDK-20261203-{n:04}', 's{n:07}', '{BUYER}', '{STORE}', \
                '{status}', {subtotal}, {fee}, {total}, 'Budi', '+6281200000001', 'Jl. Mawar 5', \
                ST_SetSRID(ST_MakePoint(106.81, -6.21), 4326)::geography, \
                ST_SetSRID(ST_MakePoint(106.81, -6.21), 4326)::geography, \
                ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography, 3000, 1500, gen_random_uuid())"
    )
}

pub fn order_id(n: u32) -> String {
    format!("00000000-0000-0000-0001-{n:012}")
}

/// URL Redis untuk tes: basis dari `REDIS_URL` (default lokal) + nomor database terpisah per berkas tes.
pub fn redis_url(db: u8) -> String {
    let base = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into());
    format!("{}/{db}", base.trim_end_matches('/'))
}

pub const SELLER_DEVICE: &str = "00000000-0000-0000-0000-0000000000d1";
pub const SELLER_FCM: &str = "fcm-token-seller-1";
pub const SELLER_PUSH_ENDPOINT: &str = "https://push.example.test/sub/seller-1";

/// Penjual dengan satu perangkat Android ber-token FCM dan satu langganan Web Push.
pub async fn seed_seller_channels(pool: &PgPool) {
    exec(
        pool,
        &format!(
            "INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, fcm_token) \
             VALUES ('{SELLER_DEVICE}', '{SELLER}', 'fp-1', 'android', 'com.daridanke.seller', '{SELLER_FCM}')"
        ),
    )
    .await
    .unwrap();
    exec(
        pool,
        &format!(
            "INSERT INTO web_push_subscriptions (id, user_id, endpoint, p256dh, auth) \
             VALUES (gen_random_uuid(), '{SELLER}', '{SELLER_PUSH_ENDPOINT}', 'k', 'a')"
        ),
    )
    .await
    .unwrap();
}

/// Order `n` berstatus `status` dengan `items` baris item (subtotal 30000, ongkir 0, jarak 1200 m).
pub async fn seed_order_with_items(pool: &PgPool, n: u32, status: &str, items: u32) {
    exec(
        pool,
        "INSERT INTO categories (id, name, slug) VALUES ('00000000-0000-0000-0000-0000000000c1', 'Sayur', 'sayur') ON CONFLICT DO NOTHING",
    )
    .await
    .unwrap();
    exec(
        pool,
        &format!(
            "INSERT INTO products (id, store_id, category_id, name, price, unit) \
             VALUES ('00000000-0000-0000-0000-0000000000f1', '{STORE}', '00000000-0000-0000-0000-0000000000c1', 'Bayam', 10000, 'kg') ON CONFLICT DO NOTHING"
        ),
    )
    .await
    .unwrap();
    exec(
        pool,
        &order_sql_with(n, status, "30000", "0", "30000")
            .replace("1500, gen_random_uuid()", "1200, gen_random_uuid()"),
    )
    .await
    .unwrap();
    let oid = order_id(n);
    exec(
        pool,
        &format!(
            "UPDATE orders SET expires_at = created_at + interval '600 seconds' WHERE id='{oid}'"
        ),
    )
    .await
    .unwrap();
    for _ in 0..items {
        exec(
            pool,
            &format!(
                "INSERT INTO order_items (id, order_id, product_id, product_name, unit, unit_price, qty, line_total) \
                 VALUES (gen_random_uuid(), '{oid}', '00000000-0000-0000-0000-0000000000f1', 'Bayam', 'kg', 10000, 1, 10000)"
            ),
        )
        .await
        .unwrap();
    }
}
