//! Harga: `line_total = unit_price × qty`, qty `NUMERIC(8,3)` dipegang sebagai milli-unit (bilangan bulat),
//! Rupiah `BIGINT`, tanpa float. Pembulatan setengah ke atas per baris.

/// qty milli-unit (1,5 kg = 1500).
pub fn line_total(unit_price: i64, qty_milli: i64) -> i64 {
    // (price × milli + 500) / 1000, setengah ke atas; i128 menghindari luapan.
    ((i128::from(unit_price) * i128::from(qty_milli) + 500) / 1000) as i64
}

pub fn subtotal(lines: &[i64]) -> i64 {
    lines.iter().sum()
}

pub fn total(subtotal: i64, delivery_fee: i64) -> i64 {
    subtotal + delivery_fee
}

/// Teks desimal `NUMERIC` ("1.500", "2") -> milli-unit; `None` bila lebih dari 3 desimal atau bukan angka.
pub fn parse_qty_milli(s: &str) -> Option<i64> {
    let (int, frac) = s.split_once('.').unwrap_or((s, ""));
    if int.is_empty() || frac.len() > 3 || !int.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let f = format!("{frac:0<3}");
    Some(int.parse::<i64>().ok()? * 1000 + f.parse::<i64>().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kg_satu_setengah() {
        assert_eq!(line_total(18_000, 1_500), 27_000);
    }

    #[test]
    fn pembulatan_setengah_ke_atas() {
        assert_eq!(line_total(1_001, 500), 501); // 500,5 -> 501
        assert_eq!(line_total(999, 500), 500); // 499,5 -> 500
        assert_eq!(line_total(1_000, 1), 1);
        assert_eq!(line_total(100, 1), 0); // 0,1 -> 0
    }

    #[test]
    fn total_dan_subtotal() {
        assert_eq!(subtotal(&[27_000, 5_000]), 32_000);
        assert_eq!(total(27_000, 3_000), 30_000);
    }

    #[test]
    fn qty_teks() {
        assert_eq!(parse_qty_milli("1.5"), Some(1_500));
        assert_eq!(parse_qty_milli("2"), Some(2_000));
        assert_eq!(parse_qty_milli("0.125"), Some(125));
        assert_eq!(parse_qty_milli("0.1234"), None);
        assert_eq!(parse_qty_milli("-1"), None);
        assert_eq!(parse_qty_milli(""), None);
    }

    #[test]
    fn tanpa_luapan() {
        assert_eq!(
            line_total(50_000_000, 99_999_999),
            50_000_000i64 * 99_999_999 / 1000
        );
    }
}
