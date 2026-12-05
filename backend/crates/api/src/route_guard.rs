//! Lint "route guard" (FRD §2.3 L6): setiap rute di grup `/buyer`, `/seller`, `/admin`, dan `/me` harus
//! punya handler yang menerima extractor autentikasi. Mengurai `app.rs` dan sumber handler secara teks
//! (tanpa dependensi tambahan); handler yang tidak dapat ditemukan dianggap pelanggaran (gagal tertutup).

use std::fmt;

/// Nama extractor yang dianggap guard.
pub const GUARDS: [&str; 7] = [
    "Authenticated",
    "AnyAuth",
    "AuthBuyer",
    "AuthSeller",
    "AuthAdmin",
    "VerifiedPhone",
    "SellerGpsGuard",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub route: String,
    pub handler: String,
    pub reason: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "rute {} (handler {}): {}",
            self.route, self.handler, self.reason
        )
    }
}

fn is_protected(path: &str) -> bool {
    ["/buyer", "/seller", "/admin", "/me"]
        .iter()
        .any(|p| path == *p || path.starts_with(&format!("{p}/")))
}

/// Pasangan (path, isi argumen) untuk setiap `.route("path", ...)` dengan kurung seimbang.
fn route_calls(src: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut rest = src;
    while let Some(i) = rest.find(".route(\"") {
        let after = &rest[i + ".route(\"".len()..];
        let Some(q) = after.find('"') else { break };
        let path = after[..q].to_owned();
        let mut depth = 1i32;
        let mut end = None;
        for (k, c) in after[q..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(q + k);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        out.push((path, after[q + 1..end].to_owned()));
        rest = &after[end..];
    }
    out
}

/// Referensi `modul::fungsi` di dalam ekspresi rute.
fn handler_refs(expr: &str) -> Vec<String> {
    let mut out = vec![];
    for tok in expr.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')) {
        if let Some((m, f)) = tok.split_once("::") {
            if !m.is_empty() && !f.is_empty() && !f.contains(':') && m != "routes" && m != "axum" {
                out.push(format!("{m}::{f}"));
            } else if m == "routes" && !f.is_empty() && !f.contains(':') {
                out.push(format!("routes::{f}"));
            }
        }
    }
    out
}

fn signature<'a>(src: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("fn {name}(");
    let i = src.find(&needle)?;
    let tail = &src[i..];
    Some(&tail[..tail.find('{').unwrap_or(tail.len())])
}

fn has_guard(sig: &str) -> bool {
    sig.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| GUARDS.contains(&w))
}

/// `modules`: (nama modul di `routes/`, isi berkas). `app_rs`: isi `app.rs`.
pub fn lint(app_rs: &str, modules: &[(&str, &str)]) -> Vec<Violation> {
    let mut found = vec![];
    for (path, expr) in route_calls(app_rs) {
        if !is_protected(&path) {
            continue;
        }
        for h in handler_refs(&expr) {
            let (m, f) = h.split_once("::").unwrap_or(("", &h));
            let ok = modules
                .iter()
                .find(|(name, _)| *name == m)
                .and_then(|(_, src)| signature(src, f))
                .map(has_guard);
            let reason = match ok {
                Some(true) => continue,
                Some(false) => "handler tanpa extractor autentikasi (AuthBuyer/AuthSeller/AuthAdmin/Authenticated)",
                None => "handler tidak ditemukan di sumber, tidak dapat diverifikasi",
            };
            found.push(Violation {
                route: path.clone(),
                handler: h,
                reason: reason.to_owned(),
            });
        }
    }
    found
}

/// Memindai repo: `crates/api/src/app.rs` dan semua `crates/api/src/routes/*.rs` (`manifest_dir` = direktori crate `api`).
pub fn lint_repo(manifest_dir: &str) -> Vec<Violation> {
    let base = std::path::Path::new(manifest_dir).join("src");
    let app = std::fs::read_to_string(base.join("app.rs")).unwrap_or_default();
    let mut owned: Vec<(String, String)> = vec![];
    if let Ok(dir) = std::fs::read_dir(base.join("routes")) {
        for e in dir.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "rs") {
                if let (Some(stem), Ok(src)) = (p.file_stem(), std::fs::read_to_string(&p)) {
                    let name = stem.to_string_lossy().into_owned();
                    // `routes/mod.rs` diacu sebagai `routes::fungsi`.
                    owned.push((if name == "mod" { "routes".into() } else { name }, src));
                }
            }
        }
    }
    let modules: Vec<(&str, &str)> = owned
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    lint(&app, &modules)
}
