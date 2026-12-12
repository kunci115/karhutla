use crate::grid;
use karhutla_core::geo::{chord_m, dist2, unit_xyz_m};
use karhutla_core::{
    canonical_cmp, BBox, Confidence, Detection, FilterReport, Satellite, StaticFilter,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilterConfig {
    pub drop_low_confidence: bool,
    pub satellites: Vec<Satellite>,
    /// Untyped rows this close to a known static source are removed.
    pub static_radius_m: f64,
    pub bbox: Option<BBox>,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            drop_low_confidence: true,
            satellites: vec![Satellite::SNpp, Satellite::Noaa20],
            static_radius_m: 500.0,
            bbox: None,
        }
    }
}

/// Deduplicate and filter. The result is canonically sorted.
pub fn filter(
    mut detections: Vec<Detection>,
    cfg: &FilterConfig,
) -> (Vec<Detection>, FilterReport) {
    let mut report = FilterReport {
        input: detections.len(),
        ..Default::default()
    };
    detections.sort_by(canonical_cmp);

    let mask = StaticMask::new(&detections, cfg.static_radius_m);

    // (has typed rows, has untyped rows) per satellite
    let mut typing: BTreeMap<&str, (bool, bool)> = BTreeMap::new();
    for d in &detections {
        let e = typing.entry(d.satellite.code()).or_default();
        if d.kind.is_some() {
            e.0 = true;
        } else {
            e.1 = true;
        }
    }
    for (code, (typed, untyped)) in typing {
        let how = match (typed, untyped) {
            (true, false) => StaticFilter::TypeColumn,
            (true, true) => StaticFilter::Mixed,
            _ if mask.is_empty() => StaticFilter::None,
            _ => StaticFilter::Mask,
        };
        report.static_filter.insert(code.to_string(), how);
    }

    let before = detections.len();
    detections.dedup();
    let duplicates = before - detections.len();
    if duplicates > 0 {
        report.dropped.insert("duplicate".into(), duplicates);
    }

    detections.retain(|d| {
        let reason = if matches!(d.kind, Some(1..=3)) {
            "static_type"
        } else if d.kind.is_none() && mask.covers(d) {
            "static_mask"
        } else if cfg.drop_low_confidence && d.confidence == Confidence::Low {
            "low_confidence"
        } else if !cfg.satellites.contains(&d.satellite) {
            "satellite"
        } else if cfg.bbox.is_some_and(|b| !b.contains(d.lat, d.lon)) {
            "outside_bbox"
        } else {
            return true;
        };
        *report.dropped.entry(reason.into()).or_default() += 1;
        false
    });
    report.kept = detections.len();
    (detections, report)
}

/// Locations of every row typed 1–3 in the input.
struct StaticMask {
    side: f64,
    buckets: BTreeMap<grid::Key, Vec<[f64; 3]>>,
}

impl StaticMask {
    fn new(detections: &[Detection], radius_m: f64) -> Self {
        let side = chord_m(radius_m).max(1.0);
        let mut buckets: BTreeMap<grid::Key, Vec<[f64; 3]>> = BTreeMap::new();
        for d in detections.iter().filter(|d| matches!(d.kind, Some(1..=3))) {
            let p = unit_xyz_m(d.lat, d.lon);
            buckets.entry(grid::key(p, side)).or_default().push(p);
        }
        Self { side, buckets }
    }

    fn is_empty(&self) -> bool {
        self.buckets.is_empty()
    }

    fn covers(&self, d: &Detection) -> bool {
        let p = unit_xyz_m(d.lat, d.lon);
        grid::around(grid::key(p, self.side)).any(|k| {
            self.buckets
                .get(&k)
                .is_some_and(|v| v.iter().any(|q| dist2(p, *q) <= self.side * self.side))
        })
    }
}
