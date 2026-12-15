//! The report of one area.
use crate::{Area, ReportError};
use karhutla_core::geo::{Cell, CELL_HA};
use karhutla_core::Catalog;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::ops::RangeInclusive;

/// Name and version of the JSON layout. It changes when a field is removed or
/// changes meaning; new fields may be added without a change.
pub const SCHEMA: &str = "karhutla.area-report/1";

const LARGEST: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AreaInfo {
    pub name: Option<String>,
    pub cells: usize,
    pub area_ha: f64,
    /// west, south, east, north in degrees.
    pub bbox: [f64; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Record {
    pub first_year: i32,
    pub last_year: i32,
    pub seasons: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct YearRow {
    pub year: i32,
    /// Detections whose centre is in the area.
    pub detections: usize,
    /// Events that started this year and touch the area.
    pub events: usize,
    /// Area covered by those events inside the area. Not burned area.
    pub footprint_ha: f64,
    pub share_of_area: f64,
    /// The part inside the area of the largest of those events.
    pub largest_event_ha: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Summary {
    pub years_with_fire: usize,
    pub share_of_years_with_fire: f64,
    pub mean_annual_footprint_ha: f64,
    pub worst_year: Option<i32>,
    pub worst_year_footprint_ha: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ReturnPeriod {
    pub period: f64,
    /// Footprint in a year that is reached once in `period` years.
    pub footprint_ha: f64,
    /// The same for the largest single event of a year.
    pub largest_event_ha: f64,
    /// The period is longer than the record: the value is the worst season,
    /// and a longer record could show more.
    pub beyond_record: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EventRow {
    pub id: String,
    pub first: String,
    pub last: String,
    pub ha_in_area: f64,
    /// The whole event, also outside the area.
    pub footprint_ha: f64,
    pub frp_max_mw: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AreaReport {
    pub schema: &'static str,
    pub area: AreaInfo,
    pub record: Record,
    pub years: Vec<YearRow>,
    /// Detections in the area by month, January first.
    pub months: [usize; 12],
    pub summary: Summary,
    pub return_periods: Vec<ReturnPeriod>,
    pub largest_events: Vec<EventRow>,
    pub caveats: Vec<String>,
}

/// The value reached once in `period` years, from one value per season sorted
/// from the worst down. The rank is `(S+1)/period`, interpolated between
/// seasons. Beyond the record the answer is the worst season, and flagged.
pub fn return_value(worst_first: &[f64], period: f64) -> (f64, bool) {
    let seasons = worst_first.len();
    if seasons == 0 {
        return (0.0, true);
    }
    let rank = (seasons as f64 + 1.0) / period;
    if rank < 1.0 {
        return (worst_first[0], true);
    }
    let below = (rank as usize).min(seasons);
    let above = (below + 1).min(seasons);
    let part = (rank - below as f64).clamp(0.0, 1.0);
    let (a, b) = (worst_first[below - 1], worst_first[above - 1]);
    (a + (b - a) * part, false)
}

fn worst_first(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(|a, b| b.total_cmp(a));
    values
}

/// Fire history of `area` from `catalog`. `record` is the years the input
/// covers, whether or not they had a fire; events are counted in the year they
/// started (UTC).
pub fn area_report(
    area: &Area,
    catalog: &Catalog,
    record: RangeInclusive<i32>,
    periods: &[f64],
) -> Result<AreaReport, ReportError> {
    if record.is_empty() {
        return Err(ReportError::Data("the record has no years".into()));
    }
    if let Some(p) = periods.iter().find(|p| !p.is_finite() || **p < 1.0) {
        return Err(ReportError::Data(format!(
            "return period {p} must be at least 1 year"
        )));
    }
    let cells = area.cells()?;
    let area_ha = cells.len() as f64 * CELL_HA;

    struct Year {
        detections: usize,
        events: usize,
        burned: BTreeSet<Cell>,
        largest: usize,
    }
    let mut by_year: BTreeMap<i32, Year> = record
        .clone()
        .map(|y| {
            (
                y,
                Year {
                    detections: 0,
                    events: 0,
                    burned: BTreeSet::new(),
                    largest: 0,
                },
            )
        })
        .collect();

    let mut months = [0; 12];
    for d in &catalog.detections {
        if area.contains(d.lat, d.lon) {
            let (year, month, ..) = d.time.parts();
            months[(month - 1) as usize] += 1;
            if let Some(y) = by_year.get_mut(&(year as i32)) {
                y.detections += 1;
            }
        }
    }

    let mut rows = Vec::new();
    for e in &catalog.events {
        let inside: Vec<Cell> = e
            .footprint
            .iter()
            .copied()
            .filter(|c| cells.contains(c))
            .collect();
        if inside.is_empty() {
            continue;
        }
        if let Some(y) = by_year.get_mut(&(e.first.parts().0 as i32)) {
            y.events += 1;
            y.largest = y.largest.max(inside.len());
            y.burned.extend(inside.iter().copied());
        }
        rows.push(EventRow {
            id: e.id.clone(),
            first: e.first.to_iso(),
            last: e.last.to_iso(),
            ha_in_area: inside.len() as f64 * CELL_HA,
            footprint_ha: e.footprint_area_ha,
            frp_max_mw: e.frp_max_mw,
        });
    }
    rows.sort_by(|a, b| {
        b.ha_in_area
            .total_cmp(&a.ha_in_area)
            .then_with(|| a.id.cmp(&b.id))
    });
    rows.truncate(LARGEST);

    let years: Vec<YearRow> = by_year
        .iter()
        .map(|(&year, y)| {
            let footprint_ha = y.burned.len() as f64 * CELL_HA;
            YearRow {
                year,
                detections: y.detections,
                events: y.events,
                footprint_ha,
                share_of_area: if area_ha > 0.0 {
                    footprint_ha / area_ha
                } else {
                    0.0
                },
                largest_event_ha: y.largest as f64 * CELL_HA,
            }
        })
        .collect();
    let seasons = years.len();
    let with_fire = years.iter().filter(|y| y.footprint_ha > 0.0).count();
    // The first of the worst years, so a tie does not depend on order.
    let worst = years
        .iter()
        .filter(|y| y.footprint_ha > 0.0)
        .fold(None::<&YearRow>, |best, y| match best {
            Some(b) if b.footprint_ha >= y.footprint_ha => Some(b),
            _ => Some(y),
        });
    let totals = worst_first(years.iter().map(|y| y.footprint_ha).collect());
    let largest = worst_first(years.iter().map(|y| y.largest_event_ha).collect());
    let return_periods = periods
        .iter()
        .map(|&period| {
            let (footprint_ha, beyond_record) = return_value(&totals, period);
            ReturnPeriod {
                period,
                footprint_ha,
                largest_event_ha: return_value(&largest, period).0,
                beyond_record,
            }
        })
        .collect();

    let b = area.bbox();
    Ok(AreaReport {
        schema: SCHEMA,
        area: AreaInfo {
            name: area.name.clone(),
            cells: cells.len(),
            area_ha,
            bbox: [b.west, b.south, b.east, b.north],
        },
        record: Record {
            first_year: *record.start(),
            last_year: *record.end(),
            seasons,
        },
        summary: Summary {
            years_with_fire: with_fire,
            share_of_years_with_fire: with_fire as f64 / seasons as f64,
            mean_annual_footprint_ha: totals.iter().sum::<f64>() / seasons as f64,
            worst_year: worst.map(|y| y.year),
            worst_year_footprint_ha: worst.map_or(0.0, |y| y.footprint_ha),
        },
        years,
        months,
        return_periods,
        largest_events: rows,
        caveats: vec![
            "The footprint is the area covered by satellite hotspot detections. It is not burned area.".into(),
            "Clouds, smoke and smouldering peat fires can hide a fire from the satellite, so a year without detections is not proof of no fire.".into(),
            format!(
                "The record has {seasons} seasons. A return period longer than that is flagged and shows the worst season only."
            ),
            "Events are counted in the year they started (UTC). The area is cut into 375 m cells by their centres, so the size of a small area is off by up to a row of cells.".into(),
        ],
    })
}

/// One 375 m cell of the area and the number of years it was under an event
/// footprint.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CellYears {
    /// Centre of the cell.
    pub lat: f64,
    pub lon: f64,
    pub years: u32,
}

/// For a map: every cell of the area that an event footprint covered in at
/// least one year of the record, with the number of such years. Events are
/// counted in the year they started (UTC), as in the report.
pub fn burn_years(
    area: &Area,
    catalog: &Catalog,
    record: RangeInclusive<i32>,
) -> Result<Vec<CellYears>, ReportError> {
    let cells = area.cells()?;
    let mut seen: BTreeSet<(Cell, i32)> = BTreeSet::new();
    for e in &catalog.events {
        let year = e.first.parts().0 as i32;
        if record.contains(&year) {
            seen.extend(
                e.footprint
                    .iter()
                    .filter(|c| cells.contains(c))
                    .map(|&c| (c, year)),
            );
        }
    }
    let mut counts: BTreeMap<Cell, u32> = BTreeMap::new();
    for (cell, _) in seen {
        *counts.entry(cell).or_default() += 1;
    }
    Ok(counts
        .into_iter()
        .map(|(cell, years)| {
            let (lat, lon) = karhutla_core::geo::cell_center(cell);
            CellYears { lat, lon, years }
        })
        .collect())
}

impl AreaReport {
    /// The report as a short Markdown page.
    pub fn to_markdown(&self) -> String {
        let mut s = format!(
            "# Fire history: {}\n\n",
            self.area.name.as_deref().unwrap_or("area")
        );
        let _ = writeln!(
            s,
            "Area: {:.0} ha ({} cells of 375 m). Record: {} to {} ({} seasons).\n",
            self.area.area_ha,
            self.area.cells,
            self.record.first_year,
            self.record.last_year,
            self.record.seasons
        );
        let _ = writeln!(
            s,
            "Fire was detected in {} of {} years. Mean hotspot footprint: {:.1} ha a year.{}\n",
            self.summary.years_with_fire,
            self.record.seasons,
            self.summary.mean_annual_footprint_ha,
            match self.summary.worst_year {
                Some(y) => format!(
                    " Worst year: {y}, {:.1} ha.",
                    self.summary.worst_year_footprint_ha
                ),
                None => String::new(),
            }
        );
        s += "| Year | Detections | Events | Footprint (ha) | Share of area |\n|---|---|---|---|---|\n";
        for y in &self.years {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {:.1} | {:.1}% |",
                y.year,
                y.detections,
                y.events,
                y.footprint_ha,
                100.0 * y.share_of_area
            );
        }
        s += "\n| Return period (years) | Footprint in a year (ha) | Largest event (ha) | Beyond the record |\n|---|---|---|---|\n";
        for r in &self.return_periods {
            let _ = writeln!(
                s,
                "| {} | {:.1} | {:.1} | {} |",
                r.period,
                r.footprint_ha,
                r.largest_event_ha,
                if r.beyond_record { "yes" } else { "no" }
            );
        }
        s += "\n";
        for c in &self.caveats {
            let _ = writeln!(s, "- {c}");
        }
        s
    }
}
