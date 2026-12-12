//! gps-integrity 1.2: skor risiko dan heuristik (N04, N05, E02, M02).
use chrono::{Duration, TimeZone, Utc};
use domain::geo::{haversine_m, GpsFix};
use domain::gps_risk::{assess, Decision, Event, Thresholds};

const TH: Thresholds = Thresholds {
    challenge_min: 30,
    block_min: 70,
};
const JAKARTA: (f64, f64) = (-6.2001, 106.8166);
const SURABAYA: (f64, f64) = (-7.2575, 112.7521);

fn fix(p: (f64, f64), acc: f64, mock: bool) -> GpsFix {
    GpsFix {
        lat: p.0,
        lng: p.1,
        accuracy_m: acc,
        captured_at: Utc.with_ymd_and_hms(2026, 12, 5, 10, 1, 0).unwrap(),
        is_mock: mock,
    }
}

fn t0() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 5, 10, 0, 0).unwrap()
}

#[test]
fn haversine_jakarta_surabaya_sekitar_660_km() {
    let km = haversine_m(JAKARTA, SURABAYA) / 1000.0;
    assert!((650.0..680.0).contains(&km), "{km}");
}

#[test]
fn fix_normal_allow() {
    let a = assess(&fix(JAKARTA, 8.5, false), None, TH);
    assert_eq!((a.score, a.decision), (0, Decision::Allow));
    assert!(a.events.is_empty());
}

#[test]
fn n04_m02_lompat_jakarta_surabaya_60_detik_block() {
    let a = assess(&fix(SURABAYA, 8.0, false), Some((JAKARTA, t0())), TH);
    assert_eq!(a.decision, Decision::Block);
    assert_eq!(a.events, vec![Event::ImpossibleSpeed]);
}

#[test]
fn perpindahan_wajar_naik_motor_tidak_diblokir() {
    // ~5 km dalam 60 dtk = 300 km/jam akan diblokir; 1 km dalam 60 dtk = 60 km/jam lolos.
    let near = (-6.2091, 106.8166);
    let a = assess(&fix(near, 8.0, false), Some((JAKARTA, t0())), TH);
    assert_eq!(a.decision, Decision::Allow);
}

#[test]
fn jitter_kecil_dengan_selang_pendek_diabaikan() {
    let mut f = fix((-6.20015, 106.8166), 8.0, false);
    f.captured_at = t0() + Duration::seconds(1);
    let a = assess(&f, Some((JAKARTA, t0())), TH);
    assert_eq!(a.decision, Decision::Allow);
}

#[test]
fn n05_akurasi_nol_block() {
    let a = assess(&fix(JAKARTA, 0.0, false), None, TH);
    assert_eq!(a.decision, Decision::Block);
    assert_eq!(a.events, vec![Event::AccuracyAnomaly]);
}

#[test]
fn e02_akurasi_150_challenge_tanpa_event() {
    let a = assess(&fix(JAKARTA, 150.0, false), None, TH);
    assert_eq!(a.decision, Decision::Challenge);
    assert!(a.accuracy_low && a.events.is_empty());
}

#[test]
fn mock_flag_block_dan_ambang_dapat_diatur() {
    let a = assess(&fix(JAKARTA, 8.0, true), None, TH);
    assert_eq!(
        (a.decision, a.events),
        (Decision::Block, vec![Event::MockFlag])
    );
    let lax = Thresholds {
        challenge_min: 50,
        block_min: 90,
    };
    assert_eq!(
        assess(&fix(JAKARTA, 150.0, false), None, lax).decision,
        Decision::Allow
    );
}
