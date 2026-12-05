//! gps-integrity 1.1: validasi `GpsFix` (C02, N06, E03, E07).
use chrono::{Duration, TimeZone, Utc};
use domain::geo::GpsFix;

fn fix(lat: f64, lng: f64, acc: f64, age_secs: i64) -> (GpsFix, chrono::DateTime<Utc>) {
    let now = Utc.with_ymd_and_hms(2026, 12, 5, 10, 0, 0).unwrap();
    (
        GpsFix {
            lat,
            lng,
            accuracy_m: acc,
            captured_at: now - Duration::seconds(age_secs),
            is_mock: false,
        },
        now,
    )
}

#[test]
fn c02_fix_valid_lolos() {
    let (f, now) = fix(-6.2001, 106.8166, 8.5, 10);
    assert!(f.validate(now).is_empty());
}

#[test]
fn n06_fix_basi_121_detik_ditolak_120_lolos() {
    let (f, now) = fix(-6.2, 106.8, 8.0, 121);
    assert_eq!(f.validate(now), vec![("captured_at", "STALE_FIX")]);
    let (f, now) = fix(-6.2, 106.8, 8.0, 120);
    assert!(f.validate(now).is_empty());
}

#[test]
fn e03_masa_depan_31_detik_ditolak_29_lolos() {
    let (f, now) = fix(-6.2, 106.8, 8.0, -31);
    assert_eq!(f.validate(now), vec![("captured_at", "FUTURE_FIX")]);
    let (f, now) = fix(-6.2, 106.8, 8.0, -29);
    assert!(f.validate(now).is_empty());
}

#[test]
fn e07_koordinat_dan_akurasi_di_luar_rentang() {
    let (f, now) = fix(91.0, 181.0, 8.0, 1);
    assert_eq!(
        f.validate(now),
        vec![("lat", "OUT_OF_RANGE"), ("lng", "OUT_OF_RANGE")]
    );
    let (f, now) = fix(0.0, 0.0, 5001.0, 1);
    assert_eq!(f.validate(now), vec![("accuracy_m", "OUT_OF_RANGE")]);
    let (f, now) = fix(f64::NAN, 0.0, 1.0, 1);
    assert_eq!(f.validate(now), vec![("lat", "OUT_OF_RANGE")]);
}
