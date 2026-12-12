//! Ongkir estimasi (FRD §3.6, BUY-CHK): FREE, FLAT, atau TIERED menurut jarak.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tier {
    pub up_to_m: i64,
    pub fee: i64,
}

/// Ongkir untuk `distance_m`. TIERED: tier pertama yang memuat jarak; bila melewati tier terakhir
/// (masih dalam radius layanan) tarif tier terakhir dipakai [DERIVED].
pub fn compute_delivery_fee(mode: &str, flat: i64, tiers: &[Tier], distance_m: i64) -> i64 {
    match mode {
        "FLAT" => flat,
        "TIERED" => {
            let mut sorted = tiers.to_vec();
            sorted.sort_by_key(|t| t.up_to_m);
            sorted
                .iter()
                .find(|t| distance_m <= t.up_to_m)
                .or(sorted.last())
                .map_or(0, |t| t.fee)
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIERS: [Tier; 2] = [
        Tier {
            up_to_m: 1000,
            fee: 0,
        },
        Tier {
            up_to_m: 3000,
            fee: 5000,
        },
    ];

    #[test]
    fn free_dan_flat() {
        assert_eq!(compute_delivery_fee("FREE", 7000, &[], 500), 0);
        assert_eq!(compute_delivery_fee("FLAT", 7000, &[], 500), 7000);
    }

    #[test]
    fn tiered_tepi_dan_melewati_tier_terakhir() {
        assert_eq!(compute_delivery_fee("TIERED", 0, &TIERS, 1000), 0);
        assert_eq!(compute_delivery_fee("TIERED", 0, &TIERS, 1500), 5000);
        assert_eq!(compute_delivery_fee("TIERED", 0, &TIERS, 4200), 5000);
        assert_eq!(compute_delivery_fee("TIERED", 0, &[], 100), 0);
    }
}
