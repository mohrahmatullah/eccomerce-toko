//! disputes-refunds: aturan sengketa dan refund yang murni (FRD §3.7, BUY-DSP-01, T14–T21). Tanpa I/O.

use chrono::{DateTime, Duration, Utc};

pub const DESC_MIN: usize = 10;
pub const DESC_MAX: usize = 1000;
pub const MAX_PHOTOS: usize = 5;
pub const MAX_VIDEOS: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    NotReceived,
    WrongItem,
    Damaged,
    QuantityShort,
    QualityBad,
    Overcharged,
    DeliveryFailedContest,
    Other,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Reason::NotReceived => "NOT_RECEIVED",
            Reason::WrongItem => "WRONG_ITEM",
            Reason::Damaged => "DAMAGED",
            Reason::QuantityShort => "QUANTITY_SHORT",
            Reason::QualityBad => "QUALITY_BAD",
            Reason::Overcharged => "OVERCHARGED",
            Reason::DeliveryFailedContest => "DELIVERY_FAILED_CONTEST",
            Reason::Other => "OTHER",
        }
    }

    /// Alasan yang boleh dikirim pembeli lewat form (`DELIVERY_FAILED_CONTEST` ditentukan server dari status).
    pub fn parse_form(s: &str) -> Option<Reason> {
        match s {
            "NOT_RECEIVED" => Some(Reason::NotReceived),
            "WRONG_ITEM" => Some(Reason::WrongItem),
            "DAMAGED" => Some(Reason::Damaged),
            "QUANTITY_SHORT" => Some(Reason::QuantityShort),
            "QUALITY_BAD" => Some(Reason::QualityBad),
            "OVERCHARGED" => Some(Reason::Overcharged),
            "OTHER" => Some(Reason::Other),
            _ => None,
        }
    }

    /// Foto wajib kecuali `NOT_RECEIVED` dan `OVERCHARGED` (BUY-DSP-01).
    pub fn photo_required(self) -> bool {
        !matches!(
            self,
            Reason::NotReceived | Reason::Overcharged | Reason::DeliveryFailedContest
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormShape {
    pub reason: Reason,
    pub desc_chars: usize,
    pub photos: usize,
    pub videos: usize,
    pub requested_amount: i64,
    pub total_amount: i64,
}

/// Pelanggaran bentuk `DisputeInput` sebagai pasangan (field, issue); kosong = valid.
pub fn validate_form(f: &FormShape) -> Vec<(&'static str, &'static str)> {
    let mut v = vec![];
    if f.desc_chars < DESC_MIN {
        v.push(("description", "MIN_10"));
    } else if f.desc_chars > DESC_MAX {
        v.push(("description", "MAX_1000"));
    }
    if f.photos > MAX_PHOTOS {
        v.push(("media_ids", "MAX_5_PHOTOS"));
    }
    if f.videos > MAX_VIDEOS {
        v.push(("media_ids", "MAX_1_VIDEO"));
    }
    if f.photos == 0 && f.reason.photo_required() {
        v.push(("media_ids", "PHOTO_REQUIRED"));
    }
    let min = if f.reason == Reason::DeliveryFailedContest {
        0
    } else {
        1
    };
    if f.requested_amount < min || f.requested_amount > f.total_amount {
        v.push(("requested_amount", "OUT_OF_RANGE"));
    }
    v
}

/// Jendela komplain terbuka bila `now` belum melewati `since + hours` (batas inklusif).
pub fn window_open(since: DateTime<Utc>, hours: i64, now: DateTime<Utc>) -> bool {
    now <= since + Duration::hours(hours)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    RefundFull,
    RefundPartial,
    RejectComplaint,
    DeliveryFailedUpheld,
}

impl Decision {
    pub fn parse(s: &str) -> Option<Decision> {
        match s {
            "REFUND_FULL" => Some(Decision::RefundFull),
            "REFUND_PARTIAL" => Some(Decision::RefundPartial),
            "REJECT_COMPLAINT" => Some(Decision::RejectComplaint),
            "DELIVERY_FAILED_UPHELD" => Some(Decision::DeliveryFailedUpheld),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Decision::RefundFull => "REFUND_FULL",
            Decision::RefundPartial => "REFUND_PARTIAL",
            Decision::RejectComplaint => "REJECT_COMPLAINT",
            Decision::DeliveryFailedUpheld => "DELIVERY_FAILED_UPHELD",
        }
    }
    pub fn is_refund(self) -> bool {
        matches!(self, Decision::RefundFull | Decision::RefundPartial)
    }
    /// Teks keputusan untuk template `keputusan_sengketa`.
    pub fn label(self) -> &'static str {
        match self {
            Decision::RefundFull => "refund penuh",
            Decision::RefundPartial => "refund sebagian",
            Decision::RejectComplaint => "komplain ditolak",
            Decision::DeliveryFailedUpheld => "pengantaran gagal dinyatakan sah",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DecisionError {
    #[error("Nominal wajib diisi.")]
    AmountRequired,
    #[error("Nominal melebihi total pesanan.")]
    AmountOverTotal,
    #[error("Nominal harus lebih dari nol.")]
    AmountNotPositive,
    #[error("Keputusan tidak berlaku untuk jenis sengketa ini.")]
    WrongKind,
}

/// Nominal refund akhir: `REFUND_FULL` = total (nominal dari klien diabaikan bila ada),
/// `REFUND_PARTIAL` wajib `0 < amount <= total`. Keputusan non-refund tanpa nominal. `contest` = sengketa T21.
pub fn resolve_amount(
    d: Decision,
    amount: Option<i64>,
    total: i64,
    contest: bool,
) -> Result<Option<i64>, DecisionError> {
    if contest != (d == Decision::DeliveryFailedUpheld) {
        return Err(DecisionError::WrongKind);
    }
    match d {
        Decision::RefundFull => Ok(Some(total)),
        Decision::RefundPartial => {
            let a = amount.ok_or(DecisionError::AmountRequired)?;
            if a <= 0 {
                Err(DecisionError::AmountNotPositive)
            } else if a > total {
                Err(DecisionError::AmountOverTotal)
            } else {
                Ok(Some(a))
            }
        }
        Decision::RejectComplaint | Decision::DeliveryFailedUpheld => Ok(None),
    }
}

/// Nominal ledger saat penjual setuju atau tenggat lewat: permintaan pembeli (0 = total).
pub fn accepted_amount(requested: i64, total: i64) -> i64 {
    if requested > 0 {
        requested.min(total)
    } else {
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refund {
    Pending,
    SellerClaimsPaid,
    ConfirmedByBuyer,
    ForcedByAdmin,
    Defaulted,
}

impl Refund {
    pub fn parse(s: &str) -> Option<Refund> {
        match s {
            "PENDING" => Some(Refund::Pending),
            "SELLER_CLAIMS_PAID" => Some(Refund::SellerClaimsPaid),
            "CONFIRMED_BY_BUYER" => Some(Refund::ConfirmedByBuyer),
            "FORCED_BY_ADMIN" => Some(Refund::ForcedByAdmin),
            "DEFAULTED" => Some(Refund::Defaulted),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Refund::Pending => "PENDING",
            Refund::SellerClaimsPaid => "SELLER_CLAIMS_PAID",
            Refund::ConfirmedByBuyer => "CONFIRMED_BY_BUYER",
            Refund::ForcedByAdmin => "FORCED_BY_ADMIN",
            Refund::Defaulted => "DEFAULTED",
        }
    }
    pub fn is_open(self) -> bool {
        matches!(self, Refund::Pending | Refund::SellerClaimsPaid)
    }
    /// Tepi sah ledger (T20): hanya status ledger yang berubah, order tetap `REFUNDED`.
    pub fn can_move(self, to: Refund) -> bool {
        matches!(
            (self, to),
            (Refund::Pending, Refund::SellerClaimsPaid)
                | (
                    Refund::Pending | Refund::SellerClaimsPaid,
                    Refund::ForcedByAdmin | Refund::ConfirmedByBuyer | Refund::Defaulted
                )
        )
    }
}

/// Status retur dari sisi pembeli: `[ASSUMPTION]` NONE -> PICKED_UP (penjual) -> CONFIRMED (pembeli).
pub fn return_can_move(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("NONE", "PICKED_UP") | ("PICKED_UP", "CONFIRMED")
    )
}
