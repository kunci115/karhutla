//! Area agreement between the detection footprint and a burned-area map,
//! on the equal-area cell grid.
use crate::ValidateError;
use karhutla_core::geo::{cell_x, cell_y, Cell, CELL_HA, CELL_M, EARTH_RADIUS_M};
use karhutla_core::BBox;
use karhutla_io::visit_window;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Cell ranges (inclusive) covering `bbox`.
pub(crate) fn cell_window(bbox: BBox) -> (Cell, Cell) {
    (
        Cell {
            y: cell_y(bbox.south),
            x: cell_x(bbox.west),
        },
        Cell {
            y: cell_y(bbox.north),
            x: cell_x(bbox.east),
        },
    )
}

/// Share of burned pixels (value > 0) per cell; cells without any are absent.
/// The window is widened to whole cells.
pub fn burned_fraction(path: &Path, bbox: BBox) -> Result<BTreeMap<Cell, f64>, ValidateError> {
    let (low, high) = cell_window(bbox);
    let deg = 180.0 / std::f64::consts::PI;
    let lat_of = |y: i32| libm::asin(f64::from(y) * CELL_M / EARTH_RADIUS_M) * deg;
    let lon_of = |x: i32| f64::from(x) * CELL_M / EARTH_RADIUS_M * deg;
    let whole = BBox {
        west: lon_of(low.x),
        east: lon_of(high.x + 1),
        south: lat_of(low.y),
        north: lat_of(high.y + 1),
    };
    let width = (high.x - low.x + 1) as usize;
    let height = (high.y - low.y + 1) as usize;
    // (burned, all) pixel counts
    let mut counts = vec![(0u32, 0u32); width * height];
    let (mut last_lat, mut y) = (f64::NAN, 0);
    visit_window(path, whole, &mut |lat, lon, value| {
        // Pixels arrive row by row, so the sine is needed once per row.
        if lat != last_lat {
            last_lat = lat;
            y = cell_y(lat);
        }
        let x = cell_x(lon);
        if x < low.x || x > high.x || y < low.y || y > high.y {
            return;
        }
        let slot = &mut counts[(y - low.y) as usize * width + (x - low.x) as usize];
        slot.0 += u32::from(value > 0);
        slot.1 += 1;
    })?;
    Ok(counts
        .iter()
        .enumerate()
        .filter(|(_, c)| c.0 > 0)
        .map(|(i, &(burned, all))| {
            let cell = Cell {
                y: low.y + (i / width) as i32,
                x: low.x + (i % width) as i32,
            };
            (cell, f64::from(burned) / f64::from(all))
        })
        .collect())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct SpatialScore {
    pub tp_ha: f64,
    pub fp_ha: f64,
    pub fn_ha: f64,
    pub omission: f64,
    pub commission: f64,
    pub dice: f64,
    pub bias: f64,
}

/// Area-weighted confusion over the cells for which `include` is true.
pub fn score_spatial(
    footprint: &BTreeSet<Cell>,
    burned: &BTreeMap<Cell, f64>,
    include: &dyn Fn(Cell) -> bool,
) -> SpatialScore {
    let (mut tp, mut fp, mut missed) = (0.0, 0.0, 0.0);
    for &c in footprint.iter().filter(|&&c| include(c)) {
        let share = burned.get(&c).copied().unwrap_or(0.0);
        tp += share * CELL_HA;
        fp += (1.0 - share) * CELL_HA;
    }
    for (&c, &share) in burned {
        if include(c) && !footprint.contains(&c) {
            missed += share * CELL_HA;
        }
    }
    let ratio = |a: f64, b: f64| if b == 0.0 { 0.0 } else { a / b };
    SpatialScore {
        tp_ha: tp,
        fp_ha: fp,
        fn_ha: missed,
        omission: ratio(missed, tp + missed),
        commission: ratio(fp, tp + fp),
        dice: ratio(2.0 * tp, 2.0 * tp + fp + missed),
        bias: ratio(tp + fp, tp + missed),
    }
}

/// 8-connected burned patches with their burned area, in cell order.
pub fn patches(burned: &BTreeMap<Cell, f64>) -> Vec<(Vec<Cell>, f64)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for &start in burned.keys() {
        if !seen.insert(start) {
            continue;
        }
        let mut cells = vec![start];
        let mut next = 0;
        while let Some(&c) = cells.get(next) {
            next += 1;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let n = Cell {
                        y: c.y + dy,
                        x: c.x + dx,
                    };
                    if burned.contains_key(&n) && seen.insert(n) {
                        cells.push(n);
                    }
                }
            }
        }
        cells.sort_unstable();
        let area = cells.iter().map(|c| burned[c] * CELL_HA).sum();
        out.push((cells, area));
    }
    out
}

pub fn size_class(area_ha: f64) -> &'static str {
    if area_ha < 100.0 {
        "<100"
    } else if area_ha < 1000.0 {
        "100-1000"
    } else {
        ">=1000"
    }
}
