//! hardening-release C10 (NFR-08): format Rupiah dan tanggal WIB kanonik.

use chrono::{TimeZone, Utc};
use domain::format::{datetime_wib, rupiah_id};

#[test]
fn rupiah_is_grouped_with_space() {
    assert_eq!(rupiah_id(12_500), "Rp 12.500");
    assert_eq!(rupiah_id(0), "Rp 0");
    assert_eq!(rupiah_id(1_234_567), "Rp 1.234.567");
    assert_eq!(rupiah_id(-500), "-Rp 500");
}

#[test]
fn datetime_is_wib() {
    let t = Utc.with_ymd_and_hms(2026, 12, 2, 10, 0, 0).unwrap();
    assert_eq!(datetime_wib(t), "02 Des 2026, 17.00 WIB");
    let new_year = Utc.with_ymd_and_hms(2026, 12, 31, 20, 5, 0).unwrap();
    assert_eq!(datetime_wib(new_year), "01 Jan 2027, 03.05 WIB");
}
