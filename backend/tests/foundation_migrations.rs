//! Change platform-foundation, tugas 1.1: skenario C01 dan E01.
//! Butuh Postgres 16 + PostGIS (`docker compose -f infra/docker-compose.yml up -d`) dan
//! `DATABASE_URL=postgres://daridanke:daridanke@localhost:5433/daridanke`.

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
    ("notif_channel", &["WHATSAPP", "FCM", "SMS"]),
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
