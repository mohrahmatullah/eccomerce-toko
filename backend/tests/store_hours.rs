//! store-onboarding-kyc 3.2/3.6: status buka efektif dan badge offline (fungsi murni).

use chrono::{DateTime, Duration, TimeZone, Utc};
use domain::store_hours::{effective_open, is_offline};
use domain::store_rules::HourSlot;

fn utc(y: i32, m: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, mi, 0).unwrap()
}

/// Senin 2026-12-07; 02:00 UTC = 09:00 WIB.
fn senin_09_wib() -> DateTime<Utc> {
    utc(2026, 12, 7, 2, 0)
}

fn slot(weekday: u8, open: u16, close: u16) -> HourSlot {
    HourSlot {
        weekday,
        open,
        close,
    }
}

#[test]
fn manual_off_menutup_walau_dalam_jam() {
    let slots = [slot(0, 8 * 60, 17 * 60)];
    assert!(!effective_open(
        false,
        None,
        &slots,
        "Asia/Jakarta",
        senin_09_wib()
    ));
    assert!(effective_open(
        true,
        None,
        &slots,
        "Asia/Jakarta",
        senin_09_wib()
    ));
}

#[test]
fn closed_until_menutup_sampai_waktunya_lewat() {
    let now = senin_09_wib();
    assert!(!effective_open(
        true,
        Some(now + Duration::hours(1)),
        &[],
        "Asia/Jakarta",
        now
    ));
    assert!(effective_open(
        true,
        Some(now - Duration::minutes(1)),
        &[],
        "Asia/Jakarta",
        now
    ));
    // batas tepat: now == until sudah lewat
    assert!(effective_open(true, Some(now), &[], "Asia/Jakarta", now));
}

#[test]
fn jam_operasional_memakai_zona_toko() {
    let slots = [slot(0, 8 * 60, 17 * 60)];
    // 02:00 UTC = 09:00 WIB (buka) tetapi 10:00 WITA, juga buka; 11:00 UTC = 18:00 WIB (tutup)
    assert!(effective_open(
        true,
        None,
        &slots,
        "Asia/Jakarta",
        utc(2026, 12, 7, 2, 0)
    ));
    assert!(!effective_open(
        true,
        None,
        &slots,
        "Asia/Jakarta",
        utc(2026, 12, 7, 11, 0)
    ));
    // 09:30 UTC = 16:30 WIB (buka) = 17:30 WITA (tutup)
    assert!(effective_open(
        true,
        None,
        &slots,
        "Asia/Jakarta",
        utc(2026, 12, 7, 9, 30)
    ));
    assert!(!effective_open(
        true,
        None,
        &slots,
        "Asia/Makassar",
        utc(2026, 12, 7, 9, 30)
    ));
    // batas: buka 08:00 termasuk, tutup 17:00 tidak termasuk
    assert!(effective_open(
        true,
        None,
        &slots,
        "Asia/Jakarta",
        utc(2026, 12, 7, 1, 0)
    ));
    assert!(!effective_open(
        true,
        None,
        &slots,
        "Asia/Jakarta",
        utc(2026, 12, 7, 10, 0)
    ));
}

#[test]
fn hari_lain_dan_lintas_tengah_malam_utc() {
    let slots = [slot(1, 8 * 60, 17 * 60)]; // hanya Selasa
    assert!(!effective_open(
        true,
        None,
        &slots,
        "Asia/Jakarta",
        senin_09_wib()
    ));
    // Senin 18:00 UTC = Selasa 01:00 WIB: hari lokal Selasa, tapi sebelum jam buka
    assert!(!effective_open(
        true,
        None,
        &slots,
        "Asia/Jakarta",
        utc(2026, 12, 7, 18, 0)
    ));
    // Selasa 2026-12-08 03:00 UTC = 10:00 WIB
    assert!(effective_open(
        true,
        None,
        &slots,
        "Asia/Jakarta",
        utc(2026, 12, 8, 3, 0)
    ));
}

#[test]
fn badge_offline() {
    let now = senin_09_wib();
    assert!(is_offline(None, 60, now));
    assert!(!is_offline(Some(now - Duration::minutes(60)), 60, now));
    assert!(is_offline(Some(now - Duration::minutes(61)), 60, now));
}
