//! Skor risiko fix GPS (SEC-13, §7.2). Murni: pemanggil menyediakan fix sebelumnya dan ambang dari settings.

use crate::geo::{haversine_m, speed_kmh, GpsFix};
use chrono::{DateTime, Utc};

/// Kecepatan antar-fix di atas ini mustahil bagi pembeli/penjual (km/jam).
pub const MAX_PLAUSIBLE_KMH: f64 = 200.0;
/// Perpindahan kecil dianggap jitter GPS walau selang waktunya sangat pendek (m).
pub const MIN_JUMP_M: f64 = 500.0;
/// Akurasi di atas ini dianggap rendah (m).
pub const LOW_ACCURACY_M: f64 = 100.0;

pub const SCORE_HARD: u32 = 100;
pub const SCORE_ACCURACY_LOW: u32 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    MockFlag,
    ImpossibleSpeed,
    AccuracyAnomaly,
}

impl Event {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MockFlag => "MOCK_FLAG",
            Self::ImpossibleSpeed => "IMPOSSIBLE_SPEED",
            Self::AccuracyAnomaly => "ACCURACY_ANOMALY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Challenge,
    Block,
}

#[derive(Debug, Clone, Copy)]
pub struct Thresholds {
    pub challenge_min: u32,
    pub block_min: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessment {
    pub score: u32,
    pub decision: Decision,
    pub events: Vec<Event>,
    pub accuracy_low: bool,
}

/// `prev`: fix terakhir pengguna (posisi dan waktu tangkap), bila ada.
pub fn assess(
    fix: &GpsFix,
    prev: Option<((f64, f64), DateTime<Utc>)>,
    th: Thresholds,
) -> Assessment {
    let mut score = 0;
    let mut events = vec![];
    if fix.is_mock {
        events.push(Event::MockFlag);
        score += SCORE_HARD;
    }
    if fix.accuracy_m == 0.0 {
        events.push(Event::AccuracyAnomaly);
        score += SCORE_HARD;
    }
    if let Some((p, t)) = prev {
        let here = (fix.lat, fix.lng);
        if haversine_m(p, here) > MIN_JUMP_M
            && speed_kmh(p, t, here, fix.captured_at) > MAX_PLAUSIBLE_KMH
        {
            events.push(Event::ImpossibleSpeed);
            score += SCORE_HARD;
        }
    }
    let accuracy_low = fix.accuracy_m > LOW_ACCURACY_M;
    if accuracy_low {
        score += SCORE_ACCURACY_LOW;
    }
    let decision = if score >= th.block_min {
        Decision::Block
    } else if score >= th.challenge_min {
        Decision::Challenge
    } else {
        Decision::Allow
    };
    Assessment {
        score,
        decision,
        events,
        accuracy_low,
    }
}
