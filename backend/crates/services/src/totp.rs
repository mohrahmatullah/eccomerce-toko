//! TOTP RFC 6238 (SHA-1, 6 digit, langkah 30 dtk) yang kompatibel dengan aplikasi autentikator, dan base32 RFC 4648.

use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;

pub const STEP_SECS: i64 = 30;
pub const DIGITS: u32 = 6;
/// Toleransi selisih jam: satu langkah sebelum dan sesudah.
pub const SKEW_STEPS: i64 = 1;

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    let (mut buf, mut bits) = (0u32, 0u32);
    for &b in data {
        buf = (buf << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            out.push(char::from(ALPHABET[((buf >> (bits - 5)) & 31) as usize]));
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(char::from(ALPHABET[((buf << (5 - bits)) & 31) as usize]));
    }
    out
}

/// HOTP (RFC 4226) untuk penghitung `counter`.
pub fn hotp(secret: &[u8], counter: u64) -> u32 {
    let mut mac =
        <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("HMAC menerima kunci apa pun");
    mac.update(&counter.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let off = (h[h.len() - 1] & 0x0f) as usize;
    let bin = (u32::from(h[off] & 0x7f) << 24)
        | (u32::from(h[off + 1]) << 16)
        | (u32::from(h[off + 2]) << 8)
        | u32::from(h[off + 3]);
    bin % 10u32.pow(DIGITS)
}

pub fn totp_at(secret: &[u8], unix: i64) -> String {
    let step = u64::try_from(unix.div_euclid(STEP_SECS)).unwrap_or(0);
    format!("{:06}", hotp(secret, step))
}

/// Langkah TOTP yang cocok dengan `code` dalam jendela toleransi, atau `None`. Perbandingan waktu-konstan per kandidat.
pub fn matching_step(secret: &[u8], code: &str, unix: i64) -> Option<i64> {
    use subtle::ConstantTimeEq;
    let now_step = unix.div_euclid(STEP_SECS);
    let mut found = None;
    for delta in -SKEW_STEPS..=SKEW_STEPS {
        let step = now_step + delta;
        let expected = format!("{:06}", hotp(secret, u64::try_from(step).unwrap_or(0)));
        if bool::from(expected.as_bytes().ct_eq(code.as_bytes())) {
            found = Some(step);
        }
    }
    found
}

/// URI `otpauth://` untuk QR/aplikasi autentikator.
pub fn otpauth_uri(issuer: &str, account: &str, secret_b32: &str) -> String {
    format!("otpauth://totp/{issuer}:{account}?secret={secret_b32}&issuer={issuer}&algorithm=SHA1&digits=6&period=30")
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vektor uji RFC 6238 (rahasia ASCII "12345678901234567890", SHA-1, 8 digit) diperkecil ke 6 digit.
    #[test]
    fn rfc6238_vectors() {
        let secret = b"12345678901234567890";
        for (t, expected) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
        ] {
            assert_eq!(totp_at(secret, t), expected, "t={t}");
        }
    }

    #[test]
    fn base32_matches_rfc4648() {
        assert_eq!(base32_encode(b"foobar"), "MZXW6YTBOI");
        assert_eq!(base32_encode(b"fooba"), "MZXW6YTB");
        assert_eq!(base32_encode(b""), "");
    }

    #[test]
    fn skew_window_and_rejects_wrong() {
        let s = b"12345678901234567890";
        let code = totp_at(s, 1_000_000);
        assert_eq!(matching_step(s, &code, 1_000_000), Some(1_000_000 / 30));
        assert_eq!(
            matching_step(s, &code, 1_000_000 + 30),
            Some(1_000_000 / 30)
        );
        assert_eq!(matching_step(s, &code, 1_000_000 + 95), None);
        assert_eq!(matching_step(s, "000000x", 1_000_000), None);
    }
}
