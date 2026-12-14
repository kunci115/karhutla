use karhutla_core::{Detection, UtcMinutes};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

/// Cells per degree: cells are 0.1 degree on a side.
const PER_DEGREE: f64 = 10.0;

/// A week of a year: `year * 52 + week_of_year`. Days 1 to 7 are week 0; the
/// days left over at the end of a year belong to week 51.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Week(pub i32);

impl Week {
    pub fn new(year: i32, of_year: i32) -> Self {
        Self(year * 52 + of_year)
    }

    pub fn from_time(time: UtcMinutes) -> Self {
        let year = time.parts().0;
        let first = UtcMinutes::parse(&format!("{year:04}-01-01"), "0000")
            .map_or(time.day(), UtcMinutes::day);
        let week = ((time.day() - first) / 7).min(51);
        Self::new(year as i32, week as i32)
    }

    pub fn year(self) -> i32 {
        self.0.div_euclid(52)
    }

    pub fn of_year(self) -> i32 {
        self.0.rem_euclid(52)
    }
}

/// Grid indices of a cell's south-west corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Cell {
    pub y: i32,
    pub x: i32,
}

/// Detection counts per domain cell and week.
pub struct Panel {
    cells: Vec<Cell>,
    index: BTreeMap<Cell, usize>,
    origin: Week,
    weeks: usize,
    start: Week,
    end: Week,
    counts: Vec<u32>,
    outside_domain: usize,
}

impl Panel {
    /// The domain is every cell with a detection in `domain_years`. The panel
    /// covers `first_year` to `last_year`; detections must already be filtered.
    pub fn build(
        detections: &[Detection],
        domain_years: RangeInclusive<i32>,
        first_year: i32,
        last_year: i32,
    ) -> Self {
        let placed: Vec<(Cell, Week)> = detections
            .iter()
            .map(|d| (Self::locate(d.lat, d.lon), Week::from_time(d.time)))
            .filter(|(_, w)| (first_year..=last_year).contains(&w.year()))
            .collect();
        let cells: Vec<Cell> = placed
            .iter()
            .filter(|(_, w)| domain_years.contains(&w.year()))
            .map(|(c, _)| *c)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let index: BTreeMap<Cell, usize> = cells.iter().copied().zip(0..).collect();
        let origin = Week::new(first_year, 0);
        let weeks = (last_year - first_year + 1).max(0) as usize * 52;
        let mut counts = vec![0u32; cells.len() * weeks];
        let mut outside_domain = 0;
        for (cell, week) in &placed {
            match index.get(cell) {
                Some(&c) => counts[c * weeks + (week.0 - origin.0) as usize] += 1,
                None => outside_domain += 1,
            }
        }
        let start = placed.iter().map(|p| p.1).min().unwrap_or(origin);
        let end = placed.iter().map(|p| p.1).max().unwrap_or(origin);
        Self {
            cells,
            index,
            origin,
            weeks,
            start,
            end,
            counts,
            outside_domain,
        }
    }

    fn locate(lat: f64, lon: f64) -> Cell {
        Cell {
            y: (lat * PER_DEGREE).floor() as i32,
            x: (lon * PER_DEGREE).floor() as i32,
        }
    }

    pub fn cell_at(&self, lat: f64, lon: f64) -> Cell {
        Self::locate(lat, lon)
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn index_of(&self, cell: Cell) -> Option<usize> {
        self.index.get(&cell).copied()
    }

    /// Latitude and longitude of the cell centre.
    pub fn centre(&self, cell: Cell) -> (f64, f64) {
        (
            (f64::from(cell.y) + 0.5) / PER_DEGREE,
            (f64::from(cell.x) + 0.5) / PER_DEGREE,
        )
    }

    /// Detections in cell `c` during week `week`; zero outside the panel.
    pub fn count(&self, c: usize, week: Week) -> u32 {
        let t = week.0 - self.origin.0;
        if t < 0 || t as usize >= self.weeks {
            return 0;
        }
        self.counts[c * self.weeks + t as usize]
    }

    pub fn fired(&self, c: usize, week: Week) -> bool {
        self.count(c, week) > 0
    }

    /// Week of the first detection.
    pub fn start(&self) -> Week {
        self.start
    }

    /// Week of the last detection.
    pub fn end(&self) -> Week {
        self.end
    }

    pub fn first_year(&self) -> i32 {
        self.origin.year()
    }

    pub fn outside_domain(&self) -> usize {
        self.outside_domain
    }
}
