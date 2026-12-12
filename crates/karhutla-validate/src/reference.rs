use crate::ValidateError;
use karhutla_core::UtcMinutes;
use std::path::Path;

/// One reference burned pixel with the event it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct RefPixel {
    pub lat: f64,
    pub lon: f64,
    /// Days since 1970-01-01.
    pub day: i64,
    pub event: String,
}

/// CSV with columns `lat,lon,date,event_id`.
pub fn read_reference(path: &Path) -> Result<Vec<RefPixel>, ValidateError> {
    let mut out = Vec::new();
    for (line, f) in read_columns(path, ["lat", "lon", "date", "event_id"])? {
        let bad = |column: &str| ValidateError::File {
            path: name(path),
            message: format!("line {line}, column `{column}`: invalid value"),
        };
        out.push(RefPixel {
            lat: coordinate(&f[0], 90.0).ok_or_else(|| bad("lat"))?,
            lon: coordinate(&f[1], 180.0).ok_or_else(|| bad("lon"))?,
            day: UtcMinutes::parse(&f[2], "0000")
                .ok_or_else(|| bad("date"))?
                .day(),
            event: f[3].clone(),
        });
    }
    Ok(out)
}

pub(crate) fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

pub(crate) fn coordinate(s: &str, limit: f64) -> Option<f64> {
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() <= limit)
}

/// The named columns of every row, with its line number.
pub(crate) fn read_columns<const N: usize>(
    path: &Path,
    columns: [&str; N],
) -> Result<Vec<(u64, [String; N])>, ValidateError> {
    let fail = |message: String| ValidateError::File {
        path: name(path),
        message,
    };
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)
        .map_err(|e| fail(e.to_string()))?;
    let headers = reader.headers().map_err(|e| fail(e.to_string()))?.clone();
    let mut at = [0; N];
    for (slot, column) in at.iter_mut().zip(columns) {
        *slot = headers
            .iter()
            .position(|h| h.trim_start_matches('\u{feff}') == column)
            .ok_or_else(|| fail(format!("missing column `{column}`")))?;
    }
    let mut out = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| fail(e.to_string()))?;
        let line = record.position().map_or(0, |p| p.line());
        out.push((line, at.map(|i| record.get(i).unwrap_or("").to_string())));
    }
    Ok(out)
}
