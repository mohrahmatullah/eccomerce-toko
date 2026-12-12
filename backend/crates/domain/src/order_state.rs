//! `OrderStateMachine`: satu-satunya tabel transisi pesanan (FRD §3.3, T2–T21). Murni, tanpa I/O.
//! Trigger DB `enforce_order_transition` menjaga pasangan yang sama sebagai pertahanan berlapis.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    PendingSeller,
    Accepted,
    Preparing,
    OutForDelivery,
    DeliveredPaid,
    Completed,
    RejectedBySeller,
    CancelledByBuyer,
    CancelledBySeller,
    AutoCancelled,
    DeliveryFailed,
    Disputed,
    Refunded,
}

impl Status {
    pub const ALL: [Status; 13] = [
        Status::PendingSeller,
        Status::Accepted,
        Status::Preparing,
        Status::OutForDelivery,
        Status::DeliveredPaid,
        Status::Completed,
        Status::RejectedBySeller,
        Status::CancelledByBuyer,
        Status::CancelledBySeller,
        Status::AutoCancelled,
        Status::DeliveryFailed,
        Status::Disputed,
        Status::Refunded,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Status::PendingSeller => "PENDING_SELLER",
            Status::Accepted => "ACCEPTED",
            Status::Preparing => "PREPARING",
            Status::OutForDelivery => "OUT_FOR_DELIVERY",
            Status::DeliveredPaid => "DELIVERED_PAID",
            Status::Completed => "COMPLETED",
            Status::RejectedBySeller => "REJECTED_BY_SELLER",
            Status::CancelledByBuyer => "CANCELLED_BY_BUYER",
            Status::CancelledBySeller => "CANCELLED_BY_SELLER",
            Status::AutoCancelled => "AUTO_CANCELLED",
            Status::DeliveryFailed => "DELIVERY_FAILED",
            Status::Disputed => "DISPUTED",
            Status::Refunded => "REFUNDED",
        }
    }

    pub fn parse(s: &str) -> Option<Status> {
        Status::ALL.into_iter().find(|x| x.as_str() == s)
    }

    /// Status akhir. `DeliveryFailed` non-final selama jendela sanggah (`contest_open`), keputusan R2.
    pub fn is_final(self, contest_open: bool) -> bool {
        match self {
            Status::Completed
            | Status::RejectedBySeller
            | Status::CancelledByBuyer
            | Status::CancelledBySeller
            | Status::AutoCancelled
            | Status::Refunded => true,
            Status::DeliveryFailed => !contest_open,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Actor {
    Buyer,
    Seller,
    Admin,
    System,
}

impl Actor {
    pub fn as_str(self) -> &'static str {
        match self {
            Actor::Buyer => "BUYER",
            Actor::Seller => "SELLER",
            Actor::Admin => "ADMIN",
            Actor::System => "SYSTEM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    pub id: &'static str,
    pub from: Status,
    pub to: Status,
    pub actors: &'static [Actor],
}

use Actor::{Admin, Buyer, Seller, System};
use Status::*;

/// 22 pasangan sah. `Admin` hanya sah untuk batal paksa (T8 jalur admin) dan keputusan sengketa.
pub const EDGES: [Edge; 22] = [
    Edge {
        id: "T2",
        from: PendingSeller,
        to: Accepted,
        actors: &[Seller],
    },
    Edge {
        id: "T3",
        from: PendingSeller,
        to: RejectedBySeller,
        actors: &[Seller],
    },
    Edge {
        id: "T4",
        from: PendingSeller,
        to: CancelledByBuyer,
        actors: &[Buyer],
    },
    Edge {
        id: "T5",
        from: PendingSeller,
        to: AutoCancelled,
        actors: &[System],
    },
    Edge {
        id: "T6",
        from: Accepted,
        to: Preparing,
        actors: &[Seller],
    },
    Edge {
        id: "T7",
        from: Accepted,
        to: CancelledByBuyer,
        actors: &[Buyer],
    },
    Edge {
        id: "T8",
        from: Accepted,
        to: CancelledBySeller,
        actors: &[Seller, Admin],
    },
    Edge {
        id: "T9",
        from: Accepted,
        to: AutoCancelled,
        actors: &[System],
    },
    Edge {
        id: "T10",
        from: Preparing,
        to: OutForDelivery,
        actors: &[Seller],
    },
    Edge {
        id: "T7",
        from: Preparing,
        to: CancelledByBuyer,
        actors: &[Buyer],
    },
    Edge {
        id: "T8",
        from: Preparing,
        to: CancelledBySeller,
        actors: &[Seller, Admin],
    },
    Edge {
        id: "T9",
        from: Preparing,
        to: AutoCancelled,
        actors: &[System],
    },
    Edge {
        id: "T11",
        from: OutForDelivery,
        to: DeliveredPaid,
        actors: &[Seller],
    },
    Edge {
        id: "T12",
        from: OutForDelivery,
        to: DeliveryFailed,
        actors: &[Seller],
    },
    Edge {
        id: "T13",
        from: OutForDelivery,
        to: CancelledByBuyer,
        actors: &[Buyer],
    },
    Edge {
        id: "T14",
        from: OutForDelivery,
        to: Disputed,
        actors: &[Buyer],
    },
    Edge {
        id: "T15",
        from: DeliveredPaid,
        to: Completed,
        actors: &[System, Buyer],
    },
    Edge {
        id: "T16",
        from: DeliveredPaid,
        to: Disputed,
        actors: &[Buyer],
    },
    Edge {
        id: "T17",
        from: Disputed,
        to: Refunded,
        actors: &[Admin, System],
    },
    Edge {
        id: "T18",
        from: Disputed,
        to: Completed,
        actors: &[Admin],
    },
    Edge {
        id: "T19",
        from: Disputed,
        to: DeliveryFailed,
        actors: &[Admin],
    },
    Edge {
        id: "T21",
        from: DeliveryFailed,
        to: Disputed,
        actors: &[Buyer],
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TransitionError {
    /// Pasangan (dari, ke) tidak ada di tabel.
    #[error("Perubahan status tidak diizinkan.")]
    Invalid,
    /// Pasangan sah, tetapi aktor ini tidak berhak melakukannya.
    #[error("Aktor tidak berhak atas transisi ini.")]
    ActorNotAllowed,
}

pub struct OrderStateMachine;

impl OrderStateMachine {
    /// Validasi satu langkah; mengembalikan tepi (T-id) yang berlaku.
    pub fn apply(from: Status, to: Status, actor: Actor) -> Result<Edge, TransitionError> {
        let mut seen = false;
        for e in EDGES {
            if e.from == from && e.to == to {
                seen = true;
                if e.actors.contains(&actor) {
                    return Ok(e);
                }
            }
        }
        Err(if seen {
            TransitionError::ActorNotAllowed
        } else {
            TransitionError::Invalid
        })
    }

    pub fn is_valid_pair(from: Status, to: Status) -> bool {
        EDGES.iter().any(|e| e.from == from && e.to == to)
    }
}

/// Status yang mengembalikan stok bila `stock_deducted` (T4 tidak pernah mengurangi stok).
pub fn releases_stock(to: Status) -> bool {
    matches!(
        to,
        Status::CancelledByBuyer | Status::CancelledBySeller | Status::AutoCancelled
    )
}
