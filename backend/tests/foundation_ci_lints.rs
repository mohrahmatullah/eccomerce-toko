//! Change platform-foundation, tugas 5.2: lint CI (M06 SQL tanpa penyambungan string, M09 kontrak tidak usang).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn backend_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn lint(dir: &Path) -> Output {
    Command::new("python3")
        .arg(backend_dir().join("scripts/sql_concat_lint.py"))
        .arg(dir)
        .output()
        .expect("python3 tersedia")
}

fn out(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn fixture(name: &str, body: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sqllint-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("crates/x/src")).unwrap();
    std::fs::write(dir.join("crates/x/src/bad.rs"), body).unwrap();
    dir
}

/// platform-foundation-M06: `format!("SELECT ... {}", input)` ke `sqlx::query` membuat lint gagal + file:baris.
#[test]
fn m06_format_built_sql_fails_and_reports_file_and_line() {
    let dir = fixture(
        "fmt",
        "fn f(pool: &PgPool, input: &str) {\n    let q = format!(\"SELECT * FROM users WHERE name = '{}'\", input);\n    sqlx::query(&q);\n}\n",
    );
    let o = lint(&dir);
    assert!(!o.status.success(), "lint harus gagal: {}", out(&o));
    let text = out(&o);
    assert!(
        text.contains("bad.rs:2"),
        "harus menyebut file dan baris: {text}"
    );
}

#[test]
fn m06_multiline_format_and_inline_placeholder_are_caught() {
    let dir = fixture(
        "multi",
        "fn f(id: &str) {\n    let q = format!(\n        \"DELETE FROM orders WHERE id = {id}\"\n    );\n}\n",
    );
    assert!(!lint(&dir).status.success());
}

#[test]
fn m06_string_concatenation_and_assert_sql_safe_are_caught() {
    let concat = fixture(
        "concat",
        "fn f(n: &str) {\n    let q = \"SELECT * FROM t WHERE a = \".to_owned() + n;\n}\n",
    );
    assert!(
        !lint(&concat).status.success(),
        "penyambungan '+' harus tertangkap"
    );
    let assert_safe = fixture(
        "safe",
        "fn f(q: String) {\n    sqlx::query(sqlx::AssertSqlSafe(q));\n}\n",
    );
    assert!(
        !lint(&assert_safe).status.success(),
        "AssertSqlSafe di kode produksi dilarang"
    );
}

#[test]
fn m06_clean_code_and_non_sql_format_pass() {
    let dir = fixture(
        "ok",
        "fn f(id: &str) {\n    let k = format!(\"cfg:{id}\");\n    sqlx::query(\"SELECT 1 FROM t WHERE id = $1\").bind(id);\n    let msg = format!(\"Update gagal untuk {id}\");\n}\n",
    );
    let o = lint(&dir);
    assert!(o.status.success(), "{}", out(&o));
}

/// Kode produksi saat ini bersih; `backend/tests/` (fixture) dikecualikan.
#[test]
fn m06_repository_source_is_clean() {
    let o = lint(&backend_dir());
    assert!(o.status.success(), "{}", out(&o));
}

/// Pembanding kontrak: mengembalikan baris pertama yang berbeda, atau None bila sama.
fn first_difference(expected: &str, actual: &str) -> Option<String> {
    let (mut e, mut a) = (expected.lines(), actual.lines());
    let mut n = 0;
    loop {
        n += 1;
        match (e.next(), a.next()) {
            (None, None) => return None,
            (x, y) if x == y => continue,
            (x, y) => {
                return Some(format!(
                    "baris {n}: berkas={:?} generator={:?}",
                    x.unwrap_or("<habis>"),
                    y.unwrap_or("<habis>")
                ))
            }
        }
    }
}

/// platform-foundation-M09: `openapi/openapi.json` harus sama dengan keluaran generator; usang -> gagal dengan selisih.
#[test]
fn m09_committed_openapi_matches_generator() {
    let path = backend_dir().join("../openapi/openapi.json");
    let committed = std::fs::read_to_string(&path).expect("openapi/openapi.json ada");
    let generated = api::openapi::json();
    if let Some(diff) = first_difference(&committed, &generated) {
        panic!("openapi/openapi.json usang; jalankan `cargo run -p api -- openapi > openapi/openapi.json`. {diff}");
    }
}

#[test]
fn m09_stale_contract_is_detected_with_the_difference() {
    let generated = api::openapi::json();
    let stale = generated.replace("\"GeoPoint\"", "\"GeoPointLama\"");
    let diff = first_difference(&stale, &generated).expect("selisih harus terdeteksi");
    assert!(diff.contains("GeoPoint"), "{diff}");
    assert!(first_difference(&generated, &generated).is_none());
}
