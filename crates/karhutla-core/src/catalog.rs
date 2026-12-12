//! The result of tracking: events and the filter report.
use crate::geo::Cell;
use crate::{BBox, Detection, UtcMinutes};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyShift {
    /// Days since 1970-01-01 (UTC).
    pub day: i64,
    pub lat: f64,
    pub lon: f64,
    /// From the previous active day; `None` on the first.
    pub distance_m: Option<f64>,
    pub bearing_deg: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    /// Indices into `Catalog::detections`, ascending.
    pub members: Vec<usize>,
    pub first: UtcMinutes,
    pub last: UtcMinutes,
    /// `(lat, lon)`
    pub centroid: (f64, f64),
    pub bbox: BBox,
    pub footprint: Vec<Cell>,
    /// Area of the detection footprint. This is not burned area.
    pub footprint_area_ha: f64,
    pub frp_total_mw: f64,
    pub frp_max_mw: f64,
    pub daily: Vec<DailyShift>,
    pub peat_pct: Option<f64>,
    pub landcover_pct: BTreeMap<u8, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub detections: Vec<Detection>,
    /// Event index of each detection.
    pub event_of: Vec<usize>,
    pub events: Vec<Event>,
}

/// How non-vegetation sources were removed for one satellite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StaticFilter {
    TypeColumn,
    Mask,
    Mixed,
    None,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FilterReport {
    pub input: usize,
    pub kept: usize,
    pub dropped: BTreeMap<String, usize>,
    pub static_filter: BTreeMap<String, StaticFilter>,
}

/// A categorical raster that can be asked for the class at a point.
pub trait CellSampler {
    fn sample(&self, lat: f64, lon: f64) -> Option<u8>;
}
