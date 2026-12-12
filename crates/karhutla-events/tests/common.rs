#![allow(dead_code)]
use karhutla_core::*;

pub fn det(minute: i64, lat: f64, lon: f64) -> Detection {
    Detection {
        lat,
        lon,
        scan_km: 0.375,
        track_km: 0.375,
        time: UtcMinutes(minute),
        satellite: Satellite::SNpp,
        confidence: Confidence::Nominal,
        frp_mw: 1.0,
        day_night: DayNight::Day,
        kind: None,
    }
}
