//! Kelayakan dua arah (FRD §3.6): pembeli di dalam jangkauan toko DAN dalam filter pembeli.

/// Radius efektif toko: `LEAST(delivery_radius_m, radius_global_max_m)`.
pub fn effective_radius_m(delivery_radius_m: i64, global_max_m: i64) -> i64 {
    delivery_radius_m.min(global_max_m)
}

/// `store_active` = status ACTIVE (terverifikasi). Tepat di batas dianggap masuk (`ST_DWithin` inklusif).
pub fn eligible(
    store_active: bool,
    delivery_radius_m: i64,
    global_min_m: i64,
    global_max_m: i64,
    distance_m: f64,
    filter_m: i64,
) -> bool {
    store_active
        && delivery_radius_m >= global_min_m
        && distance_m <= effective_radius_m(delivery_radius_m, global_max_m) as f64
        && distance_m <= filter_m as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dua_arah() {
        assert!(eligible(true, 3000, 200, 10_000, 800.0, 5000));
        // pembeli di luar radius toko walau di dalam filter
        assert!(!eligible(true, 1000, 200, 10_000, 2000.0, 5000));
        // di dalam radius toko tapi di luar filter pembeli
        assert!(!eligible(true, 3000, 200, 10_000, 2000.0, 1000));
    }

    #[test]
    fn tepi_batas_dan_status() {
        assert!(eligible(true, 1000, 200, 10_000, 1000.0, 1000));
        assert!(!eligible(true, 1000, 200, 10_000, 1000.1, 5000));
        assert!(!eligible(false, 3000, 200, 10_000, 100.0, 5000));
        assert!(!eligible(true, 100, 200, 10_000, 50.0, 5000));
        // dibatasi radius global
        assert!(!eligible(true, 20_000, 200, 5000, 6000.0, 10_000));
    }
}
