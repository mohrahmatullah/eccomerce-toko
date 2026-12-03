//! Change platform-foundation, tugas 1.8: CLI `admin:create` (skenario N02).
//! Menguji pustaka `cli` langsung dan binary `api admin:create` end-to-end.

use sqlx::migrate::Migrator;
use sqlx::PgPool;
use std::process::{Command, Output};

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

const PEPPER: &[u8] = b"pepper-uji-bukan-rahasia";
const PASSWORD: &str = "kata-sandi-uji-1";

fn db_url(pool: &PgPool) -> String {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let name = pool
        .connect_options()
        .get_database()
        .expect("nama database uji")
        .to_owned();
    let (head, _) = base.rsplit_once('/').unwrap();
    format!("{head}/{name}")
}

fn run_cli(pool: &PgPool, email: &str, extra_env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_api"));
    cmd.args(["admin:create", "--email", email])
        .env_clear()
        .env("DATABASE_URL", db_url(pool))
        .env("PASSWORD_PEPPER", "pepper-uji-bukan-rahasia")
        .env("ADMIN_PASSWORD", PASSWORD);
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    cmd.output().expect("jalankan binary api")
}

async fn admin_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM users WHERE role = 'ADMIN'")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn creates_super_admin_with_argon2id_hash(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    let id = cli::admin_create(&pool, PEPPER, "ops@example.test", "Ops Pertama", PASSWORD)
        .await
        .unwrap();

    let (role, admin_role, status, totp, email, hash): (String, String, String, bool, String, String) = sqlx::query_as(
        "SELECT role::text, admin_role::text, status::text, totp_enabled, email::text, password_hash FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (role.as_str(), admin_role.as_str(), status.as_str(), totp),
        ("ADMIN", "SUPER_ADMIN", "ACTIVE", false)
    );
    assert_eq!(email, "ops@example.test");

    // SEC-01: argon2id m=64MB, t=3, p=1; password tidak tersimpan polos
    assert!(
        hash.starts_with("$argon2id$v=19$m=65536,t=3,p=1$"),
        "hash: {hash}"
    );
    assert!(!hash.contains(PASSWORD));
    assert!(
        cli::verify_password(PEPPER, &hash, PASSWORD),
        "password benar harus lolos dengan pepper yang sama"
    );
    assert!(
        !cli::verify_password(PEPPER, &hash, "salah-total-1"),
        "password salah ditolak"
    );
    assert!(
        !cli::verify_password(b"pepper-lain", &hash, PASSWORD),
        "pepper berbeda ditolak"
    );
}

/// platform-foundation-N02: membuat dua kali dengan email sama ditolak `ALREADY_EXISTS`.
#[sqlx::test(migrations = false)]
async fn n02_second_create_with_same_email_is_already_exists(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    cli::admin_create(&pool, PEPPER, "ops@example.test", "Ops", PASSWORD)
        .await
        .unwrap();

    let err = cli::admin_create(&pool, PEPPER, "ops@example.test", "Ops Lagi", PASSWORD)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "ALREADY_EXISTS");
    // email dibandingkan tanpa membedakan huruf besar/kecil
    let err = cli::admin_create(&pool, PEPPER, "OPS@Example.TEST", "Ops", PASSWORD)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "ALREADY_EXISTS");
    assert_eq!(admin_count(&pool).await, 1, "tetap satu admin");
}

#[sqlx::test(migrations = false)]
async fn rejects_invalid_email_and_weak_password(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    for email in ["", "tanpa-at", "a@b", "spasi @example.test"] {
        let err = cli::admin_create(&pool, PEPPER, email, "Ops", PASSWORD)
            .await
            .unwrap_err();
        assert_eq!(err.code(), "VALIDATION_ERROR", "email {email:?}");
    }
    let err = cli::admin_create(&pool, PEPPER, "ops@example.test", "Ops", "pendek7")
        .await
        .unwrap_err();
    assert_eq!(err.code(), "VALIDATION_ERROR", "password < 8 karakter");
    let err = cli::admin_create(&pool, PEPPER, "ops@example.test", "O", PASSWORD)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "VALIDATION_ERROR", "nama < 2 karakter");
    assert_eq!(admin_count(&pool).await, 0, "tidak ada akun dibuat");
}

#[sqlx::test(migrations = false)]
async fn binary_creates_admin_then_refuses_duplicate(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();

    let first = run_cli(&pool, "bin@example.test", &[]);
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(admin_count(&pool).await, 1);
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert!(!stdout.contains(PASSWORD), "password tidak boleh dicetak");

    let second = run_cli(&pool, "bin@example.test", &[]);
    assert!(!second.status.success());
    assert!(String::from_utf8_lossy(&second.stderr).contains("ALREADY_EXISTS"));
    assert_eq!(admin_count(&pool).await, 1);

    // tanpa pepper: berhenti dan menyebut nama variabel
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_api"));
    let no_pepper = cmd
        .args(["admin:create", "--email", "x@example.test"])
        .env_clear()
        .env("DATABASE_URL", db_url(&pool))
        .env("ADMIN_PASSWORD", PASSWORD)
        .output()
        .unwrap();
    assert!(!no_pepper.status.success());
    assert!(String::from_utf8_lossy(&no_pepper.stderr).contains("PASSWORD_PEPPER"));
    assert_eq!(admin_count(&pool).await, 1);
}
