//! Aturan toko murni (store-onboarding-kyc): NIK, nama, slug, jam operasional, tarif ongkir, radius.

use serde_json::Value;

/// Kode provinsi NIK [VERIFY] (frd-review A5): 11-19, 21, 31-36, 51-53, 61-65, 71-76, 81-82, 91-96.
const PROVINCE_CODES: &[u8] = &[
    11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 31, 32, 33, 34, 35, 36, 51, 52, 53, 61, 62, 63, 64, 65,
    71, 72, 73, 74, 75, 76, 81, 82, 91, 92, 93, 94, 95, 96,
];

/// NIK: 16 digit, kode provinsi dikenal, tanggal lahir 01-31 (perempuan +40), bulan 01-12.
pub fn valid_nik(nik: &str) -> bool {
    if nik.len() != 16 || !nik.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let num = |r: std::ops::Range<usize>| nik[r].parse::<u8>().unwrap_or(0);
    let province = num(0..2);
    let day = num(6..8);
    let month = num(8..10);
    PROVINCE_CODES.contains(&province)
        && (1..=12).contains(&month)
        && ((1..=31).contains(&day) || (41..=71).contains(&day))
}

pub fn last4(nik: &str) -> &str {
    &nik[nik.len().saturating_sub(4)..]
}

/// Nama toko 3-60 karakter setelah dipangkas.
pub fn valid_store_name(name: &str) -> bool {
    (3..=60).contains(&name.trim().chars().count())
}

/// Slug ASCII huruf kecil dan tanda hubung; kosong menjadi `toko`.
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let t = out.trim_end_matches('-');
    if t.is_empty() {
        "toko".into()
    } else {
        t.chars().take(50).collect()
    }
}

pub fn radius_in_bounds(radius_m: i64, min_m: i64, max_m: i64) -> bool {
    (min_m..=max_m).contains(&radius_m)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HourSlot {
    pub weekday: u8,
    /// Menit sejak 00:00.
    pub open: u16,
    pub close: u16,
}

pub fn parse_hhmm(s: &str) -> Option<u16> {
    let (h, m) = s.split_once(':')?;
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (s.len() == 5 && h < 24 && m < 60).then_some(h * 60 + m)
}

/// Jam valid bila `weekday` 0-6, `open < close`, dan tidak ada slot tumpang tindih pada hari yang sama.
pub fn hours_valid(slots: &[HourSlot]) -> bool {
    if slots.iter().any(|s| s.weekday > 6 || s.open >= s.close) {
        return false;
    }
    for (i, a) in slots.iter().enumerate() {
        for b in &slots[i + 1..] {
            if a.weekday == b.weekday && a.open < b.close && b.open < a.close {
                return false;
            }
        }
    }
    true
}

/// Tarif bertingkat `[{"up_to_m": int, "fee": int}, ...]`: tidak kosong, batas naik tegas, fee >= 0.
pub fn fee_tiers_valid(tiers: &Value) -> bool {
    let Some(arr) = tiers.as_array().filter(|a| !a.is_empty() && a.len() <= 10) else {
        return false;
    };
    let mut last = 0;
    for t in arr {
        let Some(obj) = t.as_object().filter(|o| o.len() == 2) else {
            return false;
        };
        let (Some(up), Some(fee)) = (
            obj.get("up_to_m").and_then(Value::as_i64),
            obj.get("fee").and_then(Value::as_i64),
        ) else {
            return false;
        };
        if up <= last || fee < 0 {
            return false;
        }
        last = up;
    }
    true
}
