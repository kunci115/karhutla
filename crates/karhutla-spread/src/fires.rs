//! Hotspot cells by local day, and which cells could be reached next.
use karhutla_core::{Detection, UtcMinutes};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Cells per degree: cells are 0.01 degree, about 1.1 km, on a side.
const PER_DEGREE: f64 = 100.0;
/// Side of a cell in kilometres near the equator.
const CELL_KM: f64 = 1.112;
const RADIUS_KM: f64 = 3.0;
/// A cell that burned in this many days up to today is not "new".
pub(crate) const MEMORY_DAYS: i64 = 5;
/// Western Indonesia time is UTC+7.
const OFFSET_MINUTES: i64 = 7 * 60;

pub(crate) type Cell = (i32, i32);

/// The day in western Indonesia, counted like `UtcMinutes::day`. The early
/// afternoon and the following night pass of the satellite fall on two days.
pub fn local_day(time: UtcMinutes) -> i64 {
    (time.0 + OFFSET_MINUTES).div_euclid(1440)
}

pub(crate) fn year_of(day: i64) -> i32 {
    UtcMinutes(day * 1440).parts().0 as i32
}

/// A cell that has not burned lately, within reach of today's fires.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Grid indices of the south-west corner, in 0.01 degrees.
    pub y: i32,
    pub x: i32,
    /// To the centre of the nearest burning cell.
    pub distance_km: f64,
    /// Burning cells within reach, and their total radiative power.
    pub sources: u32,
    pub frp_mw: f64,
    /// From the fires toward this cell, east and north, nearer fires counting
    /// more. Zero when they surround it evenly.
    pub direction: (f64, f64),
}

impl Candidate {
    /// Latitude and longitude of the cell centre.
    pub fn centre(&self) -> (f64, f64) {
        (
            (f64::from(self.y) + 0.5) / PER_DEGREE,
            (f64::from(self.x) + 0.5) / PER_DEGREE,
        )
    }
}

/// Radiative power of each burning cell, per local day.
pub struct Fires {
    days: BTreeMap<i64, BTreeMap<Cell, f64>>,
    /// Days with a hotspot in each cell, summed over the years before each one.
    history: HashMap<Cell, Vec<u32>>,
    first_year: i32,
    /// First and last day with data, and the outages between them.
    seen: (i64, i64),
    outages: Vec<std::ops::Range<i64>>,
    /// Local time of the last detection, in minutes.
    last_minute: i64,
}

impl Fires {
    /// Detections must already be filtered.
    pub fn build(detections: &[Detection]) -> Self {
        let mut sorted: Vec<&Detection> = detections.iter().collect();
        // A fixed order, so that sums of power do not depend on the input order.
        sorted.sort_by(|a, b| karhutla_core::canonical_cmp(a, b));
        let mut days: BTreeMap<i64, BTreeMap<Cell, f64>> = BTreeMap::new();
        let mut last_minute = i64::MIN;
        for d in &sorted {
            let cell = (
                (d.lat * PER_DEGREE).floor() as i32,
                (d.lon * PER_DEGREE).floor() as i32,
            );
            *days
                .entry(local_day(d.time))
                .or_default()
                .entry(cell)
                .or_default() += d.frp_mw;
            last_minute = last_minute.max(d.time.0 + OFFSET_MINUTES);
        }
        let seen = (
            days.keys().next().copied().unwrap_or(0),
            days.keys().next_back().copied().unwrap_or(-1),
        );
        let first_year = year_of(seen.0);
        let years = (year_of(seen.1.max(seen.0)) - first_year + 1).max(1) as usize;
        let mut history: HashMap<Cell, Vec<u32>> = HashMap::new();
        for (&day, cells) in &days {
            let slot = (year_of(day) - first_year) as usize + 1;
            for &cell in cells.keys() {
                history.entry(cell).or_insert_with(|| vec![0; years + 1])[slot] += 1;
            }
        }
        for counts in history.values_mut() {
            for i in 1..counts.len() {
                counts[i] += counts[i - 1];
            }
        }
        Self {
            days,
            history,
            first_year,
            seen,
            outages: Vec::new(),
            last_minute,
        }
    }

    /// Say on which local days the input had any detection, before any filter.
    /// Any other day is treated as missing data, not as "no fire": over a whole
    /// country the satellite sees something on every day it looks.
    pub fn set_observed(&mut self, days: impl IntoIterator<Item = i64>) {
        let days: BTreeSet<i64> = days.into_iter().collect();
        let (Some(&first), Some(&last)) = (days.first(), days.last()) else {
            return;
        };
        self.seen = (first, last);
        self.outages = days
            .iter()
            .zip(days.iter().skip(1))
            .filter(|(a, b)| *b - *a > 1)
            .map(|(a, b)| a + 1..*b)
            .collect();
    }

    pub(crate) fn observed(&self, day: i64) -> bool {
        (self.seen.0..=self.seen.1).contains(&day) && !self.outages.iter().any(|r| r.contains(&day))
    }

    /// Whether day `d` can be scored: the days that define its candidates and
    /// the next day were all observed.
    pub fn usable(&self, d: i64) -> bool {
        (d - MEMORY_DAYS + 1..=d + 1).all(|day| self.observed(day))
    }

    /// Longest run of days without data between the first day and `until`.
    pub(crate) fn longest_gap(&self, until: i64) -> i64 {
        self.outages
            .iter()
            .filter(|r| r.start <= until)
            .map(|r| r.end - r.start)
            .chain([until - self.seen.1])
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn last_minute(&self) -> i64 {
        self.last_minute
    }

    pub fn first_year(&self) -> i32 {
        self.first_year
    }

    pub(crate) fn cells_on(&self, day: i64) -> impl Iterator<Item = Cell> + '_ {
        self.days
            .get(&day)
            .into_iter()
            .flat_map(|c| c.keys().copied())
    }

    /// Whether the cell burned in the days up to and including `d`.
    pub(crate) fn burned_lately(&self, cell: Cell, d: i64) -> bool {
        (d - MEMORY_DAYS + 1..=d)
            .any(|day| self.days.get(&day).is_some_and(|c| c.contains_key(&cell)))
    }

    /// Mean days a year with a hotspot, over the years before `year`.
    pub(crate) fn past_rate(&self, cell: Cell, year: i32) -> f64 {
        let years = (year - self.first_year).max(0) as usize;
        match self.history.get(&cell) {
            Some(counts) if years > 0 => {
                f64::from(counts[years.min(counts.len() - 1)]) / years as f64
            }
            _ => 0.0,
        }
    }

    /// Cells with a hotspot, summed over the days, for each year up to `end`.
    pub(crate) fn cell_days_by_year(&self, end: i32) -> Vec<(i32, u64)> {
        (self.first_year..=end)
            .map(|year| {
                let count = self
                    .days
                    .iter()
                    .filter(|(&day, _)| year_of(day) == year)
                    .map(|(_, cells)| cells.len() as u64)
                    .sum();
                (year, count)
            })
            .collect()
    }

    /// Cells within reach of the fires of day `d` that have not burned lately,
    /// in grid order.
    pub fn candidates(&self, d: i64) -> Vec<Candidate> {
        let reach = (RADIUS_KM / CELL_KM).floor() as i32;
        let offsets: Vec<(i32, i32, f64)> = (-reach..=reach)
            .flat_map(|dy| (-reach..=reach).map(move |dx| (dy, dx)))
            .map(|(dy, dx)| (dy, dx, f64::from(dy * dy + dx * dx).sqrt()))
            .filter(|&(_, _, r)| r > 0.0 && r * CELL_KM <= RADIUS_KM)
            .collect();
        let Some(fires) = self.days.get(&d) else {
            return Vec::new();
        };
        let mut found: BTreeMap<Cell, Candidate> = BTreeMap::new();
        for (&(y, x), &frp) in fires {
            for &(dy, dx, r) in &offsets {
                let c = found.entry((y + dy, x + dx)).or_insert_with(|| Candidate {
                    y: y + dy,
                    x: x + dx,
                    distance_km: f64::INFINITY,
                    sources: 0,
                    frp_mw: 0.0,
                    direction: (0.0, 0.0),
                });
                c.distance_km = c.distance_km.min(r * CELL_KM);
                c.sources += 1;
                c.frp_mw += frp;
                c.direction.0 += f64::from(dx) / (r * r);
                c.direction.1 += f64::from(dy) / (r * r);
            }
        }
        found
            .into_iter()
            .filter(|&(cell, _)| !self.burned_lately(cell, d))
            .map(|(_, c)| c)
            .collect()
    }
}
