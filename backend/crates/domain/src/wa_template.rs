//! Template WhatsApp: render `{{n}}`, validasi jumlah variabel, format Rupiah dan jarak, dan pemindaian
//! parameter terlarang (PIN, token, nomor telepon; FRD SYS-02). Murni, tanpa I/O.

/// Nomor placeholder terbesar di `body` (`{{9}}` -> 9); 0 bila tidak ada.
pub fn max_placeholder(body: &str) -> usize {
    placeholders(body).into_iter().max().unwrap_or(0)
}

fn placeholders(body: &str) -> Vec<usize> {
    let mut out = vec![];
    let mut rest = body;
    while let Some(i) = rest.find("{{") {
        let after = &rest[i + 2..];
        let Some(j) = after.find("}}") else { break };
        if let Ok(n) = after[..j].trim().parse::<usize>() {
            out.push(n);
        }
        rest = &after[j + 2..];
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    #[error("Variabel template tidak sesuai.")]
    VariableMismatch,
}

/// Placeholder harus `{{1}}`..`{{n}}` dengan n <= jumlah variabel, tanpa `{{0}}`.
pub fn validate(body: &str, var_count: usize) -> Result<(), TemplateError> {
    if placeholders(body).iter().any(|&n| n == 0 || n > var_count) {
        return Err(TemplateError::VariableMismatch);
    }
    Ok(())
}

/// Ganti `{{n}}` dengan `values[n-1]` (kosong bila tidak ada).
pub fn render(body: &str, values: &[String]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        match after.find("}}") {
            Some(j) => {
                match after[..j].trim().parse::<usize>() {
                    Ok(n) if n >= 1 => out.push_str(values.get(n - 1).map_or("", String::as_str)),
                    _ => out.push_str(&rest[i..i + 2 + j + 2]),
                }
                rest = &after[j + 2..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// `30000` -> `Rp30.000` (JSON integer Rupiah, FRD §0).
pub fn rupiah(amount: i64) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(c);
    }
    format!("{}Rp{grouped}", if amount < 0 { "-" } else { "" })
}

/// `1200` m -> `1,2` (satu desimal, koma id-ID).
pub fn km(distance_m: i32) -> String {
    let tenths = (i64::from(distance_m) + 50) / 100;
    format!("{},{}", tenths / 10, tenths % 10)
}

const FORBIDDEN_KEYS: [&str; 6] = ["pin", "token", "phone", "telepon", "nomor", "password"];

/// `Err(alasan)` bila `params` memuat kunci terlarang atau nilai berbentuk nomor telepon / PIN.
pub fn scan_params(params: &serde_json::Value) -> Result<(), String> {
    match params {
        serde_json::Value::Object(m) => {
            for (k, v) in m {
                let lk = k.to_ascii_lowercase();
                if FORBIDDEN_KEYS.iter().any(|f| lk.contains(f)) {
                    return Err(format!("kunci terlarang: {k}"));
                }
                scan_params(v)?;
            }
            Ok(())
        }
        serde_json::Value::Array(a) => a.iter().try_for_each(scan_params),
        serde_json::Value::String(s) => {
            if !is_uuid(s) && looks_like_phone(s) {
                Err("nilai berbentuk nomor telepon".to_owned())
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

/// UUID (`order_id`): grup hex 12 karakter bisa seluruhnya angka, bukan nomor telepon.
fn is_uuid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == 5
        && [8, 4, 4, 4, 12]
            .iter()
            .zip(&parts)
            .all(|(n, p)| p.len() == *n)
        && s.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
}

/// Nomor/PIN panjang: deretan >= 9 angka tanpa pemisah, atau potongan bernomor telepon (`+62…`, `62…`,
/// `08…`, spasi/tanda hubung diabaikan). Kode pesanan `DDK-20261202-7F3A` tidak terkena.
fn looks_like_phone(s: &str) -> bool {
    let mut run = 0;
    for c in s.chars() {
        run = if c.is_ascii_digit() { run + 1 } else { 0 };
        if run >= 9 {
            return true;
        }
    }
    let mut seg = String::new();
    let check = |seg: &str| {
        let t: String = seg.chars().filter(|c| !matches!(c, ' ' | '-')).collect();
        let digits = t.chars().filter(char::is_ascii_digit).count();
        digits >= 9 && (t.starts_with("+62") || t.starts_with("62") || t.starts_with("08"))
    };
    for c in s.chars().chain(std::iter::once('x')) {
        if c.is_ascii_digit() || matches!(c, '+' | ' ' | '-') {
            seg.push(c);
        } else {
            if check(seg.trim_matches(|c| c == ' ' || c == '-')) {
                return true;
            }
            seg.clear();
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn render_and_validate() {
        assert_eq!(
            render("A {{1}} B {{2}}", &["x".into(), "y".into()]),
            "A x B y"
        );
        assert_eq!(render("{{3}}!", &["x".into()]), "!");
        assert_eq!(max_placeholder("{{1}} {{9}}"), 9);
        assert!(validate("{{1}} {{2}}", 2).is_ok());
        assert_eq!(validate("{{9}}", 7), Err(TemplateError::VariableMismatch));
        assert_eq!(validate("{{0}}", 7), Err(TemplateError::VariableMismatch));
    }

    #[test]
    fn money_and_distance_formats() {
        assert_eq!(rupiah(30000), "Rp30.000");
        assert_eq!(rupiah(1_250_500), "Rp1.250.500");
        assert_eq!(rupiah(900), "Rp900");
        assert_eq!(km(1200), "1,2");
        assert_eq!(km(1000), "1,0");
        assert_eq!(km(1249), "1,2");
    }

    #[test]
    fn scan_rejects_pin_phone_and_token() {
        assert!(scan_params(&json!({"kode_pesanan":"DDK-20261202-7F3A","tautan":"https://app.daridanke.id/o/AbC123"})).is_ok());
        assert!(scan_params(&json!({"pin":"482915"})).is_err());
        assert!(scan_params(&json!({"x":{"handover_token":"a"}})).is_err());
        assert!(scan_params(&json!({"catatan":"hubungi 0812 3456 7890"})).is_err());
        assert!(scan_params(&json!({"catatan":"+6281234567890"})).is_err());
        assert!(scan_params(&json!({"jumlah_item":"3"})).is_ok());
        assert!(scan_params(&json!({"order_id":"00000000-0000-0000-0001-000000000001"})).is_ok());
    }
}
