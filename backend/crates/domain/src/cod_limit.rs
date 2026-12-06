//! Batas COD per tier pembeli (FRD §4.0; REGULAR `[DERIVED]`) dan blokir sementara.

use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    New,
    Regular,
    Trusted,
}

impl Tier {
    pub fn parse(s: &str) -> Self {
        match s {
            "TRUSTED" => Self::Trusted,
            "REGULAR" => Self::Regular,
            _ => Self::New,
        }
    }
}

pub fn limit_for(tier: Tier, new: i64, regular: i64, trusted: i64) -> i64 {
    match tier {
        Tier::New => new,
        Tier::Regular => regular,
        Tier::Trusted => trusted,
    }
}

pub fn exceeds(total: i64, limit: i64) -> bool {
    total > limit
}

/// `COD_BLOCKED` bila `cod_blocked_until` masih di masa depan.
pub fn blocked(until: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    until.is_some_and(|u| u > now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn batas_per_tier() {
        assert_eq!(limit_for(Tier::New, 150_000, 500_000, 1_000_000), 150_000);
        assert_eq!(
            limit_for(Tier::Regular, 150_000, 500_000, 1_000_000),
            500_000
        );
        assert_eq!(
            limit_for(Tier::Trusted, 150_000, 500_000, 1_000_000),
            1_000_000
        );
    }

    #[test]
    fn tepat_di_batas_boleh() {
        assert!(!exceeds(150_000, 150_000));
        assert!(exceeds(150_001, 150_000));
    }

    #[test]
    fn parse_tier_tak_dikenal_jadi_new() {
        assert_eq!(Tier::parse("TRUSTED"), Tier::Trusted);
        assert_eq!(Tier::parse("REGULAR"), Tier::Regular);
        assert_eq!(Tier::parse("X"), Tier::New);
    }

    #[test]
    fn blokir_sementara() {
        let now = Utc::now();
        assert!(blocked(Some(now + Duration::hours(1)), now));
        assert!(!blocked(Some(now - Duration::seconds(1)), now));
        assert!(!blocked(None, now));
    }
}
