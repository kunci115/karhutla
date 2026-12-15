use crate::{file_name, IoError};
use karhutla_core::{Confidence, DayNight, Detection, Satellite, UtcMinutes};
use std::path::Path;

const COLUMNS: [&str; 10] = [
    "latitude",
    "longitude",
    "scan",
    "track",
    "acq_date",
    "acq_time",
    "satellite",
    "confidence",
    "frp",
    "daynight",
];

/// Read a FIRMS VIIRS 375 m CSV. Columns are found by name; extra ones are ignored.
pub fn read_firms(path: &Path) -> Result<Vec<Detection>, IoError> {
    let name = file_name(path);
    let file = std::fs::File::open(path).map_err(|e| IoError::Io {
        path: name.clone(),
        message: e.to_string(),
    })?;
    read_firms_from(file, &name)
}

/// The same from any reader, such as the text of an uploaded file. `name` is
/// used in error messages.
pub fn read_firms_from(source: impl std::io::Read, name: &str) -> Result<Vec<Detection>, IoError> {
    let name = name.to_string();
    let io = |e: csv::Error| IoError::Io {
        path: name.clone(),
        message: e.to_string(),
    };
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(source);
    let headers = reader.headers().map_err(io)?.clone();
    let find = |column: &str| {
        headers
            .iter()
            .position(|h| h.trim_start_matches('\u{feff}') == column)
    };
    let mut at = [0usize; COLUMNS.len()];
    for (slot, column) in at.iter_mut().zip(COLUMNS) {
        *slot = find(column).ok_or_else(|| IoError::MissingColumn {
            path: name.clone(),
            column: column.to_string(),
        })?;
    }
    let type_at = find("type");

    let mut out = Vec::new();
    for record in reader.records() {
        let record = record.map_err(io)?;
        let line = record.position().map_or(0, |p| p.line());
        let bad = |column: &str, value: &str| IoError::Row {
            path: name.clone(),
            line,
            column: column.to_string(),
            message: format!("invalid value `{value}`"),
        };
        let field = |i: usize| record.get(at[i]).unwrap_or("");
        let number = |i: usize, ok: fn(f64) -> bool| {
            field(i)
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && ok(*v))
                .ok_or_else(|| bad(COLUMNS[i], field(i)))
        };

        let lat = number(0, |v| (-90.0..=90.0).contains(&v))?;
        let lon = number(1, |v| (-180.0..=180.0).contains(&v))?;
        let scan_km = number(2, |v| v > 0.0 && v <= 10.0)?;
        let track_km = number(3, |v| v > 0.0 && v <= 10.0)?;
        UtcMinutes::parse(field(4), "0000").ok_or_else(|| bad("acq_date", field(4)))?;
        let time =
            UtcMinutes::parse(field(4), field(5)).ok_or_else(|| bad("acq_time", field(5)))?;
        let satellite = match field(6) {
            "N" => Satellite::SNpp,
            "N20" | "1" => Satellite::Noaa20,
            "N21" => Satellite::Noaa21,
            other => return Err(bad("satellite", other)),
        };
        let confidence = match field(7) {
            "l" | "low" => Confidence::Low,
            "n" | "nominal" => Confidence::Nominal,
            "h" | "high" => Confidence::High,
            other => return Err(bad("confidence", other)),
        };
        let frp_mw = number(8, |_| true)?;
        let day_night = match field(9) {
            "D" => DayNight::Day,
            "N" => DayNight::Night,
            other => return Err(bad("daynight", other)),
        };
        let kind = match type_at.and_then(|i| record.get(i)).unwrap_or("") {
            "" => None,
            v => Some(v.parse::<u8>().map_err(|_| bad("type", v))?),
        };
        out.push(Detection {
            lat,
            lon,
            scan_km,
            track_km,
            time,
            satellite,
            confidence,
            frp_mw,
            day_night,
            kind,
        });
    }
    Ok(out)
}
