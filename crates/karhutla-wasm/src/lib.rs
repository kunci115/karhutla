//! The area report for the browser. Files are added one at a time, so the
//! whole record never has to be in memory as text; nothing leaves the page.
//!
//! [`Builder`] is plain Rust and is what the tests use. [`AreaReportBuilder`]
//! is the same thing exported to JavaScript.
use karhutla_core::{BBox, Detection, Satellite, UtcMinutes};
use karhutla_events::{filter, track, FilterConfig, SpaceTimeLinker};
use karhutla_io::{burned_hectares, read_firms_from, Raster};
use karhutla_report::{area_report, burn_years, Area, DataGap};
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Options {
    /// Return periods in years.
    periods: Vec<f64>,
    /// Linking distance in metres.
    radius_m: f64,
    /// Longest time between linked detections, in days.
    gap_days: i64,
    keep_low_confidence: bool,
    /// Keep only rows within this many degrees of the area's bounding box.
    /// Saves memory; an event that leaves this band and comes back is split.
    margin_deg: Option<f64>,
    /// First and last year the data covers, when the rows alone cannot show
    /// it (tiles cut around an area). Without it the rows decide.
    record: Option<(i32, i32)>,
    /// Days on which the whole data set has no row, as `karhutla tiles`
    /// writes them in its index: `[{"first": "2022-07-27", "last": "2022-08-10"}]`.
    /// Rows cut around an area cannot show them, so without this the report
    /// leaves `days_without_data` empty.
    data_gaps: Option<Vec<GapOption>>,
}

#[derive(Debug, Clone, Deserialize)]
struct GapOption {
    first: String,
    last: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            periods: vec![2.0, 5.0, 10.0, 20.0, 50.0],
            radius_m: 1000.0,
            gap_days: 5,
            keep_low_confidence: false,
            margin_deg: None,
            record: None,
            data_gaps: None,
        }
    }
}

pub struct Builder {
    gaps: Option<Vec<DataGap>>,
    area: Area,
    options: Options,
    near: Option<BBox>,
    detections: Vec<Detection>,
    span: Option<(UtcMinutes, UtcMinutes)>,
    satellite: Option<Satellite>,
    burned: std::collections::BTreeMap<i32, Vec<Raster>>,
    files: usize,
    rows_read: usize,
    cells: Option<String>,
}

fn round5(x: f64) -> f64 {
    (x * 1e5).round() / 1e5
}

impl Builder {
    /// `area_geojson` is a Polygon or MultiPolygon. `options_json` is a JSON
    /// object, or empty for the defaults: `periods`, `radius_m`, `gap_days`,
    /// `keep_low_confidence`, `margin_deg`, `record`, `data_gaps`.
    pub fn new(area_geojson: &str, options_json: &str) -> Result<Self, String> {
        let area = Area::from_geojson(area_geojson).map_err(|e| e.to_string())?;
        let options: Options = if options_json.trim().is_empty() {
            Options::default()
        } else {
            serde_json::from_str(options_json).map_err(|e| format!("options: {e}"))?
        };
        if options.periods.iter().any(|p| !p.is_finite() || *p < 1.0) {
            return Err("options: every return period must be at least 1 year".into());
        }
        if !(options.radius_m.is_finite()
            && options.radius_m > 0.0
            && options.radius_m <= 100_000.0)
        {
            return Err("options: radius_m must be between 0 and 100000 metres".into());
        }
        if !(0..=365).contains(&options.gap_days) {
            return Err("options: gap_days must be between 0 and 365".into());
        }
        if let Some((first, last)) = options.record {
            if first > last || first < 1900 || last > 2200 {
                return Err("options: record must be [first year, last year]".into());
            }
        }
        let gaps = match &options.data_gaps {
            None => None,
            Some(list) => Some(
                list.iter()
                    .map(|g| DataGap::new(&g.first, &g.last))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| format!("options: {e}"))?,
            ),
        };
        let near = match options.margin_deg {
            None => None,
            Some(m) if m.is_finite() && m >= 0.0 => {
                let b = area.bbox();
                Some(BBox {
                    west: b.west - m,
                    south: b.south - m,
                    east: b.east + m,
                    north: b.north + m,
                })
            }
            Some(_) => return Err("options: margin_deg must be zero or more degrees".into()),
        };
        Ok(Self {
            gaps,
            area,
            options,
            near,
            detections: Vec::new(),
            span: None,
            satellite: None,
            burned: Default::default(),
            files: 0,
            rows_read: 0,
            cells: None,
        })
    }

    /// Adds the text of one FIRMS VIIRS CSV file. Returns the number of rows
    /// read. A report uses one satellite (S-NPP, NOAA-20 or NOAA-21): a file
    /// with another satellite than the files before it is refused whole.
    pub fn add_csv(&mut self, name: &str, text: &str) -> Result<usize, String> {
        let rows = read_firms_from(text.as_bytes(), name).map_err(|e| e.to_string())?;
        let expected = self.satellite.or_else(|| rows.first().map(|d| d.satellite));
        if let (Some(expected), Some(d)) = (
            expected,
            rows.iter().find(|d| Some(d.satellite) != expected),
        ) {
            return Err(format!(
                "{name}: a report uses one satellite at a time ({}), and the file also has satellite {}",
                expected.name(),
                d.satellite.name()
            ));
        }
        if self.satellite.is_none() {
            self.satellite = expected;
        }
        // The record is the period the files cover, also where rows are dropped.
        for d in &rows {
            self.span = Some(match self.span {
                Some((first, last)) => (first.min(d.time), last.max(d.time)),
                None => (d.time, d.time),
            });
        }
        let count = rows.len();
        self.rows_read += count;
        self.files += 1;
        let near = self.near;
        self.detections.extend(
            rows.into_iter()
                .filter(|d| near.is_none_or(|b| b.contains(d.lat, d.lon))),
        );
        Ok(count)
    }

    /// Adds a burned-area map for one year: a GeoTIFF in latitude and longitude
    /// (EPSG:4326) with 1 where burned. Several maps of one year are united.
    /// Returns what was read inside the place as JSON, so a page can warn:
    /// `{"year", "pixels_in_place", "burned_pixels", "other_values"}`.
    pub fn add_burned_map(
        &mut self,
        name: &str,
        year: i32,
        bytes: &[u8],
    ) -> Result<String, String> {
        if !(1900..=2200).contains(&year) {
            return Err(format!("{name}: the year {year} is not a year of a record"));
        }
        let bbox = self.area.bbox();
        let map = Raster::read_window_bytes(name, bytes, bbox).map_err(|e| e.to_string())?;
        let area = &self.area;
        let (all, ones, other) = map.count_in(bbox, &|lat, lon| area.contains(lat, lon));
        if all == 0 {
            return Err(format!(
                "{name}: the map does not cover the place you chose (or its pixels are larger than the place)"
            ));
        }
        self.burned.entry(year).or_default().push(map);
        Ok(json!({
            "year": year,
            "pixels_in_place": all,
            "burned_pixels": ones,
            "other_values": other,
        })
        .to_string())
    }

    /// The report as JSON, with the layout of `karhutla report` plus a `run`
    /// block that says what it was made from.
    pub fn finish(&mut self) -> Result<String, String> {
        let Some((first, last)) = self.span else {
            return Err("no file with detections was added".into());
        };
        let config = FilterConfig {
            drop_low_confidence: !self.options.keep_low_confidence,
            ..Default::default()
        };
        let (kept, _) = filter(self.detections.clone(), &config);
        let linker = SpaceTimeLinker {
            radius_m: self.options.radius_m,
            max_gap_minutes: self.options.gap_days * 1440,
        };
        let catalog = track(&kept, &linker);
        let seen = first.parts().0 as i32..=last.parts().0 as i32;
        let record = match self.options.record {
            Some((a, b)) if a <= *seen.start() && *seen.end() <= b => a..=b,
            Some((a, b)) => {
                return Err(format!(
                    "the files have rows from {} to {}, outside the record {a} to {b}",
                    seen.start(),
                    seen.end()
                ))
            }
            None => seen,
        };
        let mut report = area_report(&self.area, &catalog, record.clone(), &self.options.periods)
            .map_err(|e| e.to_string())?;
        if let Some(satellite) = self.satellite {
            report.set_satellite(satellite.name());
        }
        if let Some(gaps) = &self.gaps {
            report
                .set_data_gaps(gaps.clone())
                .map_err(|e| e.to_string())?;
        }
        if !self.burned.is_empty() {
            let area = &self.area;
            let by_year: Vec<(i32, f64)> = self
                .burned
                .iter()
                .map(|(year, maps)| {
                    (
                        *year,
                        burned_hectares(maps, area.bbox(), &|lat, lon| area.contains(lat, lon)),
                    )
                })
                .collect();
            report.set_burned(&by_year);
        }
        let cells = burn_years(&self.area, &catalog, record).map_err(|e| e.to_string())?;
        let rows: Vec<(f64, f64, u32)> = cells
            .iter()
            .map(|c| (round5(c.lat), round5(c.lon), c.years))
            .collect();
        self.cells =
            Some(json!({ "cell_m": karhutla_core::geo::CELL_M, "cells": rows }).to_string());
        let mut value = serde_json::to_value(&report).map_err(|e| e.to_string())?;
        value["run"] = json!({
            "library_version": env!("CARGO_PKG_VERSION"),
            "files": self.files,
            "rows_read": self.rows_read,
            "rows_near_area": self.detections.len(),
            "filter": {
                "keep_low_confidence": self.options.keep_low_confidence,
                "margin_deg": self.options.margin_deg,
            },
            "linker": linker,
        });
        serde_json::to_string(&value).map_err(|e| e.to_string())
    }
}

impl Builder {
    /// For a map, after `finish`: `{"cell_m": 375, "cells": [[lat, lon, years], ...]}`
    /// with the centre of every cell of the area that was under an event
    /// footprint, and in how many years of the record.
    pub fn cells(&self) -> Result<String, String> {
        self.cells
            .clone()
            .ok_or_else(|| "call finish before cells".to_string())
    }
}

/// JavaScript: `const b = new AreaReportBuilder(areaGeojson, optionsJson);`
/// `b.addCsv(name, text)` for each file, then `JSON.parse(b.finish())`.
#[wasm_bindgen]
pub struct AreaReportBuilder(Builder);

#[wasm_bindgen]
impl AreaReportBuilder {
    #[wasm_bindgen(constructor)]
    pub fn new(area_geojson: &str, options_json: &str) -> Result<AreaReportBuilder, JsError> {
        Builder::new(area_geojson, options_json)
            .map(Self)
            .map_err(|e| JsError::new(&e))
    }

    #[wasm_bindgen(js_name = addCsv)]
    pub fn add_csv(&mut self, name: &str, text: &str) -> Result<usize, JsError> {
        self.0.add_csv(name, text).map_err(|e| JsError::new(&e))
    }

    /// A burned-area map of one year (the bytes of a GeoTIFF). Returns a JSON
    /// summary of what was read in the place.
    #[wasm_bindgen(js_name = addBurnedMap)]
    pub fn add_burned_map(
        &mut self,
        name: &str,
        year: i32,
        bytes: &[u8],
    ) -> Result<String, JsError> {
        self.0
            .add_burned_map(name, year, bytes)
            .map_err(|e| JsError::new(&e))
    }

    pub fn finish(&mut self) -> Result<String, JsError> {
        self.0.finish().map_err(|e| JsError::new(&e))
    }

    /// After `finish`: the cells of the area and the years each was under fire.
    pub fn cells(&self) -> Result<String, JsError> {
        self.0.cells().map_err(|e| JsError::new(&e))
    }
}
