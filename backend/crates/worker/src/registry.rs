//! Registri tipe job (SYS-01). Handler milik change lain didaftarkan sebagai kontrak: sampai pemiliknya
//! menimpa dengan `Runner::register`, job tipe itu gagal terlihat (`OWNER_HANDLER_PENDING`) dan akhirnya
//! dead-letter dengan alert, bukan selesai diam-diam.

use crate::runner::Runner;

pub mod job_type {
    pub const AUTO_CANCEL_SELLER_TIMEOUT: &str = "AUTO_CANCEL_SELLER_TIMEOUT";
    pub const SELLER_REMINDER_1: &str = "SELLER_REMINDER_1";
    pub const SELLER_REMINDER_2: &str = "SELLER_REMINDER_2";
    pub const AUTO_CANCEL_NOT_DISPATCHED: &str = "AUTO_CANCEL_NOT_DISPATCHED";
    pub const OUT_FOR_DELIVERY_OVERDUE: &str = "OUT_FOR_DELIVERY_OVERDUE";
    pub const COMPLETE_ORDER: &str = "COMPLETE_ORDER";
    pub const DISPUTE_SELLER_DEADLINE: &str = "DISPUTE_SELLER_DEADLINE";
    pub const DISPUTE_ADMIN_SLA_ALERT: &str = "DISPUTE_ADMIN_SLA_ALERT";
    pub const REFUND_SETTLEMENT_CHECK: &str = "REFUND_SETTLEMENT_CHECK";
    pub const PURGE_EXPIRED_OTP: &str = "PURGE_EXPIRED_OTP";
    pub const PURGE_EXPIRED_TOKENS: &str = "PURGE_EXPIRED_TOKENS";
    pub const RELEASE_COD_BAN: &str = "RELEASE_COD_BAN";
    pub const STRIKE_DECAY: &str = "STRIKE_DECAY";
    /// `[DERIVED]` (T21).
    pub const FINALIZE_DELIVERY_FAILED: &str = "FINALIZE_DELIVERY_FAILED";
    /// media-upload-pipeline 1.9 (SYS-05).
    pub const PURGE_ORPHAN_MEDIA: &str = "PURGE_ORPHAN_MEDIA";
    /// buyer-profile-reviews-privacy (PRV-02, PRV-03) [DERIVED].
    pub const ANONYMISE_USER: &str = "ANONYMISE_USER";
    pub const EXPORT_USER_DATA: &str = "EXPORT_USER_DATA";
    pub const PURGE_DISPUTE_EVIDENCE: &str = "PURGE_DISPUTE_EVIDENCE";
    pub const PURGE_KYC: &str = "PURGE_KYC";
}

pub const KNOWN_JOB_TYPES: [&str; 19] = [
    job_type::AUTO_CANCEL_SELLER_TIMEOUT,
    job_type::SELLER_REMINDER_1,
    job_type::SELLER_REMINDER_2,
    job_type::AUTO_CANCEL_NOT_DISPATCHED,
    job_type::OUT_FOR_DELIVERY_OVERDUE,
    job_type::COMPLETE_ORDER,
    job_type::DISPUTE_SELLER_DEADLINE,
    job_type::DISPUTE_ADMIN_SLA_ALERT,
    job_type::REFUND_SETTLEMENT_CHECK,
    job_type::PURGE_EXPIRED_OTP,
    job_type::PURGE_EXPIRED_TOKENS,
    job_type::RELEASE_COD_BAN,
    job_type::STRIKE_DECAY,
    job_type::FINALIZE_DELIVERY_FAILED,
    job_type::PURGE_ORPHAN_MEDIA,
    job_type::ANONYMISE_USER,
    job_type::EXPORT_USER_DATA,
    job_type::PURGE_DISPUTE_EVIDENCE,
    job_type::PURGE_KYC,
];

pub fn is_known(job_type: &str) -> bool {
    KNOWN_JOB_TYPES.contains(&job_type)
}

/// Tipe yang logikanya dimiliki change lain (lihat proposal Non-goals). Dipanggil sebelum handler
/// nyata didaftarkan, sehingga pemilik cukup memanggil `register` untuk tipenya.
const OWNED_ELSEWHERE: [&str; 2] = [job_type::PURGE_EXPIRED_OTP, job_type::PURGE_EXPIRED_TOKENS];

pub fn register_owner_placeholders(runner: &mut Runner) {
    for t in OWNED_ELSEWHERE {
        runner.register(t, |_| async { Err("OWNER_HANDLER_PENDING".to_owned()) });
    }
}
