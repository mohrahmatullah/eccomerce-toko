//! order-lifecycle-handover 1.1: tabel transisi diuji sel demi sel (setiap pasangan sah dan tak sah).

use domain::order_state::{
    releases_stock, Actor, OrderStateMachine, Status, TransitionError, EDGES,
};

const VALID: [(&str, &str); 22] = [
    ("PENDING_SELLER", "ACCEPTED"),
    ("PENDING_SELLER", "REJECTED_BY_SELLER"),
    ("PENDING_SELLER", "CANCELLED_BY_BUYER"),
    ("PENDING_SELLER", "AUTO_CANCELLED"),
    ("ACCEPTED", "PREPARING"),
    ("ACCEPTED", "CANCELLED_BY_BUYER"),
    ("ACCEPTED", "CANCELLED_BY_SELLER"),
    ("ACCEPTED", "AUTO_CANCELLED"),
    ("PREPARING", "OUT_FOR_DELIVERY"),
    ("PREPARING", "CANCELLED_BY_BUYER"),
    ("PREPARING", "CANCELLED_BY_SELLER"),
    ("PREPARING", "AUTO_CANCELLED"),
    ("OUT_FOR_DELIVERY", "DELIVERED_PAID"),
    ("OUT_FOR_DELIVERY", "DELIVERY_FAILED"),
    ("OUT_FOR_DELIVERY", "CANCELLED_BY_BUYER"),
    ("OUT_FOR_DELIVERY", "DISPUTED"),
    ("DELIVERED_PAID", "COMPLETED"),
    ("DELIVERED_PAID", "DISPUTED"),
    ("DISPUTED", "REFUNDED"),
    ("DISPUTED", "COMPLETED"),
    ("DISPUTED", "DELIVERY_FAILED"),
    ("DELIVERY_FAILED", "DISPUTED"),
];

const ACTORS: [Actor; 4] = [Actor::Buyer, Actor::Seller, Actor::Admin, Actor::System];

#[test]
fn thirteen_statuses_roundtrip() {
    assert_eq!(Status::ALL.len(), 13);
    for s in Status::ALL {
        assert_eq!(Status::parse(s.as_str()), Some(s));
    }
    assert_eq!(Status::parse("NOPE"), None);
}

#[test]
fn table_matches_the_22_db_pairs() {
    assert_eq!(EDGES.len(), 22);
    for (f, t) in VALID {
        let (f, t) = (Status::parse(f).unwrap(), Status::parse(t).unwrap());
        assert!(OrderStateMachine::is_valid_pair(f, t), "{f:?}->{t:?}");
    }
}

#[test]
fn every_pair_every_actor() {
    let mut invalid = 0;
    for f in Status::ALL {
        for t in Status::ALL {
            let listed = VALID.contains(&(f.as_str(), t.as_str()));
            for a in ACTORS {
                let r = OrderStateMachine::apply(f, t, a);
                if !listed {
                    assert_eq!(r, Err(TransitionError::Invalid), "{f:?}->{t:?} {a:?}");
                } else {
                    let allowed: Vec<_> = EDGES
                        .iter()
                        .filter(|e| e.from == f && e.to == t)
                        .flat_map(|e| e.actors.iter().copied())
                        .collect();
                    if allowed.contains(&a) {
                        assert!(r.is_ok());
                    } else {
                        assert_eq!(r, Err(TransitionError::ActorNotAllowed));
                    }
                }
            }
            if !listed {
                invalid += 1;
            }
        }
    }
    assert_eq!(invalid, 13 * 13 - 22);
}

#[test]
fn spec_examples_are_rejected() {
    use Status::*;
    for (f, t) in [(Completed, Accepted), (PendingSeller, OutForDelivery)] {
        assert_eq!(
            OrderStateMachine::apply(f, t, Actor::Seller),
            Err(TransitionError::Invalid)
        );
    }
    // jalur T7 tidak berlaku saat OUT_FOR_DELIVERY: hanya buyer lewat T13
    assert_eq!(
        OrderStateMachine::apply(OutForDelivery, CancelledByBuyer, Actor::Buyer)
            .unwrap()
            .id,
        "T13"
    );
}

#[test]
fn only_system_runs_timeouts_and_seller_cannot_complete() {
    use Status::*;
    assert!(OrderStateMachine::apply(PendingSeller, AutoCancelled, Actor::System).is_ok());
    assert_eq!(
        OrderStateMachine::apply(PendingSeller, AutoCancelled, Actor::Seller),
        Err(TransitionError::ActorNotAllowed)
    );
    assert_eq!(
        OrderStateMachine::apply(DeliveredPaid, Completed, Actor::Seller),
        Err(TransitionError::ActorNotAllowed)
    );
}

#[test]
fn final_flags_and_stock_release() {
    use Status::*;
    for s in [
        AutoCancelled,
        Completed,
        Refunded,
        RejectedBySeller,
        CancelledByBuyer,
        CancelledBySeller,
    ] {
        assert!(s.is_final(true), "{s:?}");
    }
    for s in [
        PendingSeller,
        Accepted,
        Preparing,
        OutForDelivery,
        DeliveredPaid,
        Disputed,
    ] {
        assert!(!s.is_final(false), "{s:?}");
    }
    assert!(!DeliveryFailed.is_final(true));
    assert!(DeliveryFailed.is_final(false));
    assert!(releases_stock(AutoCancelled) && releases_stock(CancelledBySeller));
    assert!(!releases_stock(RejectedBySeller) && !releases_stock(Completed));
}

/// disputes-refunds 2.1: tepi sengketa T14, T16–T21 diuji dengan aktor yang sah; penjual tidak pernah sah (R1).
#[test]
fn dispute_edges_have_exact_actor_sets() {
    use Status::*;
    let cases: [(&str, Status, Status, &[Actor]); 7] = [
        ("T14", OutForDelivery, Disputed, &[Actor::Buyer]),
        ("T16", DeliveredPaid, Disputed, &[Actor::Buyer]),
        ("T17", Disputed, Refunded, &[Actor::Admin, Actor::System]),
        ("T18", Disputed, Completed, &[Actor::Admin]),
        ("T19", Disputed, DeliveryFailed, &[Actor::Admin]),
        ("T21", DeliveryFailed, Disputed, &[Actor::Buyer]),
        (
            "T15",
            DeliveredPaid,
            Completed,
            &[Actor::System, Actor::Buyer],
        ),
    ];
    for (id, f, t, allowed) in cases {
        for a in ACTORS {
            let r = OrderStateMachine::apply(f, t, a);
            if allowed.contains(&a) {
                assert_eq!(r.map(|e| e.id), Ok(id), "{id} {a:?}");
            } else {
                assert_eq!(
                    r.map(|e| e.id),
                    Err(TransitionError::ActorNotAllowed),
                    "{id} {a:?}"
                );
            }
        }
    }
    // order REFUNDED final: tidak ada tepi keluar (T20 hanya mengubah ledger)
    for t in Status::ALL {
        for a in ACTORS {
            assert!(
                OrderStateMachine::apply(Refunded, t, a).is_err(),
                "REFUNDED -> {t:?}"
            );
        }
    }
    // T14 hanya dari OUT_FOR_DELIVERY, T16 hanya dari DELIVERED_PAID
    for f in Status::ALL {
        if !matches!(f, OutForDelivery | DeliveredPaid | DeliveryFailed) {
            assert!(
                OrderStateMachine::apply(f, Disputed, Actor::Buyer).is_err(),
                "{f:?} -> DISPUTED"
            );
        }
    }
}
