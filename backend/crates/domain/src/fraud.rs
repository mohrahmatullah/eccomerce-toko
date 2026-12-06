//! fraud-reputation: aturan murni strike, ambang efek pembeli/penjual, tier kepercayaan dan visibilitas
//! alamat (SYS-04, SEC-22, SEC-27). Tanpa I/O; semua angka datang dari `system_settings`.

use chrono::{DateTime, Duration, Utc};

/// Strike aktif: belum dibatalkan admin dan belum lewat `expires_at`.
pub fn is_active(expires_at: DateTime<Utc>, cancelled: bool, now: DateTime<Utc>) -> bool {
    !cancelled && expires_at > now
}

/// Dihitung untuk ambang jendela hanya bila dibuat dalam `window_days` terakhir (batas inklusif).
pub fn in_window(created_at: DateTime<Utc>, now: DateTime<Utc>, window_days: i64) -> bool {
    created_at >= now - Duration::days(window_days)
}

/// Pengecualian strike penjual (T8): alasan `BUYER_UNREACHABLE`/`ADDRESS_INVALID` yang dibuktikan chat.
pub fn seller_cancel_excused(reason_code: Option<&str>, proven: bool) -> bool {
    proven && matches!(reason_code, Some("BUYER_UNREACHABLE" | "ADDRESS_INVALID"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuyerThresholds {
    pub cod_ban: i64,
    pub suspend: i64,
    pub blacklist: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BuyerEffects {
    pub cod_ban: bool,
    pub suspend: bool,
    pub blacklist: bool,
}

/// `in_window` = strike aktif dalam jendela; `active` = semua strike aktif.
pub fn buyer_effects(in_window: i64, active: i64, t: BuyerThresholds) -> BuyerEffects {
    BuyerEffects {
        cod_ban: in_window >= t.cod_ban,
        suspend: active >= t.suspend,
        blacklist: active >= t.blacklist,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SellerThresholds {
    pub warn: i64,
    pub suspend: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SellerEffects {
    pub warn: bool,
    pub suspend: bool,
}

/// Peringatan tepat saat mencapai ambang (bukan setiap strike sesudahnya); suspend pada >= ambang.
pub fn seller_effects(in_window: i64, t: SellerThresholds) -> SellerEffects {
    SellerEffects {
        warn: in_window == t.warn,
        suspend: in_window >= t.suspend,
    }
}

/// Penurunan peringkat: minimal `min_orders` pesanan dalam jendela dan rasio bermasalah STRICTLY > `ratio_pct`.
pub fn should_demote(total: i64, bad: i64, min_orders: i64, ratio_pct: i64) -> bool {
    total >= min_orders && total > 0 && bad * 100 > ratio_pct * total
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    New,
    Regular,
    Trusted,
}

impl Tier {
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::New => "NEW",
            Tier::Regular => "REGULAR",
            Tier::Trusted => "TRUSTED",
        }
    }
    pub fn parse(s: &str) -> Tier {
        match s {
            "TRUSTED" => Tier::Trusted,
            "REGULAR" => Tier::Regular,
            _ => Tier::New,
        }
    }
    pub fn lower(self) -> Tier {
        match self {
            Tier::Trusted => Tier::Regular,
            _ => Tier::New,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrustRules {
    pub regular_min: i64,
    pub trusted_min: i64,
    /// Rating minimal dikali 10 (45 = 4,5).
    pub trusted_min_rating_x10: i64,
}

/// Tier dari riwayat: ada strike aktif = NEW; rating belum ada (modul ulasan belum tersedia) tidak menghalangi,
/// rating ada tetapi di bawah minimal menahan di REGULAR `[ASSUMPTION]`.
pub fn tier_for(
    completed: i64,
    active_strikes: i64,
    avg_rating_x10: Option<i64>,
    r: TrustRules,
) -> Tier {
    if active_strikes > 0 {
        return Tier::New;
    }
    let rated_ok = avg_rating_x10.is_none_or(|v| v >= r.trusted_min_rating_x10);
    if completed >= r.trusted_min && rated_ok {
        Tier::Trusted
    } else if completed >= r.regular_min {
        Tier::Regular
    } else {
        Tier::New
    }
}

/// Visibilitas alamat bagi penjual (SEC-27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressVisibility {
    /// Sebelum `ACCEPTED`: hanya area kasar dan jarak.
    Coarse,
    Full,
    /// Pesanan final lebih dari `seller_address_visible_days`.
    Hidden,
}

pub fn address_visibility(
    accepted: bool,
    final_at: Option<DateTime<Utc>>,
    visible_days: i64,
    now: DateTime<Utc>,
) -> AddressVisibility {
    if !accepted {
        return AddressVisibility::Coarse;
    }
    match final_at {
        Some(t) if now > t + Duration::days(visible_days) => AddressVisibility::Hidden,
        _ => AddressVisibility::Full,
    }
}
