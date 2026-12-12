//! The validation report.
use crate::spatial::{cell_window, patches, score_spatial, size_class, SpatialScore};
use crate::{
    match_detections, reference::coordinate, reference::read_columns, score_segmentation, RefPixel,
    SegmentationScore, ValidateError,
};
use karhutla_core::geo::{cell_center, cell_of, Cell};
use karhutla_core::{BBox, Catalog, CellSampler};
use karhutla_events::{track, SameDayLinker, SingletonLinker, SpaceTimeLinker};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct Segmentation {
    pub space_time: SegmentationScore,
    pub baseline_singleton: SegmentationScore,
    pub baseline_same_day: SegmentationScore,
}

#[derive(Debug, Clone, Serialize)]
pub struct Points {
    pub burned_total: usize,
    pub burned_inside: usize,
    pub unburned_total: usize,
    pub unburned_inside: usize,
}

/// A labelled reference point for a cross-check.
#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
    pub burned: bool,
}

/// CSV with columns `lat,lon,burned` (0 or 1).
pub fn read_points(path: &Path) -> Result<Vec<Point>, ValidateError> {
    read_columns(path, ["lat", "lon", "burned"])?
        .into_iter()
        .map(|(line, f)| {
            let burned = match f[2].as_str() {
                "0" => Some(false),
                "1" => Some(true),
                _ => None,
            };
            match (coordinate(&f[0], 90.0), coordinate(&f[1], 180.0), burned) {
                (Some(lat), Some(lon), Some(burned)) => Ok(Point { lat, lon, burned }),
                _ => Err(ValidateError::File {
                    path: crate::reference::name(path),
                    message: format!("line {line}: invalid point"),
                }),
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub config: serde_json::Value,
    pub events: usize,
    pub detections: usize,
    /// Detections in the largest event; watches for chain merging.
    pub largest_event: usize,
    pub segmentation: Option<Segmentation>,
    pub spatial: SpatialScore,
    pub spatial_peat: Option<SpatialScore>,
    pub spatial_non_peat: Option<SpatialScore>,
    /// Share of burned area missed, by reference patch size (ha).
    pub omission_by_patch_size: BTreeMap<String, f64>,
    /// Share of footprint not burned, by event footprint size (ha).
    pub commission_by_event_size: BTreeMap<String, f64>,
    pub points: Option<Points>,
}

pub struct ReportInput<'a> {
    pub catalog: &'a Catalog,
    pub linker: SpaceTimeLinker,
    pub bbox: BBox,
    pub burned: &'a BTreeMap<Cell, f64>,
    pub reference: Option<&'a [RefPixel]>,
    pub peat: Option<&'a dyn CellSampler>,
    pub points: Option<&'a [Point]>,
    pub config: serde_json::Value,
}

pub fn build_report(input: ReportInput) -> Report {
    let catalog = input.catalog;
    let (low, high) = cell_window(input.bbox);
    let inside = |c: Cell| c.x >= low.x && c.x <= high.x && c.y >= low.y && c.y <= high.y;
    let footprint: BTreeSet<Cell> = catalog
        .events
        .iter()
        .flat_map(|e| e.footprint.iter().copied())
        .filter(|&c| inside(c))
        .collect();

    let segmentation = input.reference.map(|refs| {
        let matches = match_detections(&catalog.detections, refs, 1000.0, 3);
        let score = |c: &Catalog| score_segmentation(c, refs, &matches);
        let same_day = SameDayLinker {
            radius_m: input.linker.radius_m,
        };
        Segmentation {
            space_time: score(catalog),
            baseline_singleton: score(&track(&catalog.detections, &SingletonLinker)),
            baseline_same_day: score(&track(&catalog.detections, &same_day)),
        }
    });

    let by_peat = |wanted: u8| {
        input.peat.map(|s| {
            score_spatial(&footprint, input.burned, &|c| {
                let (lat, lon) = cell_center(c);
                s.sample(lat, lon) == Some(wanted)
            })
        })
    };

    // (missed, burned) per patch class
    let mut omission: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for (cells, area) in patches(input.burned) {
        let e = omission.entry(size_class(area)).or_default();
        for c in cells {
            if !footprint.contains(&c) {
                e.0 += input.burned[&c];
            }
            e.1 += input.burned[&c];
        }
    }
    let mut class_cells: BTreeMap<&str, BTreeSet<Cell>> = BTreeMap::new();
    for e in &catalog.events {
        class_cells
            .entry(size_class(e.footprint_area_ha))
            .or_default()
            .extend(e.footprint.iter().copied().filter(|&c| inside(c)));
    }

    let points = input.points.map(|points| {
        let mut p = Points {
            burned_total: 0,
            burned_inside: 0,
            unburned_total: 0,
            unburned_inside: 0,
        };
        for q in points.iter().filter(|q| input.bbox.contains(q.lat, q.lon)) {
            let hit = usize::from(footprint.contains(&cell_of(q.lat, q.lon)));
            if q.burned {
                p.burned_total += 1;
                p.burned_inside += hit;
            } else {
                p.unburned_total += 1;
                p.unburned_inside += hit;
            }
        }
        p
    });

    Report {
        config: input.config,
        events: catalog.events.len(),
        detections: catalog.detections.len(),
        largest_event: catalog
            .events
            .iter()
            .map(|e| e.members.len())
            .max()
            .unwrap_or(0),
        segmentation,
        spatial: score_spatial(&footprint, input.burned, &|_| true),
        spatial_peat: by_peat(1),
        spatial_non_peat: by_peat(0),
        omission_by_patch_size: omission
            .into_iter()
            .map(|(k, (missed, all))| (k.to_string(), if all == 0.0 { 0.0 } else { missed / all }))
            .collect(),
        commission_by_event_size: class_cells
            .into_iter()
            .map(|(k, cells)| {
                (
                    k.to_string(),
                    score_spatial(&cells, input.burned, &|_| true).commission,
                )
            })
            .collect(),
        points,
    }
}

impl Report {
    pub fn to_markdown(&self) -> String {
        let mut s = String::from("# Validation report\n\n");
        s.push_str(
            "Footprint area is the area covered by hotspot detections. It is not burned area.\n\n",
        );
        let _ = writeln!(s, "Configuration: `{}`\n", self.config);
        let _ = writeln!(
            s,
            "{} detections, {} events, largest event {} detections.\n",
            self.detections, self.events, self.largest_event
        );
        s.push_str("## Event grouping\n\n");
        match &self.segmentation {
            None => {
                s.push_str("No reference events were given, so grouping was not evaluated.\n\n")
            }
            Some(g) => {
                s.push_str("| Method | Precision | Recall | F1 | Split | Merge | Matched | Unmatched |\n|---|---|---|---|---|---|---|---|\n");
                for (name, v) in [
                    ("space-time", g.space_time),
                    ("baseline: singleton", g.baseline_singleton),
                    ("baseline: same day", g.baseline_same_day),
                ] {
                    let _ = writeln!(
                        s,
                        "| {name} | {:.3} | {:.3} | {:.3} | {:.2} | {:.2} | {} | {} |",
                        v.precision, v.recall, v.f1, v.split, v.merge, v.matched, v.unmatched
                    );
                }
                s.push('\n');
            }
        }
        s.push_str("## Footprint against burned area\n\nThis does not depend on how detections are grouped.\n\n");
        s.push_str("| Subset | Hit ha | False ha | Missed ha | Omission | Commission | Dice | Bias |\n|---|---|---|---|---|---|---|---|\n");
        for (name, v) in [
            ("all", Some(self.spatial)),
            ("peat", self.spatial_peat),
            ("non-peat", self.spatial_non_peat),
        ] {
            if let Some(v) = v {
                let _ = writeln!(
                    s,
                    "| {name} | {:.0} | {:.0} | {:.0} | {:.3} | {:.3} | {:.3} | {:.3} |",
                    v.tp_ha, v.fp_ha, v.fn_ha, v.omission, v.commission, v.dice, v.bias
                );
            }
        }
        for (title, map) in [
            (
                "Omission by burned patch size (ha)",
                &self.omission_by_patch_size,
            ),
            (
                "Commission by event footprint size (ha)",
                &self.commission_by_event_size,
            ),
        ] {
            let _ = writeln!(s, "\n## {title}\n\n| Class | Share |\n|---|---|");
            for (k, v) in map {
                let _ = writeln!(s, "| {k} | {v:.3} |");
            }
        }
        if let Some(p) = &self.points {
            let _ = writeln!(
                s,
                "\n## Reference points (cross-check, not an accuracy estimate)\n\n{} of {} burned and {} of {} unburned points lie inside the footprint.",
                p.burned_inside, p.burned_total, p.unburned_inside, p.unburned_total
            );
        }
        s
    }
}
