//! Registri skema `system_settings`: tipe dan rentang tiap key (design.md Gate 0 = FRD §4.0 + `[DERIVED]`).
//! Satu-satunya tempat aturan rentang; tidak ada angka batas di tempat lain.

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Bilangan bulat JSON dalam `[min, max]` (`max = None` = tanpa batas atas).
    Int {
        min: i64,
        max: Option<i64>,
    },
    Bool,
    Enum(&'static [&'static str]),
    SemVer,
    /// Daftar tidak kosong berisi bilangan bulat >= 1.
    IntList,
    /// Daftar string (boleh kosong), maks 500 item, tiap item 1-50 karakter.
    StrList,
    /// Teks bebas dengan panjang karakter `[min, max]` (setelah trim).
    Text {
        min: usize,
        max: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingError {
    #[error("Nilai di luar rentang yang diizinkan.")]
    OutOfRange,
    #[error("Tipe nilai tidak sesuai.")]
    WrongType,
    #[error("Pengaturan tidak ditemukan.")]
    UnknownKey,
}

const fn int(min: i64, max: i64) -> Rule {
    Rule::Int {
        min,
        max: Some(max),
    }
}
const fn at_least(min: i64) -> Rule {
    Rule::Int { min, max: None }
}

/// Semua key yang disemai `9000_seed.sql` (34 + 4 login [DERIVED]) beserta aturannya.
const RULES: [(&str, Rule); 85] = [
    ("radius_global_min_m", int(200, 2000)),
    ("radius_global_max_m", int(2000, 25000)),
    ("buyer_radius_options_m", Rule::IntList),
    ("seller_response_timeout_sec", int(120, 1800)),
    ("dispatch_deadline_min", int(30, 240)),
    ("out_for_delivery_max_min", int(60, 360)),
    ("buyer_free_cancel_window_sec", int(0, 900)),
    ("complaint_window_hours", int(6, 72)),
    ("dispute_seller_response_hours", int(6, 72)),
    ("dispute_admin_sla_hours", int(24, 168)),
    ("refund_settlement_hours", int(12, 120)),
    ("handover_max_distance_m", int(50, 500)),
    ("address_gps_mismatch_m", int(100, 2000)),
    ("store_map_precision_m", int(50, 1000)),
    ("cod_max_amount_new_buyer", at_least(0)),
    ("cod_max_amount_trusted", at_least(0)),
    ("max_active_orders_per_buyer", int(1, 10)),
    ("max_orders_per_buyer_per_day", at_least(1)),
    ("strike_threshold_cod_ban", at_least(1)),
    ("strike_threshold_suspend", at_least(1)),
    ("otp_ttl_sec", at_least(1)),
    ("otp_max_attempts", at_least(1)),
    ("otp_resend_cooldown_sec", at_least(0)),
    ("maintenance_mode", Rule::Bool),
    ("min_app_version.buyer", Rule::SemVer),
    ("min_app_version.seller", Rule::SemVer),
    ("mock_gps_policy", Rule::Enum(&["BLOCK", "WARN"])),
    // store-onboarding-kyc 0020 [DERIVED]
    ("store_location_change_cooldown_days", int(1, 365)),
    // gps-integrity [DERIVED]
    ("gps_risk_challenge_min", int(1, 100)),
    ("gps_risk_block_min", int(1, 100)),
    ("platform_fee_percent", int(0, 30)),
    ("integrity_mode", Rule::Enum(&["STUB", "REAL"])),
    ("delivery_failed_contest_hours", int(1, 72)),
    // disputes-refunds [DERIVED]
    ("dispute_buyer_message_limit", int(1, 50)),
    ("strike_threshold_blacklist", int(2, 50)),
    ("cod_ban_days", int(1, 90)),
    ("strike_window_days", int(7, 365)),
    ("buyer_suspend_days", int(1, 365)),
    ("seller_demote_ratio_pct", int(1, 100)),
    ("seller_demote_min_orders", int(1, 1000)),
    ("seller_demote_window_days", int(1, 90)),
    ("seller_strike_warn_threshold", int(1, 50)),
    ("seller_strike_suspend_threshold", int(2, 50)),
    ("regular_min_orders", int(1, 1000)),
    ("trusted_min_orders", int(1, 10000)),
    ("trusted_min_avg_rating_x10", int(10, 50)),
    ("pattern_cancel_per_device_24h", int(2, 1000)),
    ("pattern_accounts_per_device", int(2, 100)),
    ("pattern_repeat_store_cancel", int(2, 100)),
    ("mock_gps_strike_incidents", int(2, 100)),
    (
        "cancel_during_delivery_min_seller_distance_m",
        int(100, 1000),
    ),
    ("seller_address_visible_days", int(1, 30)),
    ("seller_offline_after_min", int(30, 1440)),
    ("auto_close_after_missed_orders", int(1, 10)),
    ("delivery_failed_min_wait_min", int(5, 60)),
    // auth-rbac-isolation 2.2 [DERIVED]
    ("login_max_failures", int(3, 20)),
    ("login_fail_window_sec", int(60, 86_400)),
    ("login_lock_base_sec", int(60, 86_400)),
    ("login_lock_max_sec", int(900, 604_800)),
    // auth-rbac-isolation 2.8 [DERIVED]
    ("device_max_buyer_accounts", int(1, 10)),
    // auth-rbac-isolation 3.1-3.2 [DERIVED]
    ("admin_session_ttl_hours", int(1, 24)),
    ("admin_reauth_window_sec", int(60, 3_600)),
    // hardening-release 0032 [DERIVED]
    ("auth_min_iat", at_least(0)),
    ("admin_mfa_token_ttl_sec", int(60, 900)),
    // notifications-worker 0016 [DERIVED]
    ("seller_notify_extension_sec", int(60, 1800)),
    ("seller_notify_last_seen_sec", int(10, 600)),
    ("strike_seller_auto_cancel_days", int(1, 365)),
    // media-upload-pipeline 0017 [DERIVED]
    ("media_presign_ttl_sec", int(60, 3_600)),
    ("media_signed_url_ttl_sec", int(1, 60)),
    // catalog-products 0023 [VERIFY isi]
    ("prohibited_keywords", Rule::StrList),
    ("allow_non_id", Rule::Bool),
    // cart-checkout-cod 0025 [DERIVED]
    ("cod_max_amount_regular", at_least(0)),
    ("order_max_lines", int(1, 100)),
    // order-lifecycle-handover 0026 [DERIVED]
    ("dispatch_radius_tolerance_m", int(0, 1000)),
    ("require_handover_photo", Rule::Bool),
    ("mask_phone", Rule::Bool),
    ("strike_expiry_days", int(1, 365)),
    // buyer-profile-reviews-privacy 0030 [DERIVED]
    ("tos_version", Rule::Text { min: 1, max: 20 }),
    ("privacy_version", Rule::Text { min: 1, max: 20 }),
    ("export_cooldown_hours", int(1, 720)),
    ("export_file_ttl_hours", int(1, 168)),
    ("retention_dispute_evidence_months", int(1, 120)),
    ("retention_kyc_months", int(1, 120)),
    ("retention_audit_years", int(5, 50)),
    ("dpo_contact", Rule::Text { min: 0, max: 200 }),
];

/// Daftar key (untuk tes kesesuaian dengan seed).
pub const KEYS: [&str; RULES.len()] = {
    let mut out = [""; RULES.len()];
    let mut i = 0;
    while i < RULES.len() {
        out[i] = RULES[i].0;
        i += 1;
    }
    out
};

pub fn rule(key: &str) -> Option<Rule> {
    RULES.iter().find(|(k, _)| *k == key).map(|(_, r)| *r)
}

fn is_semver(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()))
}

pub fn validate(key: &str, value: &Value) -> Result<(), SettingError> {
    let rule = rule(key).ok_or(SettingError::UnknownKey)?;
    match rule {
        Rule::Int { min, max } => {
            let n = value.as_i64().ok_or(SettingError::WrongType)?;
            if n < min || max.is_some_and(|m| n > m) {
                return Err(SettingError::OutOfRange);
            }
        }
        Rule::Bool => {
            value.as_bool().ok_or(SettingError::WrongType)?;
        }
        Rule::Enum(allowed) => {
            let s = value.as_str().ok_or(SettingError::WrongType)?;
            if !allowed.contains(&s) {
                return Err(SettingError::OutOfRange);
            }
        }
        Rule::SemVer => {
            let s = value.as_str().ok_or(SettingError::WrongType)?;
            if !is_semver(s) {
                return Err(SettingError::OutOfRange);
            }
        }
        Rule::IntList => {
            let items = value.as_array().ok_or(SettingError::WrongType)?;
            if items.is_empty() || items.len() > 8 {
                return Err(SettingError::OutOfRange);
            }
            for item in items {
                if item.as_i64().ok_or(SettingError::WrongType)? < 1 {
                    return Err(SettingError::OutOfRange);
                }
            }
        }
        Rule::Text { min, max } => {
            let n = value
                .as_str()
                .ok_or(SettingError::WrongType)?
                .trim()
                .chars()
                .count();
            if n < min || n > max {
                return Err(SettingError::OutOfRange);
            }
        }
        Rule::StrList => {
            let items = value.as_array().ok_or(SettingError::WrongType)?;
            if items.len() > 500 {
                return Err(SettingError::OutOfRange);
            }
            for item in items {
                let n = item
                    .as_str()
                    .ok_or(SettingError::WrongType)?
                    .trim()
                    .chars()
                    .count();
                if !(1..=50).contains(&n) {
                    return Err(SettingError::OutOfRange);
                }
            }
        }
    }
    Ok(())
}
