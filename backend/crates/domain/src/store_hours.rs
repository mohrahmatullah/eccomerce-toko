//! Status buka efektif toko (SEL-STO-02): saklar manual, jeda `closed_until`, dan jam operasional.
//! Zona waktu Indonesia tidak memakai DST, jadi offset tetap cukup (tanpa dependensi zona waktu).

use crate::store_rules::HourSlot;
use chrono::{DateTime, Datelike, Duration, Timelike, Utc};

/// Offset menit dari UTC untuk zona IANA Indonesia; zona lain dianggap WIB.
pub fn tz_offset_minutes(tz: &str) -> i64 {
    match tz {
        "Asia/Makassar" => 8 * 60,
        "Asia/Jayapura" => 9 * 60,
        _ => 7 * 60,
    }
}

/// Toko terbuka bila: saklar manual nyala, tidak sedang dijeda, dan (bila jam diatur) sekarang di dalam salah satu slot.
/// Tanpa jam yang diatur, saklar manual saja yang menentukan.
pub fn effective_open(
    manual_open: bool,
    closed_until: Option<DateTime<Utc>>,
    slots: &[HourSlot],
    tz: &str,
    now: DateTime<Utc>,
) -> bool {
    if !manual_open || closed_until.is_some_and(|until| now < until) {
        return false;
    }
    if slots.is_empty() {
        return true;
    }
    let local = now + Duration::minutes(tz_offset_minutes(tz));
    let weekday = local.weekday().num_days_from_monday() as u8; // 0 = Senin
    let minute = (local.hour() * 60 + local.minute()) as u16;
    slots
        .iter()
        .any(|s| s.weekday == weekday && minute >= s.open && minute < s.close)
}

/// Offline bila belum pernah terlihat atau sinyal terakhir lebih lama dari `after_min` menit.
pub fn is_offline(last_seen: Option<DateTime<Utc>>, after_min: i64, now: DateTime<Utc>) -> bool {
    last_seen.is_none_or(|t| now - t > Duration::minutes(after_min))
}
