//! Geografi murni: validasi `GpsFix` (BUY-GPS-02) dan jarak/kecepatan antar-fix (SEC-13).

use chrono::{DateTime, Duration, Utc};

/// Fix paling tua yang diterima (detik).
pub const MAX_FIX_AGE_SECS: i64 = 120;
/// Toleransi jam klien di depan jam server (detik).
pub const MAX_FIX_FUTURE_SECS: i64 = 30;
pub const MAX_ACCURACY_M: f64 = 5000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct GpsFix {
    pub lat: f64,
    pub lng: f64,
    pub accuracy_m: f64,
    pub captured_at: DateTime<Utc>,
    pub is_mock: bool,
}

impl GpsFix {
    /// Daftar `(field, issue)`; kosong berarti valid. Tidak mengubah state.
    pub fn validate(&self, now: DateTime<Utc>) -> Vec<(&'static str, &'static str)> {
        let mut out = vec![];
        if !self.lat.is_finite() || !(-90.0..=90.0).contains(&self.lat) {
            out.push(("lat", "OUT_OF_RANGE"));
        }
        if !self.lng.is_finite() || !(-180.0..=180.0).contains(&self.lng) {
            out.push(("lng", "OUT_OF_RANGE"));
        }
        if !self.accuracy_m.is_finite() || !(0.0..=MAX_ACCURACY_M).contains(&self.accuracy_m) {
            out.push(("accuracy_m", "OUT_OF_RANGE"));
        }
        if self.captured_at < now - Duration::seconds(MAX_FIX_AGE_SECS) {
            out.push(("captured_at", "STALE_FIX"));
        } else if self.captured_at > now + Duration::seconds(MAX_FIX_FUTURE_SECS) {
            out.push(("captured_at", "FUTURE_FIX"));
        }
        out
    }
}

/// Jarak lingkaran besar (haversine) dalam meter.
pub fn haversine_m(a: (f64, f64), b: (f64, f64)) -> f64 {
    const R: f64 = 6_371_000.0;
    let (la1, lo1, la2, lo2) = (
        a.0.to_radians(),
        a.1.to_radians(),
        b.0.to_radians(),
        b.1.to_radians(),
    );
    let h = ((la2 - la1) / 2.0).sin().powi(2)
        + la1.cos() * la2.cos() * ((lo2 - lo1) / 2.0).sin().powi(2);
    2.0 * R * h.sqrt().asin()
}

/// Kecepatan rata-rata km/jam antara dua fix; selisih waktu minimal 1 detik agar tidak membagi nol.
pub fn speed_kmh(a: (f64, f64), at: DateTime<Utc>, b: (f64, f64), bt: DateTime<Utc>) -> f64 {
    let secs = (bt - at).num_milliseconds().abs().max(1000) as f64 / 1000.0;
    haversine_m(a, b) / secs * 3.6
}

/// Jarak ditampilkan dibulatkan KE ATAS ke kelipatan 10 m (mis. 1234 m menjadi 1240 m).
pub fn round_up_10m(m: f64) -> i64 {
    ((m / 10.0).ceil() as i64) * 10
}

/// Kotak pembatas Indonesia [DERIVED]: lat -11..6, lng 95..141.
pub fn in_indonesia(lat: f64, lng: f64) -> bool {
    (-11.0..=6.5).contains(&lat) && (94.0..=141.5).contains(&lng)
}

#[cfg(test)]
mod discovery_tests {
    use super::*;

    #[test]
    fn pembulatan_10m_ke_atas() {
        assert_eq!(round_up_10m(1234.0), 1240);
        assert_eq!(round_up_10m(1240.0), 1240);
        assert_eq!(round_up_10m(0.4), 10);
    }

    #[test]
    fn bounding_box_indonesia() {
        assert!(in_indonesia(-6.2, 106.8166));
        assert!(!in_indonesia(35.68, 139.69));
    }
}

const B32: &[u8; 32] = b"0123456789bcdefghjkmnpqrstuvwxyz";

/// Geohash `len` karakter (7 karakter ≈ 150 m x 150 m) untuk kunci cache discovery.
pub fn geohash(lat: f64, lng: f64, len: usize) -> String {
    let (mut lat_r, mut lng_r) = ((-90.0_f64, 90.0_f64), (-180.0_f64, 180.0_f64));
    let (mut bit, mut ch, mut even) = (0u8, 0usize, true);
    let mut out = String::with_capacity(len);
    while out.len() < len {
        let (r, v) = if even {
            (&mut lng_r, lng)
        } else {
            (&mut lat_r, lat)
        };
        let mid = (r.0 + r.1) / 2.0;
        ch <<= 1;
        if v >= mid {
            ch |= 1;
            r.0 = mid;
        } else {
            r.1 = mid;
        }
        even = !even;
        bit += 1;
        if bit == 5 {
            out.push(B32[ch] as char);
            bit = 0;
            ch = 0;
        }
    }
    out
}

#[cfg(test)]
mod geohash_tests {
    use super::*;

    #[test]
    fn geohash_dikenal() {
        // titik acuan umum: (57.64911, 10.40744) -> u4pruyd
        assert_eq!(geohash(57.64911, 10.40744, 7), "u4pruyd");
        assert_eq!(geohash(-6.2, 106.8166, 7).len(), 7);
        assert_eq!(geohash(-6.2, 106.8166, 7), geohash(-6.20001, 106.81661, 7));
    }
}
