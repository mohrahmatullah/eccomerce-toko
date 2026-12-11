//! Format id-ID kanonik (NFR-08): `Rp 12.500` dan `02 Des 2026, 17.00 WIB`. Sama dengan TS dan Dart.
//! Templat WhatsApp memakai `wa_template::rupiah` (`Rp12.500`, teks pesan FRD); fungsi ini untuk tampilan klien.

use chrono::{DateTime, Datelike, Duration, Timelike, Utc};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// `12500` -> `Rp 12.500`; negatif `-Rp 500`.
pub fn rupiah_id(amount: i64) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(c);
    }
    format!("{}Rp {grouped}", if amount < 0 { "-" } else { "" })
}

/// Instan UTC ke WIB (UTC+7): `2026-12-02T10:00:00Z` -> `02 Des 2026, 17.00 WIB`.
pub fn datetime_wib(at: DateTime<Utc>) -> String {
    let t = at + Duration::hours(7);
    format!(
        "{:02} {} {}, {:02}.{:02} WIB",
        t.day(),
        MONTHS[t.month0() as usize],
        t.year(),
        t.hour(),
        t.minute()
    )
}
