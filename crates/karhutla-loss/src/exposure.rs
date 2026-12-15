//! Asset values by cell and class.
use crate::{LossError, Vulnerability};
use karhutla_core::geo::{cell_of, Cell};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct ExposureRow {
    pub lat: f64,
    pub lon: f64,
    pub class: String,
    pub value: f64,
}

/// How much of the file met an event footprint. A file with positions in the
/// wrong place shows up here as no rows in the footprints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExposureStats {
    pub rows: usize,
    pub rows_in_footprints: usize,
    pub value_in_footprints: f64,
}

pub struct Exposure {
    cells: BTreeMap<Cell, Vec<(usize, f64)>>,
    stats: ExposureStats,
}

impl Exposure {
    /// Reads rows once and keeps only the cells in `keep`, so memory follows
    /// the footprints and not the size of the whole exposure file. Every row is
    /// checked, kept or not. Values of one class in one cell are added in
    /// ascending order, so the row order does not change the sum.
    pub fn collect(
        rows: impl IntoIterator<Item = ExposureRow>,
        keep: &BTreeSet<Cell>,
        v: &Vulnerability,
    ) -> Result<Self, LossError> {
        let mut values: BTreeMap<(Cell, usize), Vec<f64>> = BTreeMap::new();
        let (mut rows_read, mut rows_kept) = (0, 0);
        for (i, r) in rows.into_iter().enumerate() {
            let n = i + 1;
            let class = v
                .class_index(&r.class)
                .ok_or_else(|| LossError::Data(format!("row {n}: unknown class {:?}", r.class)))?;
            if !r.value.is_finite() || r.value < 0.0 {
                return Err(LossError::Data(format!(
                    "row {n}: the value must be a finite number of at least zero"
                )));
            }
            if !(-90.0..=90.0).contains(&r.lat) {
                return Err(LossError::Data(format!(
                    "row {n}: latitude {} is not between -90 and 90 (latitude and longitude swapped?)",
                    r.lat
                )));
            }
            if !(-180.0..=180.0).contains(&r.lon) {
                return Err(LossError::Data(format!(
                    "row {n}: longitude {} is not between -180 and 180",
                    r.lon
                )));
            }
            rows_read += 1;
            let cell = cell_of(r.lat, r.lon);
            if keep.contains(&cell) {
                rows_kept += 1;
                values.entry((cell, class)).or_default().push(r.value);
            }
        }
        let mut cells: BTreeMap<Cell, Vec<(usize, f64)>> = BTreeMap::new();
        let mut value = 0.0;
        for ((cell, class), mut list) in values {
            list.sort_by(f64::total_cmp);
            let sum: f64 = list.iter().sum();
            value += sum;
            cells.entry(cell).or_default().push((class, sum));
        }
        Ok(Self {
            cells,
            stats: ExposureStats {
                rows: rows_read,
                rows_in_footprints: rows_kept,
                value_in_footprints: value,
            },
        })
    }

    pub fn stats(&self) -> ExposureStats {
        self.stats
    }

    /// Class index and value, ordered by class.
    pub fn at(&self, cell: Cell) -> &[(usize, f64)] {
        self.cells.get(&cell).map_or(&[], Vec::as_slice)
    }
}
