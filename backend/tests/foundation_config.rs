//! Change platform-foundation, tugas 4.3: konfigurasi dari lingkungan dan mode proses (N10).

use std::process::{Command, Output};
use std::time::Duration;

fn run(args: &[&str], env: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_api"))
        .args(args)
        .env_clear()
        .envs(env.iter().copied())
        .output()
        .expect("binary api")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// platform-foundation-N10: tanpa DATABASE_URL proses berhenti dan menyebut nama variabel.
#[test]
fn n10_missing_database_url_stops_and_names_the_variable() {
    for mode in ["api", "worker", "all"] {
        let out = run(&["--mode", mode], &[("PASSWORD_PEPPER", "x")]);
        assert!(!out.status.success(), "mode {mode} harus berhenti");
        assert!(
            stderr(&out).contains("DATABASE_URL"),
            "mode {mode}: {}",
            stderr(&out)
        );
    }
}

/// Rahasia tidak punya default: tanpa PASSWORD_PEPPER proses berhenti (bukan memakai nilai bawaan).
#[test]
fn n10_missing_secret_has_no_default() {
    let out = run(
        &["--mode", "api"],
        &[("DATABASE_URL", "postgres://x:x@127.0.0.1:1/x")],
    );
    assert!(!out.status.success());
    assert!(stderr(&out).contains("PASSWORD_PEPPER"), "{}", stderr(&out));
}

/// Nilai kosong sama dengan hilang.
#[test]
fn n10_empty_value_counts_as_missing() {
    let out = run(
        &["--mode", "api"],
        &[("DATABASE_URL", ""), ("PASSWORD_PEPPER", "x")],
    );
    assert!(!out.status.success());
    assert!(stderr(&out).contains("DATABASE_URL"));
}

/// BIND_ADDR tidak valid dilaporkan dengan nama variabel.
#[test]
fn n10_invalid_bind_addr_names_the_variable() {
    let out = run(
        &["--mode", "api"],
        &[
            ("DATABASE_URL", "postgres://x:x@127.0.0.1:1/x"),
            ("PASSWORD_PEPPER", "x"),
            ("BIND_ADDR", "bukan-alamat"),
        ],
    );
    assert!(!out.status.success());
    assert!(stderr(&out).contains("BIND_ADDR"));
}

/// `--mode worker` memproses job tanpa membuka port HTTP; berhenti bersih pada SIGTERM-setara (kill).
#[test]
fn worker_mode_does_not_listen_on_http() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let db = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let mut child = Command::new(env!("CARGO_BIN_EXE_api"))
        .args(["--mode", "worker"])
        .env_clear()
        .env("DATABASE_URL", db)
        .env("PASSWORD_PEPPER", "x")
        .env("BIND_ADDR", format!("127.0.0.1:{port}"))
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        child.try_wait().unwrap().is_none(),
        "worker harus tetap berjalan"
    );
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err(),
        "mode worker tidak boleh membuka port HTTP"
    );
    child.kill().unwrap();
    child.wait().unwrap();
}

/// Mode HTTP tanpa rahasia auth berhenti dan menyebut variabelnya; `OTP_TEST_CODE` ditolak di produksi.
#[test]
fn auth_secrets_are_required_for_http_and_test_code_rejected_in_prod() {
    let base = [
        ("DATABASE_URL", "postgres://x:x@127.0.0.1:1/x"),
        ("PASSWORD_PEPPER", "x"),
    ];
    let out = run(&["--mode", "api"], &base);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("OTP_HMAC_SECRET"), "{}", stderr(&out));

    let mut env = base.to_vec();
    env.extend([
        ("OTP_HMAC_SECRET", "s"),
        ("OTP_TEST_CODE", "123456"),
        ("APP_ENV", "prod"),
        (
            "JWT_SIGNING_KEYS",
            "k1:BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=",
        ),
        ("JWT_CURRENT_KID", "k1"),
        ("KEK_KEYS", "1:BQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQU="),
        ("KEK_CURRENT", "1"),
    ]);
    let out = run(&["--mode", "api"], &env);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("OTP_TEST_CODE"), "{}", stderr(&out));
}
