//! Change platform-foundation, tugas 1.6: notifikasi/job, pengaturan/audit, dan hak role aplikasi
//! (skenario M01 dan M02). Role aplikasi `daridanke_app` dibuat migrasi 0009; tes memakainya lewat
//! `SET ROLE` pada satu koneksi (pool uji berjalan sebagai superuser pemilik skema).

mod common;

use common::*;
use sqlx::migrate::Migrator;
use sqlx::pool::PoolConnection;
use sqlx::{PgPool, Postgres};

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

const INSUFFICIENT_PRIVILEGE: &str = "42501";
const INVALID_ENUM: &str = "22P02";
const FOREIGN_KEY_VIOLATION: &str = "23503";
const APP_ROLE: &str = "daridanke_app";
const ADMIN: &str = "00000000-0000-0000-0000-0000000000ad";

/// Eksekusi pada satu koneksi tertentu (agar `SET ROLE` berlaku).
async fn exec_on(conn: &mut PoolConnection<Postgres>, sql: &str) -> Result<(), sqlx::Error> {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(&mut **conn)
        .await
        .map(|_| ())
}

async fn app_conn(pool: &PgPool) -> PoolConnection<Postgres> {
    let mut conn = pool.acquire().await.unwrap();
    exec_on(&mut conn, &format!("SET ROLE {APP_ROLE}"))
        .await
        .expect("role aplikasi harus ada dan dapat dipakai");
    conn
}

async fn seed_admin(pool: &PgPool) {
    exec(
        pool,
        &format!(
            "INSERT INTO users (id, role, admin_role, email, password_hash, full_name) \
             VALUES ('{ADMIN}', 'ADMIN', 'SUPER_ADMIN', 'ops@example.test', 'argon2id$x', 'Ops')"
        ),
    )
    .await
    .unwrap();
}

#[sqlx::test(migrations = false)]
async fn c01_notification_job_and_settings_tables_exist(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    for t in [
        "wa_templates",
        "notification_outbox",
        "jobs",
        "system_settings",
        "system_settings_history",
        "admin_audit_logs",
    ] {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_name = $1")
            .bind(t)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 1, "tabel {t} harus ada");
    }
    for (idx, needle) in [
        ("outbox_due_idx", "attempts < 8"),
        ("outbox_msgid_idx", "provider_message_id"),
        ("jobs_due_idx", "status = 'PENDING'"),
    ] {
        let def: String = sqlx::query_scalar(
            "SELECT indexdef FROM pg_indexes WHERE schemaname = 'public' AND indexname = $1",
        )
        .bind(idx)
        .fetch_one(&pool)
        .await
        .unwrap_or_else(|_| panic!("indeks {idx} harus ada"));
        assert!(
            def.contains(needle),
            "indeks {idx}: {def:?} harus memuat {needle:?}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn outbox_jobs_and_templates_behaviour(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();

    let outbox = |channel: &str| {
        format!(
            "INSERT INTO notification_outbox (id, channel, to_address, template, params) \
             VALUES (gen_random_uuid(), '{channel}', '+6281200000001', 'order_new', '{{}}')"
        )
    };
    assert_eq!(code(exec(&pool, &outbox("WHATSAPP")).await), "OK");
    assert_eq!(code(exec(&pool, &outbox("TELEGRAM")).await), INVALID_ENUM);
    let (status, attempts, due): (String, i32, bool) = sqlx::query_as(
        "SELECT status::text, attempts, next_attempt_at <= now() FROM notification_outbox",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((status.as_str(), attempts, due), ("QUEUED", 0, true));

    // jobs: status awal PENDING; dedupe_key unik, NULL boleh berulang
    let job = |dedupe: &str| {
        format!(
            "INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) \
             VALUES (gen_random_uuid(), 'AUTO_CANCEL_SELLER_TIMEOUT', now(), '{{}}', {dedupe})"
        )
    };
    assert_eq!(code(exec(&pool, &job("'order:1:timeout'")).await), "OK");
    assert_eq!(
        code(exec(&pool, &job("'order:1:timeout'")).await),
        UNIQUE_VIOLATION
    );
    assert_eq!(code(exec(&pool, &job("NULL")).await), "OK");
    assert_eq!(code(exec(&pool, &job("NULL")).await), "OK");
    let (jstatus, jattempts, locked): (String, i32, bool) =
        sqlx::query_as("SELECT status::text, attempts, locked_at IS NULL FROM jobs WHERE dedupe_key = 'order:1:timeout'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((jstatus.as_str(), jattempts, locked), ("PENDING", 0, true));

    // wa_templates: kategori terbatas, bahasa default id, status Meta default PENDING
    let tpl = |name: &str, category: &str| {
        format!("INSERT INTO wa_templates (name, category, body_preview, variables) VALUES ('{name}', '{category}', 'Halo {{{{1}}}}', '[]')")
    };
    assert_eq!(code(exec(&pool, &tpl("order_new", "UTILITY")).await), "OK");
    assert_eq!(
        code(exec(&pool, &tpl("promo", "SPAM")).await),
        CHECK_VIOLATION
    );
    assert_eq!(
        code(exec(&pool, &tpl("order_new", "UTILITY")).await),
        UNIQUE_VIOLATION
    );
    let (lang, meta, active): (String, String, bool) =
        sqlx::query_as("SELECT language, meta_status, is_active FROM wa_templates")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (lang.as_str(), meta.as_str(), active),
        ("id", "PENDING", true)
    );
}

#[sqlx::test(migrations = false)]
async fn settings_history_and_audit_shape(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_admin(&pool).await;

    let setting = "INSERT INTO system_settings (key, value, description) VALUES ('radius_global_max_m', '10000', 'uji')";
    assert_eq!(code(exec(&pool, setting).await), "OK");
    assert_eq!(code(exec(&pool, setting).await), UNIQUE_VIOLATION); // PK key

    let hist = |by: &str| {
        format!("INSERT INTO system_settings_history (key, old_value, new_value, changed_by) VALUES ('radius_global_max_m', '10000', '8000', '{by}')")
    };
    assert_eq!(code(exec(&pool, &hist(ADMIN)).await), "OK");
    assert_eq!(
        code(exec(&pool, &hist("00000000-0000-0000-0000-00000000ffff")).await),
        FOREIGN_KEY_VIOLATION
    );

    let audit = format!(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason, ip) \
         VALUES ('{ADMIN}', 'SETTING_UPDATE', 'system_settings', 'radius_global_max_m', '10000', '8000', 'uji', '203.0.113.9')"
    );
    assert_eq!(code(exec(&pool, &audit).await), "OK");
    let ip: String = sqlx::query_scalar("SELECT host(ip) FROM admin_audit_logs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(ip, "203.0.113.9");
}

/// platform-foundation-M01: role aplikasi tidak dapat UPDATE/DELETE tabel audit.
#[sqlx::test(migrations = false)]
async fn m01_app_role_cannot_update_or_delete_append_only_tables(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_admin(&pool).await;
    seed_parties(&pool).await;
    exec(&pool, &order_sql(1, "PENDING_SELLER")).await.unwrap();
    let oid = order_id(1);

    // Data awal dibuat oleh pemilik; role aplikasi tetap boleh INSERT (append).
    let audit = format!("INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id) VALUES ('{ADMIN}', 'LOGIN', 'user', 'x')");
    let osh = format!("INSERT INTO order_status_history (order_id, to_status, actor) VALUES ('{oid}', 'PENDING_SELLER', 'SYSTEM')");
    let ssh = format!("INSERT INTO system_settings_history (key, new_value, changed_by) VALUES ('k', '1', '{ADMIN}')");
    let mut app = app_conn(&pool).await;
    for sql in [&audit, &osh, &ssh] {
        assert_eq!(
            code(exec_on(&mut app, sql).await),
            "OK",
            "INSERT harus tetap boleh: {sql}"
        );
    }

    for (table, update, delete) in [
        (
            "admin_audit_logs",
            "UPDATE admin_audit_logs SET action = 'X'",
            "DELETE FROM admin_audit_logs",
        ),
        (
            "order_status_history",
            "UPDATE order_status_history SET reason = 'X'",
            "DELETE FROM order_status_history",
        ),
        (
            "system_settings_history",
            "UPDATE system_settings_history SET key = 'X'",
            "DELETE FROM system_settings_history",
        ),
    ] {
        assert_eq!(
            code(exec_on(&mut app, update).await),
            INSUFFICIENT_PRIVILEGE,
            "UPDATE {table}"
        );
        assert_eq!(
            code(exec_on(&mut app, delete).await),
            INSUFFICIENT_PRIVILEGE,
            "DELETE {table}"
        );
        assert_eq!(
            code(exec_on(&mut app, &format!("TRUNCATE {table}")).await),
            INSUFFICIENT_PRIVILEGE,
            "TRUNCATE {table}"
        );
    }
    exec_on(&mut app, "RESET ROLE").await.unwrap();
    drop(app);

    // Data tidak berubah.
    let n: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM admin_audit_logs WHERE action = 'LOGIN') \
              + (SELECT count(*) FROM order_status_history WHERE reason IS NULL) \
              + (SELECT count(*) FROM system_settings_history WHERE key = 'k')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(n, 3);

    // Kontrol: tanpa REVOKE pada role ini, tabel biasa tetap bisa diubah (penolakan di atas khusus tabel audit).
    let mut app = app_conn(&pool).await;
    assert_eq!(
        code(exec_on(&mut app, "UPDATE users SET full_name = 'Nama Baru Uji'").await),
        "OK"
    );
    assert_eq!(
        code(exec_on(&mut app, "UPDATE system_settings SET value = '1'").await),
        "OK"
    );
    exec_on(&mut app, "RESET ROLE").await.unwrap();
}

/// platform-foundation-M02: role aplikasi tidak punya hak DDL.
#[sqlx::test(migrations = false)]
async fn m02_app_role_has_no_ddl_rights(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    let mut app = app_conn(&pool).await;

    for sql in [
        "DROP TABLE users",
        "DROP TABLE admin_audit_logs",
        "CREATE TABLE evil (id int)",
        "ALTER TABLE users ADD COLUMN evil int",
        "CREATE INDEX evil_idx ON users (full_name)",
        "DROP TYPE order_status CASCADE",
        "CREATE EXTENSION IF NOT EXISTS dblink",
        "DROP TRIGGER orders_transition ON orders",
        "ALTER TABLE orders DISABLE TRIGGER orders_transition",
        "TRUNCATE users CASCADE",
    ] {
        assert_eq!(
            code(exec_on(&mut app, sql).await),
            INSUFFICIENT_PRIVILEGE,
            "{sql}"
        );
    }
    exec_on(&mut app, "RESET ROLE").await.unwrap();
    drop(app);

    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM information_schema.tables WHERE table_name IN ('users','admin_audit_logs') AND table_schema = 'public'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 2, "tabel tetap ada");
}

/// Role aplikasi harus tetap bisa bekerja: DML biasa, urutan BIGSERIAL, dan tabel baru lewat default privileges.
#[sqlx::test(migrations = false)]
async fn app_role_can_do_normal_dml_including_sequences_and_new_tables(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    seed_admin(&pool).await;
    let mut app = app_conn(&pool).await;

    // BIGSERIAL pada tabel audit memakai sequence: perlu USAGE.
    let audit = format!("INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id) VALUES ('{ADMIN}', 'A', 't', '1')");
    assert_eq!(code(exec_on(&mut app, &audit).await), "OK");
    assert_eq!(
        code(
            exec_on(
                &mut app,
                "INSERT INTO categories (id, name, slug) VALUES (gen_random_uuid(), 'X', 'x')"
            )
            .await
        ),
        "OK"
    );
    assert_eq!(
        code(exec_on(&mut app, "DELETE FROM categories").await),
        "OK"
    );
    exec_on(&mut app, "RESET ROLE").await.unwrap();
    drop(app);

    // Tabel yang dibuat migrasi berikutnya otomatis dapat hak DML lewat ALTER DEFAULT PRIVILEGES.
    exec(&pool, "CREATE TABLE future_table (id int)")
        .await
        .unwrap();
    let mut app = app_conn(&pool).await;
    assert_eq!(
        code(exec_on(&mut app, "INSERT INTO future_table VALUES (1)").await),
        "OK"
    );
    exec_on(&mut app, "RESET ROLE").await.unwrap();
}
