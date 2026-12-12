//! Kode pesanan: `DDK-YYYYMMDD-XXXX` (4 hex acak, huruf besar) dan `short_code` 8 karakter base32 acak.
//! Fungsi murni: byte acak disuplai pemanggil; bentrok ditangani pemanggil (ulang dengan byte baru).

use chrono::NaiveDate;

const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn order_code(date_utc: NaiveDate, rnd: [u8; 2]) -> String {
    format!(
        "DDK-{}-{:02X}{:02X}",
        date_utc.format("%Y%m%d"),
        rnd[0],
        rnd[1]
    )
}

pub fn short_code(rnd: [u8; 5]) -> String {
    // 5 byte = 40 bit = 8 simbol base32
    let n = rnd.iter().fold(0u64, |a, b| (a << 8) | u64::from(*b));
    (0..8)
        .rev()
        .map(|i| BASE32[((n >> (i * 5)) & 31) as usize] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_kode_pesanan() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        assert_eq!(order_code(d, [0xA1, 0x0F]), "DDK-20261206-A10F");
    }

    #[test]
    fn short_code_delapan_base32() {
        let s = short_code([0xFF; 5]);
        assert_eq!(s, "77777777");
        let z = short_code([0; 5]);
        assert_eq!(z, "AAAAAAAA");
        assert_eq!(short_code([1, 2, 3, 4, 5]).len(), 8);
        assert!(short_code([9, 8, 7, 6, 5])
            .bytes()
            .all(|b| BASE32.contains(&b)));
    }

    #[test]
    fn byte_beda_kode_beda() {
        assert_ne!(short_code([1, 2, 3, 4, 5]), short_code([1, 2, 3, 4, 6]));
    }
}
