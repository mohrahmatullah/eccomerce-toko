//! Change platform-foundation, tugas 1.1: skenario C01 dan E01.
//! Butuh Postgres 16 + PostGIS (`docker compose -f infra/docker-compose.yml up -d`) dan
//! `DATABASE_URL=postgres://daridanke:daridanke@localhost:5433/daridanke`.

mod common;

use common::{order_id, order_sql, seed_parties};
use sqlx::migrate::Migrator;
use sqlx::{PgPool, Row};

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

const EXTENSIONS: [&str; 5] = ["postgis", "pg_trgm", "unaccent", "citext", "pgcrypto"];

/// Enum FRD §5.2, urutan label penting.
const ENUMS: [(&str, &[&str]); 17] = [
    ("user_role", &["BUYER", "SELLER", "ADMIN"]),
    (
        "admin_role",
        &[
            "SUPER_ADMIN",
            "OPS_ADMIN",
            "DISPUTE_MEDIATOR",
            "SUPPORT_VIEWER",
        ],
    ),
    (
        "account_status",
        &[
            "PENDING_VERIFICATION",
            "ACTIVE",
            "SUSPENDED",
            "BLACKLISTED",
            "DELETED",
        ],
    ),
    ("trust_tier", &["NEW", "REGULAR", "TRUSTED"]),
    (
        "store_status",
        &["DRAFT", "PENDING_REVIEW", "ACTIVE", "REJECTED", "SUSPENDED"],
    ),
    ("delivery_fee_mode", &["FREE", "FLAT", "TIERED"]),
    ("product_status", &["ACTIVE", "INACTIVE"]),
    (
        "unit_type",
        &[
            "pcs", "kg", "gram", "ikat", "porsi", "bungkus", "liter", "pack", "lusin",
        ],
    ),
    (
        "order_status",
        &[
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
        ],
    ),
    ("actor_type", &["BUYER", "SELLER", "ADMIN", "SYSTEM"]),
    (
        "dispute_status",
        &[
            "OPEN",
            "SELLER_RESPONDED",
            "UNDER_REVIEW",
            "RESOLVED_REFUND",
            "RESOLVED_REJECTED",
            "RESOLVED_DELIVERY_FAILED",
        ],
    ),
    (
        "dispute_reason",
        &[
            "NOT_RECEIVED",
            "WRONG_ITEM",
            "DAMAGED",
            "QUANTITY_SHORT",
            "QUALITY_BAD",
            "OVERCHARGED",
            "DELIVERY_FAILED_CONTEST",
            "OTHER",
        ],
    ),
    (
        "refund_status",
        &[
            "PENDING",
            "SELLER_CLAIMS_PAID",
            "CONFIRMED_BY_BUYER",
            "FORCED_BY_ADMIN",
            "DEFAULTED",
        ],
    ),
    ("notif_channel", &["WHATSAPP", "FCM", "SMS", "WEBPUSH"]),
    (
        "notif_status",
        &[
            "QUEUED",
            "SENDING",
            "SENT",
            "DELIVERED",
            "READ",
            "FAILED",
            "CANCELLED",
        ],
    ),
    (
        "job_status",
        &["PENDING", "RUNNING", "DONE", "SKIPPED", "FAILED"],
    ),
    ("strike_target", &["BUYER", "SELLER"]),
];
// otp_purpose dicek terpisah agar daftar di atas tetap 17 enum + 1.
const OTP_PURPOSE: [&str; 5] = [
    "REGISTER",
    "LOGIN_NEW_DEVICE",
    "RESET_PASSWORD",
    "CHANGE_PHONE",
    "ADD_STAFF_PHONE",
];

async fn enum_labels(pool: &PgPool, name: &str) -> Vec<String> {
    sqlx::query(
        "SELECT e.enumlabel FROM pg_enum e JOIN pg_type t ON t.oid = e.enumtypid \
         WHERE t.typname = $1 ORDER BY e.enumsortorder",
    )
    .bind(name)
    .fetch_all(pool)
    .await
    .expect("query enum")
    .iter()
    .map(|r| r.get::<String, _>(0))
    .collect()
}

async fn schema_fingerprint(pool: &PgPool) -> Vec<String> {
    sqlx::query(
        "SELECT 'ext:' || extname FROM pg_extension \
         UNION ALL SELECT 'type:' || typname FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace \
                   WHERE n.nspname = 'public' AND t.typtype = 'e' \
         UNION ALL SELECT 'fn:' || proname FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
                   WHERE n.nspname = 'public' AND p.proname = 'set_updated_at' \
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .expect("fingerprint")
    .iter()
    .map(|r| r.get::<String, _>(0))
    .collect()
}

/// platform-foundation-C01: database kosong dimigrasi sampai head.
#[sqlx::test(migrations = false)]
async fn c01_clean_database_migrates_to_head(pool: PgPool) {
    MIGRATOR
        .run(&pool)
        .await
        .expect("migrasi dari DB kosong harus sukses");

    for ext in EXTENSIONS {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_extension WHERE extname = $1")
            .bind(ext)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 1, "ekstensi {ext} harus terpasang");
    }

    for (name, labels) in ENUMS {
        assert_eq!(enum_labels(&pool, name).await, labels, "label enum {name}");
    }
    assert_eq!(
        enum_labels(&pool, "otp_purpose").await,
        OTP_PURPOSE,
        "label enum otp_purpose"
    );

    let fn_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pg_proc WHERE proname = 'set_updated_at'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(fn_count, 1, "fungsi set_updated_at harus ada");
}

/// platform-foundation-E01: migrasi ulang tidak mengubah apa pun.
#[sqlx::test(migrations = false)]
async fn e01_rerun_changes_nothing(pool: PgPool) {
    MIGRATOR.run(&pool).await.expect("migrasi pertama");
    let applied_before: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
        .fetch_one(&pool)
        .await
        .unwrap();
    let schema_before = schema_fingerprint(&pool).await;
    assert!(
        applied_before >= 2,
        "minimal 0001 dan 0002 terterap, dapat {applied_before}"
    );

    MIGRATOR
        .run(&pool)
        .await
        .expect("migrasi kedua harus sukses tanpa efek");
    let applied_after: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
        .fetch_one(&pool)
        .await
        .unwrap();

    assert_eq!(
        applied_before, applied_after,
        "tidak ada migrasi baru pada run kedua"
    );
    assert_eq!(
        schema_before,
        schema_fingerprint(&pool).await,
        "skema identik"
    );
}

/// Forward-only (CLAUDE.md): tidak ada berkas migrasi turun.
#[test]
fn migrations_are_forward_only() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
    let down: Vec<_> = std::fs::read_dir(dir)
        .expect("folder migrations")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".down.sql"))
        .collect();
    assert!(
        down.is_empty(),
        "migrasi harus maju-saja, ditemukan: {down:?}"
    );
}

// ---------------------------------------------------------------------------
// Tugas 1.2: tabel pengguna dan auth (0003_users_auth).
// ---------------------------------------------------------------------------

const USER_AUTH_TABLES: [&str; 6] = [
    "users",
    "devices",
    "refresh_tokens",
    "otp_requests",
    "buyer_profiles",
    "buyer_addresses",
];

const USER_AUTH_INDEXES: [&str; 8] = [
    "users_phone_role_uq",
    "users_email_uq",
    "users_status_idx",
    "devices_fp_idx",
    "refresh_family_idx",
    "refresh_user_idx",
    "otp_phone_idx",
    "buyer_addr_user_idx",
];

async fn migrated(pool: &PgPool) {
    MIGRATOR.run(pool).await.expect("migrasi");
}

/// Fixture tes saja: SQL dirangkai dari konstanta literal di berkas ini, bukan input pengguna.
async fn exec(pool: &PgPool, sql: &str) -> Result<(), sqlx::Error> {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(pool)
        .await
        .map(|_| ())
}

/// SQLSTATE dari galat database (kosong bila bukan galat database).
fn code(r: Result<(), sqlx::Error>) -> String {
    match r {
        Ok(()) => "OK".into(),
        Err(sqlx::Error::Database(e)) => e.code().map(|c| c.into_owned()).unwrap_or_default(),
        Err(e) => format!("BUKAN-DB: {e}"),
    }
}

const CHECK_VIOLATION: &str = "23514";
const UNIQUE_VIOLATION: &str = "23505";
const INVALID_ENUM: &str = "22P02";

fn buyer(id: &str, phone: &str) -> String {
    format!(
        "INSERT INTO users (id, role, phone_e164, password_hash, full_name) \
         VALUES ('{id}', 'BUYER', '{phone}', 'argon2id$x', 'Budi Santoso')"
    )
}

const U1: &str = "00000000-0000-0000-0000-000000000001";
const U2: &str = "00000000-0000-0000-0000-000000000002";
const D1: &str = "00000000-0000-0000-0000-0000000000d1";

#[sqlx::test(migrations = false)]
async fn c01_user_auth_tables_and_indexes_exist(pool: PgPool) {
    migrated(&pool).await;
    for t in USER_AUTH_TABLES {
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_name = $1",
        )
        .bind(t)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(n, 1, "tabel {t} harus ada");
    }
    for i in USER_AUTH_INDEXES {
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_indexes WHERE schemaname = 'public' AND indexname = $1",
        )
        .bind(i)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(n, 1, "indeks {i} harus ada");
    }
    let t: String = sqlx::query_scalar(
        "SELECT format_type(atttypid, atttypmod) FROM pg_attribute \
         WHERE attrelid = 'buyer_addresses'::regclass AND attname = 'location'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(t, "geography(Point,4326)");
}

#[sqlx::test(migrations = false)]
async fn users_check_constraints(pool: PgPool) {
    migrated(&pool).await;
    assert_eq!(code(exec(&pool, &buyer(U1, "+6281234567890")).await), "OK");

    // format telepon salah
    assert_eq!(
        code(exec(&pool, &buyer(U2, "08123456789")).await),
        CHECK_VIOLATION
    );
    // pembeli tanpa telepon
    let no_phone = "INSERT INTO users (id, role, password_hash, full_name) \
                    VALUES ('00000000-0000-0000-0000-000000000003', 'BUYER', 'h', 'Budi')";
    assert_eq!(code(exec(&pool, no_phone).await), CHECK_VIOLATION);
    // admin tanpa email / tanpa admin_role
    let admin_no_email = "INSERT INTO users (id, role, admin_role, password_hash, full_name) \
                          VALUES ('00000000-0000-0000-0000-000000000004', 'ADMIN', 'OPS_ADMIN', 'h', 'Ops')";
    assert_eq!(code(exec(&pool, admin_no_email).await), CHECK_VIOLATION);
    let admin_no_role = "INSERT INTO users (id, role, email, password_hash, full_name) \
                         VALUES ('00000000-0000-0000-0000-000000000005', 'ADMIN', 'a@example.test', 'h', 'Ops')";
    assert_eq!(code(exec(&pool, admin_no_role).await), CHECK_VIOLATION);
    // pembeli dengan admin_role
    let buyer_admin_role = "INSERT INTO users (id, role, admin_role, phone_e164, password_hash, full_name) \
                            VALUES ('00000000-0000-0000-0000-000000000006', 'BUYER', 'OPS_ADMIN', '+6281234567891', 'h', 'Budi')";
    assert_eq!(code(exec(&pool, buyer_admin_role).await), CHECK_VIOLATION);
    // admin sah
    let admin_ok = "INSERT INTO users (id, role, admin_role, email, password_hash, full_name) \
                    VALUES ('00000000-0000-0000-0000-000000000007', 'ADMIN', 'SUPER_ADMIN', 'ops@example.test', 'h', 'Ops')";
    assert_eq!(code(exec(&pool, admin_ok).await), "OK");
    // nama terlalu pendek (1) dan terlalu panjang (61)
    let short = buyer("00000000-0000-0000-0000-000000000008", "+6281234567892")
        .replace("Budi Santoso", "B");
    assert_eq!(code(exec(&pool, &short).await), CHECK_VIOLATION);
    let long = buyer("00000000-0000-0000-0000-000000000009", "+6281234567893")
        .replace("Budi Santoso", &"x".repeat(61));
    assert_eq!(code(exec(&pool, &long).await), CHECK_VIOLATION);
}

#[sqlx::test(migrations = false)]
async fn users_unique_indexes(pool: PgPool) {
    migrated(&pool).await;
    assert_eq!(code(exec(&pool, &buyer(U1, "+6281234567890")).await), "OK");
    // telepon sama, role sama: ditolak
    assert_eq!(
        code(exec(&pool, &buyer(U2, "+6281234567890")).await),
        UNIQUE_VIOLATION
    );
    // telepon sama, role SELLER: boleh (akun terpisah per role)
    let seller = buyer(U2, "+6281234567890").replace("'BUYER'", "'SELLER'");
    assert_eq!(code(exec(&pool, &seller).await), "OK");
    // akun terhapus (soft delete) membebaskan nomor
    exec(
        &pool,
        &format!("UPDATE users SET deleted_at = now() WHERE id = '{U1}'"),
    )
    .await
    .unwrap();
    let again = buyer("00000000-0000-0000-0000-00000000000a", "+6281234567890");
    assert_eq!(code(exec(&pool, &again).await), "OK");
    // email unik tanpa membedakan huruf besar/kecil (CITEXT)
    let mk = |id: &str, email: &str| {
        format!(
            "INSERT INTO users (id, role, admin_role, email, password_hash, full_name) \
             VALUES ('{id}', 'ADMIN', 'OPS_ADMIN', '{email}', 'h', 'Ops')"
        )
    };
    assert_eq!(
        code(
            exec(
                &pool,
                &mk("00000000-0000-0000-0000-00000000000b", "Ops@Example.test")
            )
            .await
        ),
        "OK"
    );
    assert_eq!(
        code(
            exec(
                &pool,
                &mk("00000000-0000-0000-0000-00000000000c", "ops@example.TEST")
            )
            .await
        ),
        UNIQUE_VIOLATION
    );
}

#[sqlx::test(migrations = false)]
async fn users_updated_at_trigger_and_defaults(pool: PgPool) {
    migrated(&pool).await;
    exec(&pool, &buyer(U1, "+6281234567890")).await.unwrap();
    let (status, failed, totp): (String, i32, bool) = sqlx::query_as(
        "SELECT status::text, failed_login_count, totp_enabled FROM users WHERE id = $1::uuid",
    )
    .bind(U1)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (status.as_str(), failed, totp),
        ("PENDING_VERIFICATION", 0, false)
    );

    exec(
        &pool,
        &format!("UPDATE users SET updated_at = now() - interval '1 day' WHERE id = '{U1}'"),
    )
    .await
    .unwrap();
    // trigger set_updated_at menimpa nilai pada setiap UPDATE
    exec(
        &pool,
        &format!("UPDATE users SET full_name = 'Budi Baru' WHERE id = '{U1}'"),
    )
    .await
    .unwrap();
    let fresh: bool = sqlx::query_scalar(
        "SELECT updated_at > now() - interval '1 minute' FROM users WHERE id = $1::uuid",
    )
    .bind(U1)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(fresh, "updated_at harus diperbarui trigger");
}

#[sqlx::test(migrations = false)]
async fn devices_tokens_otp_profiles_and_cascade(pool: PgPool) {
    migrated(&pool).await;
    exec(&pool, &buyer(U1, "+6281234567890")).await.unwrap();

    let device = |id: &str, fp: &str, platform: &str| {
        format!(
            "INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg) \
             VALUES ('{id}', '{U1}', '{fp}', '{platform}', 'com.daridanke.buyer')"
        )
    };
    assert_eq!(
        code(exec(&pool, &device(D1, "fp-1", "android")).await),
        "OK"
    );
    // (user_id, device_fingerprint) unik
    assert_eq!(
        code(
            exec(
                &pool,
                &device("00000000-0000-0000-0000-0000000000d2", "fp-1", "android")
            )
            .await
        ),
        UNIQUE_VIOLATION
    );
    // platform hanya android/web
    assert_eq!(
        code(
            exec(
                &pool,
                &device("00000000-0000-0000-0000-0000000000d3", "fp-2", "ios")
            )
            .await
        ),
        CHECK_VIOLATION
    );

    let token = |id: &str, hash: &str| {
        format!(
            "INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) \
             VALUES ('{id}', '{U1}', '{D1}', gen_random_uuid(), '\\x{hash}', 'daridanke-buyer', now() + interval '30 days')"
        )
    };
    assert_eq!(
        code(exec(&pool, &token("00000000-0000-0000-0000-0000000000a1", "aa")).await),
        "OK"
    );
    assert_eq!(
        code(exec(&pool, &token("00000000-0000-0000-0000-0000000000a2", "aa")).await),
        UNIQUE_VIOLATION
    );

    let otp = |purpose: &str| {
        format!(
            "INSERT INTO otp_requests (id, phone_e164, role, purpose, code_hash, expires_at, ip) \
             VALUES (gen_random_uuid(), '+6281234567890', 'BUYER', '{purpose}', '\\xbb', now() + interval '5 minutes', '203.0.113.7')"
        )
    };
    assert_eq!(code(exec(&pool, &otp("REGISTER")).await), "OK");
    assert_eq!(code(exec(&pool, &otp("TIDAK_ADA")).await), INVALID_ENUM);
    let attempts: i32 = sqlx::query_scalar("SELECT attempts FROM otp_requests LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(attempts, 0);

    exec(
        &pool,
        &format!("INSERT INTO buyer_profiles (user_id) VALUES ('{U1}')"),
    )
    .await
    .unwrap();
    let (tier, done, notify): (String, i32, bool) =
        sqlx::query_as("SELECT trust::text, completed_orders, wa_notify FROM buyer_profiles WHERE user_id = $1::uuid")
            .bind(U1)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((tier.as_str(), done, notify), ("NEW", 0, false));

    // menghapus user menghapus anak-anaknya (ON DELETE CASCADE); OTP tidak terikat user
    exec(&pool, &format!("DELETE FROM users WHERE id = '{U1}'"))
        .await
        .unwrap();
    for (t, sql) in [
        ("devices", "SELECT count(*) FROM devices"),
        ("refresh_tokens", "SELECT count(*) FROM refresh_tokens"),
        ("buyer_profiles", "SELECT count(*) FROM buyer_profiles"),
    ] {
        let n: i64 = sqlx::query_scalar(sql).fetch_one(&pool).await.unwrap();
        assert_eq!(n, 0, "{t} harus ikut terhapus");
    }
}

#[sqlx::test(migrations = false)]
async fn buyer_addresses_constraints(pool: PgPool) {
    migrated(&pool).await;
    exec(&pool, &buyer(U1, "+6281234567890")).await.unwrap();
    let addr = |phone: &str, text: &str| {
        format!(
            "INSERT INTO buyer_addresses (id, user_id, label, recipient_name, recipient_phone, address_text, location) \
             VALUES (gen_random_uuid(), '{U1}', 'Rumah', 'Budi', '{phone}', '{text}', \
                     ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography)"
        )
    };
    assert_eq!(
        code(exec(&pool, &addr("+6281234567890", "Jl. Mawar No. 5")).await),
        "OK"
    );
    assert_eq!(
        code(exec(&pool, &addr("0812", "Jl. Mawar No. 5")).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &addr("+6281234567890", "Jl.A")).await),
        CHECK_VIOLATION
    ); // 4 karakter: di bawah batas
    assert_eq!(
        code(exec(&pool, &addr("+6281234567890", "Jl. A")).await),
        "OK"
    ); // 5 karakter: tepat di batas bawah
    assert_eq!(
        code(exec(&pool, &addr("+6281234567890", &"x".repeat(301))).await),
        CHECK_VIOLATION
    );
    let default: bool = sqlx::query_scalar("SELECT is_default FROM buyer_addresses LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!default);
}

// ---------------------------------------------------------------------------
// Tugas 1.3: toko, katalog, media, keranjang (0004_stores_catalog).
// ---------------------------------------------------------------------------

const STORE_CATALOG_TABLES: [&str; 10] = [
    "stores",
    "store_hours",
    "media_files",
    "store_documents",
    "service_areas",
    "categories",
    "products",
    "product_images",
    "carts",
    "cart_items",
];

/// (indeks, metode akses yang diharapkan di definisinya)
const STORE_CATALOG_INDEXES: [(&str, &str); 7] = [
    ("stores_loc_gix", "USING gist"),
    ("stores_active_idx", "WHERE (status = 'ACTIVE'"),
    ("stores_name_trgm", "USING gin"),
    ("service_areas_gix", "USING gist"),
    ("products_store_idx", "WHERE (deleted_at IS NULL)"),
    ("products_cat_idx", "deleted_at IS NULL"),
    ("products_name_trgm", "USING gin"),
];

const S1: &str = "00000000-0000-0000-0000-00000000005a";
const C1: &str = "00000000-0000-0000-0000-00000000000c";
const P1: &str = "00000000-0000-0000-0000-00000000000f";
const M1: &str = "00000000-0000-0000-0000-00000000000e";

fn seller(id: &str, phone: &str) -> String {
    buyer(id, phone).replace("'BUYER'", "'SELLER'")
}

fn store(id: &str, owner: &str, name: &str, slug: &str, radius: i32) -> String {
    format!(
        "INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m) \
         VALUES ('{id}', '{owner}', '{name}', '{slug}', 'Jl. Pasar 1', \
                 ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography, {radius})"
    )
}

fn category(id: &str, slug: &str) -> String {
    format!("INSERT INTO categories (id, name, slug) VALUES ('{id}', 'Sayur', '{slug}')")
}

fn product(id: &str, store: &str, cat: &str, name: &str, price: i64) -> String {
    format!(
        "INSERT INTO products (id, store_id, category_id, name, price, unit) \
         VALUES ('{id}', '{store}', '{cat}', '{name}', {price}, 'kg')"
    )
}

fn media(id: &str, owner: &str, purpose: &str, key: &str, size: i64) -> String {
    format!(
        "INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes) \
         VALUES ('{id}', '{owner}', '{purpose}', '{key}', 'image/jpeg', {size})"
    )
}

#[sqlx::test(migrations = false)]
async fn c01_store_catalog_tables_indexes_and_money_types(pool: PgPool) {
    migrated(&pool).await;
    for t in STORE_CATALOG_TABLES {
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_name = $1",
        )
        .bind(t)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(n, 1, "tabel {t} harus ada");
    }
    for (idx, needle) in STORE_CATALOG_INDEXES {
        let def: String = sqlx::query_scalar(
            "SELECT indexdef FROM pg_indexes WHERE schemaname = 'public' AND indexname = $1",
        )
        .bind(idx)
        .fetch_one(&pool)
        .await
        .unwrap_or_else(|_| panic!("indeks {idx} harus ada"));
        assert!(
            def.contains(needle),
            "indeks {idx}: definisi {def:?} harus memuat {needle:?}"
        );
    }
    // Uang selalu BIGINT Rupiah (CLAUDE.md), tidak pernah float/numeric.
    for (table, col) in [
        ("products", "price"),
        ("stores", "fee_flat"),
        ("stores", "min_order_amount"),
    ] {
        let ty: String = sqlx::query_scalar(
            "SELECT data_type FROM information_schema.columns WHERE table_name = $1 AND column_name = $2",
        )
        .bind(table)
        .bind(col)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(ty, "bigint", "{table}.{col} harus BIGINT");
    }
}

#[sqlx::test(migrations = false)]
async fn stores_constraints_and_defaults(pool: PgPool) {
    migrated(&pool).await;
    exec(&pool, &seller(U1, "+6281234567890")).await.unwrap();
    exec(&pool, &seller(U2, "+6281234567891")).await.unwrap();

    assert_eq!(
        code(exec(&pool, &store(S1, U1, "Toko Sayur", "toko-sayur", 3000)).await),
        "OK"
    );
    let (status, mode, tz, prep, rcount, open): (String, String, String, i32, i32, bool) = sqlx::query_as(
        "SELECT status::text, fee_mode::text, timezone, est_prep_minutes, rating_count, is_open_manual \
         FROM stores WHERE id = $1::uuid",
    )
    .bind(S1)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (
            status.as_str(),
            mode.as_str(),
            tz.as_str(),
            prep,
            rcount,
            open
        ),
        ("DRAFT", "FREE", "Asia/Jakarta", 15, 0, false)
    );

    let other = "00000000-0000-0000-0000-0000000000b2";
    // satu pemilik, satu toko
    assert_eq!(
        code(exec(&pool, &store(other, U1, "Toko Kedua", "toko-kedua", 3000)).await),
        UNIQUE_VIOLATION
    );
    // slug unik
    assert_eq!(
        code(exec(&pool, &store(other, U2, "Toko Kedua", "toko-sayur", 3000)).await),
        UNIQUE_VIOLATION
    );
    // panjang nama 3-60
    assert_eq!(
        code(exec(&pool, &store(other, U2, "Ab", "ab", 3000)).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &store(other, U2, &"x".repeat(61), "panjang", 3000)).await),
        CHECK_VIOLATION
    );
    // radius 100..50000
    assert_eq!(
        code(exec(&pool, &store(other, U2, "Toko Dua", "toko-dua", 99)).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &store(other, U2, "Toko Dua", "toko-dua", 50001)).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &store(other, U2, "Toko Dua", "toko-dua", 50000)).await),
        "OK"
    );

    // uang tidak negatif
    let neg_fee = format!("UPDATE stores SET fee_flat = -1 WHERE id = '{S1}'");
    assert_eq!(code(exec(&pool, &neg_fee).await), CHECK_VIOLATION);
    let neg_min = format!("UPDATE stores SET min_order_amount = -1 WHERE id = '{S1}'");
    assert_eq!(code(exec(&pool, &neg_min).await), CHECK_VIOLATION);
    // mode TIERED wajib punya fee_tiers
    let tiered = format!("UPDATE stores SET fee_mode = 'TIERED' WHERE id = '{S1}'");
    assert_eq!(code(exec(&pool, &tiered).await), CHECK_VIOLATION);
    let tiered_ok = format!("UPDATE stores SET fee_mode = 'TIERED', fee_tiers = '[{{\"up_to_m\":1000,\"fee\":0}}]' WHERE id = '{S1}'");
    assert_eq!(code(exec(&pool, &tiered_ok).await), "OK");
    // hash KTP unik
    exec(
        &pool,
        &format!("UPDATE stores SET ktp_hash = '\\x01' WHERE id = '{S1}'"),
    )
    .await
    .unwrap();
    assert_eq!(
        code(
            exec(
                &pool,
                &format!("UPDATE stores SET ktp_hash = '\\x01' WHERE id = '{other}'")
            )
            .await
        ),
        UNIQUE_VIOLATION
    );

    // trigger updated_at
    exec(
        &pool,
        &format!("UPDATE stores SET updated_at = now() - interval '1 day' WHERE id = '{S1}'"),
    )
    .await
    .unwrap();
    exec(
        &pool,
        &format!("UPDATE stores SET name = 'Toko Baru' WHERE id = '{S1}'"),
    )
    .await
    .unwrap();
    let fresh: bool = sqlx::query_scalar(
        "SELECT updated_at > now() - interval '1 minute' FROM stores WHERE id = $1::uuid",
    )
    .bind(S1)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(fresh);
}

#[sqlx::test(migrations = false)]
async fn store_hours_media_documents_and_service_areas(pool: PgPool) {
    migrated(&pool).await;
    exec(&pool, &seller(U1, "+6281234567890")).await.unwrap();
    exec(&pool, &store(S1, U1, "Toko Sayur", "toko-sayur", 3000))
        .await
        .unwrap();

    let hours = |day: i32| {
        format!("INSERT INTO store_hours (store_id, weekday, open_time, close_time) VALUES ('{S1}', {day}, '08:00', '17:00')")
    };
    assert_eq!(code(exec(&pool, &hours(0)).await), "OK");
    assert_eq!(code(exec(&pool, &hours(6)).await), "OK");
    assert_eq!(code(exec(&pool, &hours(7)).await), CHECK_VIOLATION);
    assert_eq!(code(exec(&pool, &hours(-1)).await), CHECK_VIOLATION);
    assert_eq!(code(exec(&pool, &hours(0)).await), UNIQUE_VIOLATION); // PK (store, weekday, open_time)

    // media_files: tujuan terbatas, ukuran > 0, kunci objek unik, default privat
    assert_eq!(
        code(exec(&pool, &media(M1, U1, "KTP", "ktp/1.jpg", 1000)).await),
        "OK"
    );
    let is_private: bool =
        sqlx::query_scalar("SELECT is_private FROM media_files WHERE id = $1::uuid")
            .bind(M1)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(is_private, "media privat secara default");
    let m2 = "00000000-0000-0000-0000-0000000000f2";
    assert_eq!(
        code(exec(&pool, &media(m2, U1, "MALWARE", "x/2.jpg", 1000)).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &media(m2, U1, "STORE", "x/2.jpg", 0)).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &media(m2, U1, "STORE", "ktp/1.jpg", 10)).await),
        UNIQUE_VIOLATION
    );
    for (n, purpose) in [
        "KTP",
        "SELFIE",
        "STORE",
        "PRODUCT",
        "DISPUTE_PHOTO",
        "DISPUTE_VIDEO",
        "HANDOVER",
        "DELIVERY_FAIL",
        "AVATAR",
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("00000000-0000-0000-0000-0000000f{n:04x}");
        let key = format!("p/{purpose}.jpg");
        assert_eq!(
            code(exec(&pool, &media(&id, U1, purpose, &key, 5)).await),
            "OK",
            "purpose {purpose}"
        );
    }

    // store_documents
    let doc = |t: &str| {
        format!("INSERT INTO store_documents (id, store_id, doc_type, media_id) VALUES (gen_random_uuid(), '{S1}', '{t}', '{M1}')")
    };
    assert_eq!(code(exec(&pool, &doc("KTP")).await), "OK");
    assert_eq!(code(exec(&pool, &doc("PASSPORT")).await), CHECK_VIOLATION);

    // service_areas: MultiPolygon geography
    let area = "INSERT INTO service_areas (id, name, area) VALUES (gen_random_uuid(), 'Jakarta Selatan', \
                ST_GeogFromText('MULTIPOLYGON(((106.7 -6.3,106.9 -6.3,106.9 -6.1,106.7 -6.1,106.7 -6.3)))'))";
    assert_eq!(code(exec(&pool, area).await), "OK");
    let active: bool = sqlx::query_scalar("SELECT is_active FROM service_areas LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(active);

    // hapus toko menghapus jam buka dan dokumennya
    exec(&pool, &format!("DELETE FROM stores WHERE id = '{S1}'"))
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM store_hours) + (SELECT count(*) FROM store_documents)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn categories_products_images_and_carts(pool: PgPool) {
    migrated(&pool).await;
    exec(&pool, &seller(U1, "+6281234567890")).await.unwrap();
    exec(&pool, &buyer(U2, "+6281234567891")).await.unwrap();
    exec(&pool, &store(S1, U1, "Toko Sayur", "toko-sayur", 3000))
        .await
        .unwrap();

    // kategori: slug unik, induk opsional, default aktif/tidak terlarang
    assert_eq!(code(exec(&pool, &category(C1, "sayur")).await), "OK");
    assert_eq!(
        code(
            exec(
                &pool,
                &category("00000000-0000-0000-0000-0000000000c2", "sayur")
            )
            .await
        ),
        UNIQUE_VIOLATION
    );
    let (active, prohibited): (bool, bool) =
        sqlx::query_as("SELECT is_active, is_prohibited FROM categories WHERE id = $1::uuid")
            .bind(C1)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((active, prohibited), (true, false));

    // produk: harga 100..50.000.000, nama 3..100, stok >= 0, qty_step > 0
    assert_eq!(
        code(exec(&pool, &product(P1, S1, C1, "Bayam", 5000)).await),
        "OK"
    );
    let p = "00000000-0000-0000-0000-0000000000f9";
    assert_eq!(
        code(exec(&pool, &product(p, S1, C1, "Bayam Hijau", 99)).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &product(p, S1, C1, "Bayam Hijau", 100)).await),
        "OK"
    );
    let p2 = "00000000-0000-0000-0000-0000000000fa";
    assert_eq!(
        code(exec(&pool, &product(p2, S1, C1, "Emas Batangan", 50_000_001)).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &product(p2, S1, C1, "Emas Batangan", 50_000_000)).await),
        "OK"
    );
    assert_eq!(
        code(
            exec(
                &pool,
                &product(p2.replace("fa", "fb").as_str(), S1, C1, "Ab", 1000)
            )
            .await
        ),
        CHECK_VIOLATION
    );
    let neg_stock = format!("UPDATE products SET stock = -1 WHERE id = '{P1}'");
    assert_eq!(code(exec(&pool, &neg_stock).await), CHECK_VIOLATION);
    let bad_step = format!("UPDATE products SET qty_step = 0 WHERE id = '{P1}'");
    assert_eq!(code(exec(&pool, &bad_step).await), CHECK_VIOLATION);
    let (status, track, stock): (String, bool, String) = sqlx::query_as(
        "SELECT status::text, track_stock, stock::text FROM products WHERE id = $1::uuid",
    )
    .bind(P1)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (status.as_str(), track, stock.as_str()),
        ("ACTIVE", true, "0.000")
    );

    // gambar produk: sort_order 0..4
    exec(&pool, &media(M1, U1, "PRODUCT", "p/1.jpg", 10))
        .await
        .unwrap();
    let img = |n: i32| {
        format!("INSERT INTO product_images (id, product_id, media_id, sort_order) VALUES (gen_random_uuid(), '{P1}', '{M1}', {n})")
    };
    assert_eq!(code(exec(&pool, &img(4)).await), "OK");
    assert_eq!(code(exec(&pool, &img(5)).await), CHECK_VIOLATION);

    // keranjang: satu per pembeli; qty > 0; catatan <= 100 karakter
    let cart = format!("INSERT INTO carts (id, buyer_id, store_id) VALUES ('00000000-0000-0000-0000-0000000000ca', '{U2}', '{S1}')");
    assert_eq!(code(exec(&pool, &cart).await), "OK");
    let cart2 = format!(
        "INSERT INTO carts (id, buyer_id) VALUES ('00000000-0000-0000-0000-0000000000cb', '{U2}')"
    );
    assert_eq!(code(exec(&pool, &cart2).await), UNIQUE_VIOLATION);
    let item = |qty: &str, note: &str| {
        format!("INSERT INTO cart_items (cart_id, product_id, qty, note) VALUES ('00000000-0000-0000-0000-0000000000ca', '{P1}', {qty}, '{note}')")
    };
    assert_eq!(code(exec(&pool, &item("0", "")).await), CHECK_VIOLATION);
    assert_eq!(
        code(exec(&pool, &item("1.5", &"n".repeat(101))).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &item("1.5", &"n".repeat(100))).await),
        "OK"
    );
    assert_eq!(code(exec(&pool, &item("2", "")).await), UNIQUE_VIOLATION); // PK (cart, product)

    // hapus toko menghapus produknya; hapus pembeli menghapus keranjang
    exec(&pool, &format!("DELETE FROM carts WHERE buyer_id = '{U2}'"))
        .await
        .unwrap();
    exec(&pool, &format!("DELETE FROM stores WHERE id = '{S1}'"))
        .await
        .unwrap();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0, "produk ikut terhapus bersama toko");
}

// ---------------------------------------------------------------------------
// Tugas 1.5: sengketa/refund (0006) dan anti-fraud (0007).
// ---------------------------------------------------------------------------

const FOREIGN_KEY_VIOLATION: &str = "23503";

const DISPUTE_TABLES: [&str; 5] = [
    "disputes",
    "dispute_evidence",
    "dispute_messages",
    "refund_ledger",
    "reviews",
];
const ANTIFRAUD_TABLES: [&str; 4] = [
    "strikes",
    "blacklists",
    "gps_integrity_events",
    "idempotency_keys",
];
const DISPUTE_AFRAUD_INDEXES: [&str; 5] = [
    "disputes_one_open_uq",
    "disputes_queue_idx",
    "refund_open_idx",
    "strikes_user_idx",
    "gie_user_idx",
];

fn dispute(id: &str, order: i32, description: &str, extra_cols: &str, extra_vals: &str) -> String {
    format!(
        "INSERT INTO disputes (id, order_id, opened_by, reason, description, requested_amount, seller_deadline_at{extra_cols}) \
         VALUES ('{id}', '{}', '{}', 'DAMAGED', '{description}', 5000, now() + interval '24 hours'{extra_vals})",
        order_id(order as u32),
        common::BUYER
    )
}

const DS1: &str = "00000000-0000-0000-0000-0000000000d5";
const DS2: &str = "00000000-0000-0000-0000-0000000000d6";

#[sqlx::test(migrations = false)]
async fn c01_dispute_and_antifraud_tables_and_indexes_exist(pool: PgPool) {
    migrated(&pool).await;
    for t in DISPUTE_TABLES.iter().chain(ANTIFRAUD_TABLES.iter()) {
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_name = $1",
        )
        .bind(t)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(n, 1, "tabel {t} harus ada");
    }
    for i in DISPUTE_AFRAUD_INDEXES {
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_indexes WHERE schemaname = 'public' AND indexname = $1",
        )
        .bind(i)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(n, 1, "indeks {i} harus ada");
    }
    for (table, col) in [
        ("disputes", "requested_amount"),
        ("disputes", "decision_amount"),
        ("refund_ledger", "amount"),
    ] {
        let ty: String = sqlx::query_scalar("SELECT data_type FROM information_schema.columns WHERE table_name = $1 AND column_name = $2")
            .bind(table)
            .bind(col)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(ty, "bigint", "{table}.{col} harus BIGINT");
    }
}

#[sqlx::test(migrations = false)]
async fn disputes_constraints_and_one_open_per_order(pool: PgPool) {
    migrated(&pool).await;
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "DELIVERED_PAID")).await.unwrap();

    // deskripsi 10..1000 karakter
    assert_eq!(
        code(exec(&pool, &dispute(DS1, 1, "pendek123", "", "")).await),
        CHECK_VIOLATION
    ); // 9
    assert_eq!(
        code(exec(&pool, &dispute(DS1, 1, &"d".repeat(1001), "", "")).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &dispute(DS1, 1, "barang rusak", "", "")).await),
        "OK"
    );

    let (status, ret): (String, bool) =
        sqlx::query_as("SELECT status::text, return_required FROM disputes WHERE id = $1::uuid")
            .bind(DS1)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((status.as_str(), ret), ("OPEN", false));

    // hanya satu sengketa terbuka per order
    assert_eq!(
        code(exec(&pool, &dispute(DS2, 1, "barang rusak lagi", "", "")).await),
        UNIQUE_VIOLATION
    );
    exec(
        &pool,
        &format!("UPDATE disputes SET status = 'RESOLVED_REFUND' WHERE id = '{DS1}'"),
    )
    .await
    .unwrap();
    assert_eq!(
        code(exec(&pool, &dispute(DS2, 1, "barang rusak lagi", "", "")).await),
        "OK"
    );

    // keputusan terbatas pada nilai yang diizinkan; REFUND_PARTIAL wajib punya nominal
    let set = |sql: &str| format!("UPDATE disputes SET {sql} WHERE id = '{DS2}'");
    assert_eq!(
        code(exec(&pool, &set("decision = 'MAYBE'")).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &set("decision = 'REFUND_PARTIAL'")).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(
            exec(
                &pool,
                &set("decision = 'REFUND_PARTIAL', decision_amount = 2500")
            )
            .await
        ),
        "OK"
    );
    assert_eq!(
        code(exec(&pool, &set("decision_amount = -1")).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &set("requested_amount = -1")).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(
            exec(
                &pool,
                &set("decision = 'REFUND_FULL', decision_amount = NULL")
            )
            .await
        ),
        "OK"
    );

    // order tidak dapat dihapus selama ada sengketa (FK tanpa cascade)
    assert_eq!(
        code(
            exec(
                &pool,
                &format!("DELETE FROM orders WHERE id = '{}'", order_id(1))
            )
            .await
        ),
        FOREIGN_KEY_VIOLATION
    );
}

#[sqlx::test(migrations = false)]
async fn dispute_children_refund_and_reviews(pool: PgPool) {
    migrated(&pool).await;
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "DELIVERED_PAID")).await.unwrap();
    exec(&pool, &order_sql(2, "COMPLETED")).await.unwrap();
    exec(&pool, &dispute(DS1, 1, "barang rusak", "", ""))
        .await
        .unwrap();
    exec(
        &pool,
        &media(
            "00000000-0000-0000-0000-0000000000e1",
            common::BUYER,
            "DISPUTE_PHOTO",
            "d/1.jpg",
            10,
        ),
    )
    .await
    .unwrap();

    // bukti dan pesan ikut terhapus bersama sengketa; pesan 1..1000 karakter
    let evidence = format!(
        "INSERT INTO dispute_evidence (id, dispute_id, submitted_by, media_id, side) \
         VALUES (gen_random_uuid(), '{DS1}', '{}', '00000000-0000-0000-0000-0000000000e1', 'BUYER')",
        common::BUYER
    );
    assert_eq!(code(exec(&pool, &evidence).await), "OK");
    let msg = |len: usize| {
        format!(
            "INSERT INTO dispute_messages (dispute_id, sender_id, sender_role, body) VALUES ('{DS1}', '{}', 'BUYER', '{}')",
            common::BUYER,
            "m".repeat(len)
        )
    };
    assert_eq!(code(exec(&pool, &msg(0)).await), CHECK_VIOLATION);
    assert_eq!(code(exec(&pool, &msg(1001)).await), CHECK_VIOLATION);
    assert_eq!(code(exec(&pool, &msg(1000)).await), "OK");

    // refund_ledger: nominal > 0, satu per sengketa, status awal PENDING
    let refund = |amount: i64| {
        format!(
            "INSERT INTO refund_ledger (id, dispute_id, order_id, buyer_id, store_id, amount, due_at) \
             VALUES (gen_random_uuid(), '{DS1}', '{}', '{}', '{}', {amount}, now() + interval '48 hours')",
            order_id(1),
            common::BUYER,
            common::STORE
        )
    };
    assert_eq!(code(exec(&pool, &refund(0)).await), CHECK_VIOLATION);
    assert_eq!(code(exec(&pool, &refund(5000)).await), "OK");
    assert_eq!(code(exec(&pool, &refund(5000)).await), UNIQUE_VIOLATION);
    let st: String = sqlx::query_scalar("SELECT status::text FROM refund_ledger")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(st, "PENDING");

    // reviews: rating 1..5, komentar <= 500, satu per order
    let review = |order: i32, rating: i32, comment: &str| {
        format!(
            "INSERT INTO reviews (id, order_id, buyer_id, store_id, rating, comment) \
             VALUES (gen_random_uuid(), '{}', '{}', '{}', {rating}, '{comment}')",
            order_id(order as u32),
            common::BUYER,
            common::STORE
        )
    };
    assert_eq!(code(exec(&pool, &review(2, 0, "x")).await), CHECK_VIOLATION);
    assert_eq!(code(exec(&pool, &review(2, 6, "x")).await), CHECK_VIOLATION);
    assert_eq!(
        code(exec(&pool, &review(2, 5, &"k".repeat(501))).await),
        CHECK_VIOLATION
    );
    assert_eq!(code(exec(&pool, &review(2, 5, "mantap")).await), "OK");
    assert_eq!(
        code(exec(&pool, &review(2, 4, "dua kali")).await),
        UNIQUE_VIOLATION
    );
    let hidden: bool = sqlx::query_scalar("SELECT is_hidden FROM reviews")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!hidden);

    // hapus sengketa (setelah refund) menghapus bukti dan pesan
    exec(&pool, "DELETE FROM refund_ledger").await.unwrap();
    exec(&pool, &format!("DELETE FROM disputes WHERE id = '{DS1}'"))
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM dispute_evidence) + (SELECT count(*) FROM dispute_messages)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn antifraud_tables(pool: PgPool) {
    migrated(&pool).await;
    seed_parties(&pool).await;

    // strikes: poin default 1, target enum, kedaluwarsa wajib
    let strike = |target: &str| {
        format!(
            "INSERT INTO strikes (id, target, user_id, code, expires_at, created_by) \
             VALUES (gen_random_uuid(), '{target}', '{}', 'BUYER_NO_SHOW', now() + interval '90 days', 'SYSTEM')",
            common::BUYER
        )
    };
    assert_eq!(code(exec(&pool, &strike("BUYER")).await), "OK");
    assert_eq!(code(exec(&pool, &strike("ADMIN")).await), INVALID_ENUM);
    let points: i16 = sqlx::query_scalar("SELECT points FROM strikes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(points, 1);

    // blacklists: jenis terbatas, (kind, value_hash) unik
    let bl = |kind: &str, hash: &str| {
        format!("INSERT INTO blacklists (id, kind, value_hash, reason) VALUES (gen_random_uuid(), '{kind}', '\\x{hash}', 'penipuan')")
    };
    assert_eq!(code(exec(&pool, &bl("PHONE", "aa")).await), "OK");
    assert_eq!(
        code(exec(&pool, &bl("PHONE", "aa")).await),
        UNIQUE_VIOLATION
    );
    assert_eq!(code(exec(&pool, &bl("IP", "aa")).await), "OK"); // jenis lain, hash sama: boleh
    assert_eq!(code(exec(&pool, &bl("EMAIL", "bb")).await), CHECK_VIOLATION);

    // gps_integrity_events: id berurutan, titik geography, user/device opsional
    let ev = "INSERT INTO gps_integrity_events (user_id, event, point, accuracy_m, detail) \
              VALUES (NULL, 'MOCK_FLAG', ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography, 5.5, '{\"src\":\"test\"}')";
    assert_eq!(code(exec(&pool, ev).await), "OK");
    assert_eq!(code(exec(&pool, ev).await), "OK");
    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM gps_integrity_events ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(ids.len(), 2);
    assert!(ids[0] < ids[1]);

    // idempotency_keys: PK (user_id, endpoint, key)
    let idem = |endpoint: &str| {
        format!(
            "INSERT INTO idempotency_keys (key, user_id, endpoint, request_hash) \
             VALUES ('11111111-1111-1111-1111-111111111111', '{}', '{endpoint}', '\\xcc')",
            common::BUYER
        )
    };
    assert_eq!(code(exec(&pool, &idem("POST /buyer/orders")).await), "OK");
    assert_eq!(
        code(exec(&pool, &idem("POST /buyer/orders")).await),
        UNIQUE_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &idem("POST /buyer/orders/x/disputes")).await),
        "OK"
    );
}
