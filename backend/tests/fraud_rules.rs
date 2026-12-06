//! fraud-reputation 2.1-2.5: aturan strike, ambang, tier, efek penjual, visibilitas alamat.
use chrono::{Duration, TimeZone, Utc};
use domain::fraud::*;

fn t0() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 2, 10, 0, 0).unwrap()
}

#[test]
fn strike_active_until_expiry_unless_cancelled() {
    let n = t0();
    assert!(is_active(n + Duration::days(1), false, n));
    assert!(!is_active(n, false, n), "tepat di expires_at tidak aktif");
    assert!(
        !is_active(n + Duration::days(5), true, n),
        "dibatalkan admin"
    );
}

#[test]
fn day_89_active_day_91_not_counted_and_31_out_of_window() {
    let n = t0();
    // umur 89 hari: masih aktif (expires 90 hari); 91 hari: lewat.
    assert!(is_active(
        n - Duration::days(89) + Duration::days(90),
        false,
        n
    ));
    assert!(!is_active(
        n - Duration::days(91) + Duration::days(90),
        false,
        n
    ));
    assert!(in_window(n - Duration::days(30), n, 30), "batas inklusif");
    assert!(!in_window(n - Duration::days(31), n, 30));
}

#[test]
fn buyer_thresholds_3_5_7() {
    let t = BuyerThresholds {
        cod_ban: 3,
        suspend: 5,
        blacklist: 7,
    };
    assert_eq!(buyer_effects(2, 2, t), BuyerEffects::default());
    assert!(buyer_effects(3, 3, t).cod_ban);
    assert!(!buyer_effects(3, 3, t).suspend);
    // 5 aktif total tetapi hanya 2 dalam jendela 30 hari: suspend tanpa COD ban baru.
    let e = buyer_effects(2, 5, t);
    assert!(e.suspend && !e.cod_ban && !e.blacklist);
    let e = buyer_effects(7, 7, t);
    assert!(e.cod_ban && e.suspend && e.blacklist);
}

#[test]
fn seller_cancel_exception_needs_proof() {
    assert!(seller_cancel_excused(Some("BUYER_UNREACHABLE"), true));
    assert!(seller_cancel_excused(Some("ADDRESS_INVALID"), true));
    assert!(!seller_cancel_excused(Some("BUYER_UNREACHABLE"), false));
    assert!(!seller_cancel_excused(Some("OUT_OF_STOCK"), true));
    assert!(!seller_cancel_excused(None, true));
}

#[test]
fn seller_demotion_needs_min_orders_and_strict_ratio() {
    assert!(should_demote(11, 4, 10, 30), "36%");
    assert!(!should_demote(9, 5, 10, 30), "kurang dari 10 pesanan");
    assert!(!should_demote(10, 3, 10, 30), "tepat 30% tidak melebihi");
    assert!(should_demote(10, 4, 10, 30));
    assert!(!should_demote(0, 0, 10, 30));
}

#[test]
fn seller_warn_at_exactly_threshold_suspend_at_or_above() {
    let t = SellerThresholds {
        warn: 3,
        suspend: 5,
    };
    assert!(!seller_effects(2, t).warn);
    assert!(seller_effects(3, t).warn && !seller_effects(3, t).suspend);
    assert!(!seller_effects(4, t).warn);
    assert!(seller_effects(5, t).suspend);
}

#[test]
fn trust_tiers_and_downgrade() {
    let r = TrustRules {
        regular_min: 5,
        trusted_min: 20,
        trusted_min_rating_x10: 45,
    };
    assert_eq!(tier_for(4, 0, None, r), Tier::New);
    assert_eq!(tier_for(5, 0, None, r), Tier::Regular);
    assert_eq!(tier_for(20, 0, None, r), Tier::Trusted);
    assert_eq!(
        tier_for(20, 0, Some(44), r),
        Tier::Regular,
        "rating rendah menahan di REGULAR"
    );
    assert_eq!(tier_for(20, 0, Some(45), r), Tier::Trusted);
    assert_eq!(
        tier_for(30, 1, Some(50), r),
        Tier::New,
        "strike aktif menurunkan"
    );
    assert_eq!(Tier::Trusted.lower(), Tier::Regular);
    assert_eq!(Tier::Regular.lower(), Tier::New);
    assert_eq!(Tier::New.lower(), Tier::New);
    assert_eq!(Tier::parse("TRUSTED").as_str(), "TRUSTED");
    assert_eq!(Tier::parse("zzz"), Tier::New);
}

#[test]
fn address_visibility_policy() {
    let n = t0();
    assert_eq!(
        address_visibility(false, None, 7, n),
        AddressVisibility::Coarse
    );
    assert_eq!(
        address_visibility(true, None, 7, n),
        AddressVisibility::Full
    );
    assert_eq!(
        address_visibility(true, Some(n - Duration::days(7)), 7, n),
        AddressVisibility::Full
    );
    assert_eq!(
        address_visibility(true, Some(n - Duration::days(8)), 7, n),
        AddressVisibility::Hidden
    );
}
