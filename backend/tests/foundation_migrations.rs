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
