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

pub struct Exposure {
    cells: BTreeMap<Cell, Vec<(usize, f64)>>,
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
            if !(r.lat.is_finite() && r.lon.is_finite()) {
                return Err(LossError::Data(format!("row {n}: no position")));
            }
            let cell = cell_of(r.lat, r.lon);
            if keep.contains(&cell) {
                values.entry((cell, class)).or_default().push(r.value);
            }
        }
        let mut cells: BTreeMap<Cell, Vec<(usize, f64)>> = BTreeMap::new();
        for ((cell, class), mut list) in values {
            list.sort_by(f64::total_cmp);
            cells
                .entry(cell)
                .or_default()
                .push((class, list.iter().sum()));
        }
        Ok(Self { cells })
    }

    /// Class index and value, ordered by class.
    pub fn at(&self, cell: Cell) -> &[(usize, f64)] {
        self.cells.get(&cell).map_or(&[], Vec::as_slice)
    }
}
