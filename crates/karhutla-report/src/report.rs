//! The report of one area.
use crate::{Area, ReportError};
use karhutla_core::geo::{Cell, CELL_HA};
use karhutla_core::{Catalog, UtcMinutes};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::ops::RangeInclusive;

/// Name and version of the JSON layout. It changes when a field is removed or
/// changes meaning; new fields may be added without a change.
pub const SCHEMA: &str = "karhutla.area-report/1";

const LARGEST: usize = 10;
/// Below this many cells the report says the area is small.
const SMALL_AREA_CELLS: usize = 20;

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
    /// Days of this year on which the input had no row anywhere. `None` when
    /// that is not known (see [`AreaReport::set_data_gaps`]).
    pub days_without_data: Option<u32>,
    /// Burned area in hectares from a burned-area map, when one was given for
    /// this year.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burned_ha: Option<f64>,
}

/// A run of days on which the input files had no row at all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataGap {
    /// First and last day, `YYYY-MM-DD` (UTC).
    pub first: String,
    pub last: String,
    pub days: u32,
}

fn day_of(date: &str) -> Result<i64, ReportError> {
    UtcMinutes::parse(date, "0000")
        .map(UtcMinutes::day)
        .ok_or_else(|| {
            ReportError::Data(format!("data_gaps: `{date}` is not a date like 2022-07-27"))
        })
}

fn date_of(day: i64) -> String {
    let (y, m, d, ..) = UtcMinutes(day * 1440).parts();
    format!("{y:04}-{m:02}-{d:02}")
}

impl DataGap {
    pub fn new(first: &str, last: &str) -> Result<Self, ReportError> {
        let (a, b) = (day_of(first)?, day_of(last)?);
        if a > b {
            return Err(ReportError::Data(format!(
                "data_gaps: {first} is after {last}"
            )));
        }
        Ok(Self {
            first: first.to_string(),
            last: last.to_string(),
            days: (b - a + 1) as u32,
        })
    }
}

/// The runs of days, from 1 January of the first year to 31 December of the
/// last, that are not in `days_with_data` (days since 1970, as
/// `UtcMinutes::day`). Give it the days of every row of whole-country files,
/// before any filter: a day without a single row is then a day the satellite
/// data is missing, not a quiet day.
pub fn data_gaps(days_with_data: &BTreeSet<i64>, record: RangeInclusive<i32>) -> Vec<DataGap> {
    let jan1 = |y: i32| day_of(&format!("{y:04}-01-01")).unwrap_or(0);
    let (start, end) = (jan1(*record.start()), jan1(*record.end() + 1) - 1);
    let mut gaps = Vec::new();
    let mut open: Option<i64> = None;
    for day in start..=end + 1 {
        let missing = day <= end && !days_with_data.contains(&day);
        match (open, missing) {
            (None, true) => open = Some(day),
            (Some(first), false) => {
                gaps.push(DataGap {
                    first: date_of(first),
                    last: date_of(day - 1),
                    days: (day - first) as u32,
                });
                open = None;
            }
            _ => {}
        }
    }
    gaps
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
    /// Days without any row in the input, when known.
    pub data_gaps: Option<Vec<DataGap>>,
    /// The satellite the hotspots come from, when the caller says so.
    pub satellite: Option<String>,
    /// How much of the area, and of what burned, is peat, when a peat map is given.
    pub peat: Option<PeatInfo>,
    /// Burned area from the maps the caller gave, when there are any.
    pub burned: Option<BurnedInfo>,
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
    if cells.is_empty() {
        return Err(ReportError::Data(
            "the area is smaller than one 375 m cell (no cell centre falls inside it), so there is nothing to report; use a larger area".into(),
        ));
    }
    let area_ha = cells.len() as f64 * CELL_HA;
    // Cheap tests before the exact ones.
    let bbox = area.bbox();
    let (first_cell, last_cell) = (cells.first().copied(), cells.last().copied());
    let (y0, y1) = (first_cell.map_or(0, |c| c.y), last_cell.map_or(0, |c| c.y));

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
        if bbox.contains(d.lat, d.lon) && area.contains(d.lat, d.lon) {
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
            .filter(|c| (y0..=y1).contains(&c.y) && cells.contains(c))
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
                days_without_data: None,
                burned_ha: None,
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
    let mut caveats = vec![
        "The footprint is the area covered by satellite hotspot detections. It is not burned area: against mapped burned area in Indonesia it was 2 to 3 times larger, and it still missed about a quarter of what burned. In a check in central Brazil it was about half of the mapped burned area, so the ratio depends on the place.".to_string(),
        "Clouds, smoke and smouldering peat fires can hide a fire from the satellite, so a year without detections is not proof of no fire.".into(),
        format!(
            "The record has {seasons} seasons. A return period longer than that is flagged and shows the worst season only."
        ),
        "Events are groups of hotspots close in space and time, not a count of separate fires. They are counted in the year they started (UTC). The area is cut into 375 m cells by their centres, so the size of a small area is off by up to a row of cells.".into(),
    ];
    if cells.len() < SMALL_AREA_CELLS {
        caveats.push(format!(
            "The area has only {} cells of 375 m. One hotspot covers two or more cells, so shares of this area are coarse; no hotspot inside does not mean no fire next to it.",
            cells.len()
        ));
    }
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
        data_gaps: None,
        satellite: None,
        peat: None,
        burned: None,
        caveats,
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
    let area_box = area.bbox();
    let mut seen: BTreeSet<(Cell, i32)> = BTreeSet::new();
    for e in &catalog.events {
        // Most events are far from the area: skip them before any cell test.
        // The box holds the detection centres only; a footprint reaches about
        // a kilometre beyond them, so the test is padded by 0.02 degrees.
        const PAD: f64 = 0.02;
        if e.bbox.east + PAD < area_box.west
            || e.bbox.west - PAD > area_box.east
            || e.bbox.north + PAD < area_box.south
            || e.bbox.south - PAD > area_box.north
        {
            continue;
        }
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

/// What the burned-area maps say, next to the hotspot footprint.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BurnedInfo {
    /// The years that had a map. The other years have no `burned_ha`.
    pub years_with_map: Vec<i32>,
    /// Hotspot footprint divided by burned area, summed over the years with a
    /// map. Null when nothing burned in them.
    pub footprint_to_burned: Option<f64>,
}

/// Peat in the area, from a map where 1 marks peat.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PeatInfo {
    /// Share of the area's cells that are peat, among the cells the map covers.
    pub area_share: Option<f64>,
    /// Share of the cell-years under hotspots (all years of the record) that
    /// were on peat, among the cells the map covers. Null when no cell had a
    /// hotspot footprint.
    pub footprint_share: Option<f64>,
    /// Share of the area's cells that the peat map covers.
    pub coverage: f64,
}

/// Looks up the peat map at the centre of every cell of `area`, and of every
/// cell that a footprint covered in a year of the record.
pub fn peat_info(
    area: &Area,
    catalog: &Catalog,
    record: RangeInclusive<i32>,
    peat: &dyn karhutla_core::CellSampler,
) -> Result<PeatInfo, ReportError> {
    let cells = area.cells()?;
    let (mut known, mut on_peat) = (0usize, 0usize);
    for &c in &cells {
        let (lat, lon) = karhutla_core::geo::cell_center(c);
        if let Some(v) = peat.sample(lat, lon) {
            known += 1;
            on_peat += usize::from(v == 1);
        }
    }
    let share = |a: usize, b: usize| (b > 0).then(|| a as f64 / b as f64);
    let (mut years_known, mut years_peat) = (0u64, 0u64);
    for c in burn_years(area, catalog, record)? {
        if let Some(v) = peat.sample(c.lat, c.lon) {
            years_known += u64::from(c.years);
            years_peat += u64::from(c.years) * u64::from(v == 1);
        }
    }
    Ok(PeatInfo {
        area_share: share(on_peat, known),
        footprint_share: (years_known > 0).then(|| years_peat as f64 / years_known as f64),
        coverage: known as f64 / cells.len().max(1) as f64,
    })
}

impl AreaReport {
    /// Adds the burned hectares of the years that had a map (`(year, ha)`), and
    /// the ratio of the footprint to them.
    pub fn set_burned(&mut self, burned: &[(i32, f64)]) {
        let (mut footprint, mut total) = (0.0, 0.0);
        for &(year, ha) in burned {
            if let Some(row) = self.years.iter_mut().find(|r| r.year == year) {
                row.burned_ha = Some(ha);
                footprint += row.footprint_ha;
                total += ha;
            }
        }
        let years_with_map: Vec<i32> = self
            .years
            .iter()
            .filter(|r| r.burned_ha.is_some())
            .map(|r| r.year)
            .collect();
        if years_with_map.is_empty() {
            return;
        }
        self.caveats.push(
            "Burned area comes from the map you gave, which has its own errors and its own pixel size; it is shown only for the years that had a map.".to_string(),
        );
        self.burned = Some(BurnedInfo {
            years_with_map,
            footprint_to_burned: (total > 0.0).then(|| footprint / total),
        });
    }

    /// Adds the peat shares. When the map covers less than 90 % of the area, a
    /// caveat says the shares rest on part of it.
    pub fn set_peat(&mut self, info: PeatInfo) {
        if info.coverage < 0.9 {
            self.caveats.push(format!(
                "The peat map covers {:.0} % of this area, so the peat shares rest on that part only.",
                100.0 * info.coverage
            ));
        }
        self.peat = Some(info);
    }

    /// Records the days without any row in the input (from [`data_gaps`]):
    /// fills `days_without_data` of every year and adds a caveat when there
    /// are such days.
    /// Names the satellite the record comes from. Unless it is S-NPP, whose
    /// record starts in 2012, a caveat says that counts of one satellite
    /// cannot be compared with another's.
    pub fn set_satellite(&mut self, name: &str) {
        self.satellite = Some(name.to_string());
        if name != "S-NPP" {
            self.caveats.push(format!(
                "This record comes from {name} alone. Each satellite passes at its own times and detects its own hotspots, so its yearly counts cannot be compared with, or added to, those of another satellite."
            ));
        }
    }

    pub fn set_data_gaps(&mut self, gaps: Vec<DataGap>) -> Result<(), ReportError> {
        let mut spans = Vec::new();
        for g in &gaps {
            let (a, b) = (day_of(&g.first)?, day_of(&g.last)?);
            if a > b {
                return Err(ReportError::Data(format!(
                    "data_gaps: {} is after {}",
                    g.first, g.last
                )));
            }
            spans.push((a, b));
        }
        let mut total = 0;
        for y in &mut self.years {
            let first = day_of(&format!("{:04}-01-01", y.year))?;
            let last = day_of(&format!("{:04}-01-01", y.year + 1))? - 1;
            let days: i64 = spans
                .iter()
                .map(|&(a, b)| (b.min(last) - a.max(first) + 1).max(0))
                .sum();
            y.days_without_data = Some(days as u32);
            total += days;
        }
        if total > 0 {
            let longest = spans
                .iter()
                .zip(&gaps)
                .max_by_key(|((a, b), _)| b - a)
                .map(|(_, g)| format!("{} to {}", g.first, g.last))
                .unwrap_or_default();
            self.caveats.push(format!(
                "The input files have no row anywhere on {total} days of the record (the longest run is {longest}). For files of a whole country that means the satellite data is missing: fire on those days is not in this report, and those years read lower than they were."
            ));
        }
        self.data_gaps = Some(gaps);
        Ok(())
    }

    /// The report as a short Markdown page.
    pub fn to_markdown(&self) -> String {
        let mut s = format!(
            "# Fire history: {}\n\n",
            self.area.name.as_deref().unwrap_or("area")
        );
        if let Some(p) = &self.peat {
            let pct = |x: Option<f64>| {
                x.map_or("not known".to_string(), |v| format!("{:.0} %", 100.0 * v))
            };
            let _ = writeln!(
                s,
                "Peat: {} of the area; {} of the cell-years under hotspots.\n",
                pct(p.area_share),
                pct(p.footprint_share)
            );
        }
        if let Some(b) = &self.burned {
            let ratio = b
                .footprint_to_burned
                .map_or("not known".to_string(), |v| format!("{v:.2}"));
            let _ = writeln!(
                s,
                "Burned area (from your map) for {} years; hotspot footprint divided by burned area: {ratio}.\n",
                b.years_with_map.len()
            );
        }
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
            "Hotspots were detected in {} of {} years. Mean hotspot footprint: {:.1} ha a year.{}\n",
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
        let gaps = self.data_gaps.is_some();
        s += "| Year | Detections | Events | Footprint (ha) | Share of area |";
        s += if gaps {
            " Days without data |\n|---|---|---|---|---|---|\n"
        } else {
            "\n|---|---|---|---|---|\n"
        };
        for y in &self.years {
            let _ = write!(
                s,
                "| {} | {} | {} | {:.1} | {:.1}% |",
                y.year,
                y.detections,
                y.events,
                y.footprint_ha,
                100.0 * y.share_of_area
            );
            if let Some(d) = y.days_without_data.filter(|_| gaps) {
                let _ = write!(s, " {d} |");
            }
            s += "\n";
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
