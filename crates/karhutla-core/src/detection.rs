use crate::UtcMinutes;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Satellite {
    SNpp,
    Noaa20,
    Noaa21,
}

impl Satellite {
    /// The name people use.
    pub fn name(self) -> &'static str {
        match self {
            Self::SNpp => "S-NPP",
            Self::Noaa20 => "NOAA-20",
            Self::Noaa21 => "NOAA-21",
        }
    }

    /// The short code FIRMS uses.
    pub fn code(self) -> &'static str {
        match self {
            Self::SNpp => "N",
            Self::Noaa20 => "N20",
            Self::Noaa21 => "N21",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Confidence {
    Low,
    Nominal,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DayNight {
    Day,
    Night,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Detection {
    pub lat: f64,
    pub lon: f64,
    pub scan_km: f64,
    pub track_km: f64,
    pub time: UtcMinutes,
    pub satellite: Satellite,
    pub confidence: Confidence,
    pub frp_mw: f64,
    pub day_night: DayNight,
    /// FIRMS `type`; present only in standard-processing files.
    pub kind: Option<u8>,
}

/// Total order over every field, so sorting never depends on input order.
pub fn canonical_cmp(a: &Detection, b: &Detection) -> Ordering {
    a.time
        .cmp(&b.time)
        .then_with(|| a.lat.total_cmp(&b.lat))
        .then_with(|| a.lon.total_cmp(&b.lon))
        .then_with(|| a.satellite.cmp(&b.satellite))
        .then_with(|| a.scan_km.total_cmp(&b.scan_km))
        .then_with(|| a.track_km.total_cmp(&b.track_km))
        .then_with(|| a.confidence.cmp(&b.confidence))
        .then_with(|| a.frp_mw.total_cmp(&b.frp_mw))
        .then_with(|| a.day_night.cmp(&b.day_night))
        .then_with(|| a.kind.cmp(&b.kind))
}

/// Degrees; edges are inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BBox {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl BBox {
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        lon >= self.west && lon <= self.east && lat >= self.south && lat <= self.north
    }
}
