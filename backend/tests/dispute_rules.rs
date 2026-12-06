//! disputes-refunds 2.2: aturan sengketa murni: form, jendela, keputusan, nominal dan status ledger.

use chrono::{Duration, TimeZone, Utc};
use domain::disputes::*;

fn shape(reason: Reason) -> FormShape {
    FormShape {
        reason,
        desc_chars: 30,
        photos: 2,
        videos: 0,
        requested_amount: 12_000,
        total_amount: 30_000,
    }
}

#[test]
fn form_valid_has_no_violations() {
    assert!(validate_form(&shape(Reason::Damaged)).is_empty());
}

#[test]
fn description_bounds_are_10_to_1000() {
    for (n, ok) in [(9, false), (10, true), (1000, true), (1001, false)] {
        let mut f = shape(Reason::Damaged);
        f.desc_chars = n;
        assert_eq!(validate_form(&f).is_empty(), ok, "{n}");
    }
}

#[test]
fn photo_rules_depend_on_reason() {
    for (reason, need) in [
        (Reason::Damaged, true),
        (Reason::WrongItem, true),
        (Reason::QuantityShort, true),
        (Reason::QualityBad, true),
        (Reason::Other, true),
        (Reason::NotReceived, false),
        (Reason::Overcharged, false),
    ] {
        let mut f = shape(reason);
        f.photos = 0;
        assert_eq!(validate_form(&f).is_empty(), !need, "{reason:?}");
        assert_eq!(reason.photo_required(), need);
    }
    let mut f = shape(Reason::Damaged);
    f.photos = 6;
    assert_eq!(validate_form(&f), vec![("media_ids", "MAX_5_PHOTOS")]);
    f.photos = 5;
    f.videos = 2;
    assert_eq!(validate_form(&f), vec![("media_ids", "MAX_1_VIDEO")]);
}

#[test]
fn amount_must_be_positive_and_within_total_except_contest() {
    for (amount, ok) in [
        (0, false),
        (1, true),
        (30_000, true),
        (30_001, false),
        (-5, false),
    ] {
        let mut f = shape(Reason::Damaged);
        f.requested_amount = amount;
        assert_eq!(validate_form(&f).is_empty(), ok, "{amount}");
    }
    let mut c = shape(Reason::DeliveryFailedContest);
    c.photos = 0;
    c.requested_amount = 0;
    assert!(
        validate_form(&c).is_empty(),
        "sanggahan: nominal 0 dan tanpa foto"
    );
}

#[test]
fn form_reason_excludes_server_side_contest_reason() {
    assert_eq!(Reason::parse_form("DAMAGED"), Some(Reason::Damaged));
    assert_eq!(Reason::parse_form("DELIVERY_FAILED_CONTEST"), None);
    assert_eq!(Reason::parse_form("damaged"), None);
}

#[test]
fn complaint_window_boundary_is_inclusive() {
    let at = Utc.with_ymd_and_hms(2026, 12, 6, 10, 0, 0).unwrap();
    assert!(window_open(at, 24, at + Duration::hours(24)));
    assert!(!window_open(
        at,
        24,
        at + Duration::hours(24) + Duration::seconds(1)
    ));
    assert!(window_open(at, 24, at + Duration::hours(3)));
    assert!(!window_open(at, 24, at + Duration::hours(25)));
    assert!(window_open(at, 72, at + Duration::hours(70)));
}

#[test]
fn decision_amount_rules() {
    use Decision::*;
    assert_eq!(
        resolve_amount(RefundFull, None, 30_000, false),
        Ok(Some(30_000))
    );
    assert_eq!(
        resolve_amount(RefundFull, Some(1), 30_000, false),
        Ok(Some(30_000))
    );
    assert_eq!(
        resolve_amount(RefundPartial, Some(9_000), 30_000, false),
        Ok(Some(9_000))
    );
    assert_eq!(
        resolve_amount(RefundPartial, Some(30_000), 30_000, false),
        Ok(Some(30_000))
    );
    assert_eq!(
        resolve_amount(RefundPartial, None, 30_000, false),
        Err(DecisionError::AmountRequired)
    );
    assert_eq!(
        resolve_amount(RefundPartial, Some(31_000), 30_000, false),
        Err(DecisionError::AmountOverTotal)
    );
    assert_eq!(
        resolve_amount(RefundPartial, Some(0), 30_000, false),
        Err(DecisionError::AmountNotPositive)
    );
    assert_eq!(
        resolve_amount(RefundPartial, Some(-1), 30_000, false),
        Err(DecisionError::AmountNotPositive)
    );
    assert_eq!(
        resolve_amount(RejectComplaint, Some(5), 30_000, false),
        Ok(None)
    );
}

#[test]
fn decisions_are_bound_to_dispute_kind() {
    use Decision::*;
    for d in [RefundFull, RefundPartial, RejectComplaint] {
        assert_eq!(
            resolve_amount(d, Some(1), 30_000, true),
            Err(DecisionError::WrongKind),
            "{d:?}"
        );
    }
    assert_eq!(
        resolve_amount(DeliveryFailedUpheld, None, 30_000, true),
        Ok(None)
    );
    assert_eq!(
        resolve_amount(DeliveryFailedUpheld, None, 30_000, false),
        Err(DecisionError::WrongKind)
    );
}

#[test]
fn decision_strings_roundtrip() {
    for d in [
        Decision::RefundFull,
        Decision::RefundPartial,
        Decision::RejectComplaint,
        Decision::DeliveryFailedUpheld,
    ] {
        assert_eq!(Decision::parse(d.as_str()), Some(d));
        assert!(!d.label().is_empty());
    }
    assert_eq!(Decision::parse("MINTA_BUKTI_TAMBAHAN"), None);
    assert!(Decision::RefundFull.is_refund() && !Decision::RejectComplaint.is_refund());
}

#[test]
fn accepted_amount_defaults_to_total_and_is_capped() {
    assert_eq!(accepted_amount(12_000, 30_000), 12_000);
    assert_eq!(accepted_amount(0, 30_000), 30_000);
    assert_eq!(accepted_amount(40_000, 30_000), 30_000);
}

#[test]
fn ledger_edges_only_change_ledger_status() {
    use Refund::*;
    let all = [
        Pending,
        SellerClaimsPaid,
        ConfirmedByBuyer,
        ForcedByAdmin,
        Defaulted,
    ];
    let ok = [
        (Pending, SellerClaimsPaid),
        (Pending, ConfirmedByBuyer),
        (Pending, ForcedByAdmin),
        (Pending, Defaulted),
        (SellerClaimsPaid, ConfirmedByBuyer),
        (SellerClaimsPaid, ForcedByAdmin),
        (SellerClaimsPaid, Defaulted),
    ];
    for f in all {
        for t in all {
            assert_eq!(f.can_move(t), ok.contains(&(f, t)), "{f:?}->{t:?}");
        }
        assert_eq!(Refund::parse(f.as_str()), Some(f));
    }
    for fin in [ConfirmedByBuyer, ForcedByAdmin, Defaulted] {
        assert!(!fin.is_open());
    }
    assert!(Pending.is_open() && SellerClaimsPaid.is_open());
}

#[test]
fn return_steps_are_sequential() {
    assert!(return_can_move("NONE", "PICKED_UP"));
    assert!(return_can_move("PICKED_UP", "CONFIRMED"));
    assert!(!return_can_move("NONE", "CONFIRMED"));
    assert!(!return_can_move("CONFIRMED", "PICKED_UP"));
}
