//! PIN serah-terima: format, payload QR, dan kebijakan lockout. Pembangkit acak, argon2id dan AES-GCM
//! ada di `services::handover_pin` (domain tetap tanpa I/O).

pub const PIN_LEN: usize = 6;
pub const MAX_ATTEMPTS: i32 = 5;
pub const LOCKOUT_MIN: i64 = 30;
const QR_PREFIX: &str = "ddk-pin:v1:";

/// Tepat 6 digit ASCII.
pub fn is_valid_format(pin: &str) -> bool {
    pin.len() == PIN_LEN && pin.bytes().all(|b| b.is_ascii_digit())
}

/// Angka 0..=999_999 -> 6 digit berawalan nol.
pub fn format_pin(n: u32) -> String {
    format!("{:06}", n % 1_000_000)
}

/// Isi QR yang dipindai penjual: setara input PIN manual.
pub fn qr_payload(order_id: &str, pin: &str) -> String {
    format!("{QR_PREFIX}{order_id}:{pin}")
}

/// PIN dari payload QR milik pesanan ini; `None` bila bentuk atau pesanan salah.
pub fn pin_from_qr(order_id: &str, payload: &str) -> Option<String> {
    let rest = payload.strip_prefix(QR_PREFIX)?;
    let (id, pin) = rest.rsplit_once(':')?;
    (id == order_id && is_valid_format(pin)).then(|| pin.to_owned())
}

/// Sisa percobaan setelah `attempts` salah.
pub fn attempts_left(attempts: i32) -> i32 {
    (MAX_ATTEMPTS - attempts).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rules() {
        assert!(is_valid_format("012345"));
        assert!(!is_valid_format("12ab"));
        assert!(!is_valid_format("1234567"));
        assert!(!is_valid_format("12345"));
        assert_eq!(format_pin(42), "000042");
        assert_eq!(format_pin(1_000_001), "000001");
    }

    #[test]
    fn qr_roundtrip_and_wrong_order() {
        let q = qr_payload("abc", "123456");
        assert_eq!(pin_from_qr("abc", &q).as_deref(), Some("123456"));
        assert_eq!(pin_from_qr("xyz", &q), None);
        assert_eq!(pin_from_qr("abc", "ddk-pin:v1:abc:12"), None);
        assert_eq!(pin_from_qr("abc", "123456"), None);
    }

    #[test]
    fn attempts_counter() {
        assert_eq!(attempts_left(0), 5);
        assert_eq!(attempts_left(4), 1);
        assert_eq!(attempts_left(9), 0);
    }
}
