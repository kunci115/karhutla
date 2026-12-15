use crate::{file_name, IoError};
use karhutla_core::{Catalog, Confidence, DayNight, Event, FilterReport};
use serde::Serialize;
use serde_json::json;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InputHash {
    pub file_name: String,
    pub sha256: String,
}

/// Everything needed to reproduce a run. No timestamps, no absolute paths.
#[derive(Debug, Clone, Serialize)]
pub struct Manifest {
    pub library_version: String,
    pub config: serde_json::Value,
    /// Sorted by hash, then name, by the caller.
    pub inputs: Vec<InputHash>,
    pub filter: FilterReport,
}

const EVENT_HEADER: [&str; 15] = [
    "event_id",
    "first_utc",
    "last_utc",
    "detections",
    "centroid_lat",
    "centroid_lon",
    "west",
    "south",
    "east",
    "north",
    "footprint_area_ha",
    "frp_total_mw",
    "frp_max_mw",
    "peat_pct",
    "landcover_pct",
];

const DETECTION_HEADER: [&str; 12] = [
    "event_id",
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
    "type",
];

/// Write `events.csv`, `detections.csv`, `events.geojson` (a point per event),
/// `footprints.geojson` (the outline of each footprint) and `manifest.json`.
pub fn write_catalog(dir: &Path, catalog: &Catalog, manifest: &Manifest) -> Result<(), IoError> {
    std::fs::create_dir_all(dir).map_err(|e| io_error(dir, e))?;
    write_events(&dir.join("events.csv"), &catalog.events)?;
    write_detections(&dir.join("detections.csv"), catalog)?;
    let features: Vec<_> = catalog.events.iter().map(feature).collect();
    write_json(
        &dir.join("events.geojson"),
        &json!({"type": "FeatureCollection", "features": features}),
    )?;
    let outlines: Vec<_> = catalog.events.iter().map(footprint_feature).collect();
    write_json(
        &dir.join("footprints.geojson"),
        &json!({"type": "FeatureCollection", "features": outlines}),
    )?;
    write_json(&dir.join("manifest.json"), manifest)
}

fn io_error(path: &Path, e: impl std::fmt::Display) -> IoError {
    IoError::Io {
        path: file_name(path),
        message: e.to_string(),
    }
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), IoError> {
    let mut text = serde_json::to_string_pretty(value).map_err(|e| io_error(path, e))?;
    text.push('\n');
    std::fs::write(path, text).map_err(|e| io_error(path, e))
}

fn write_csv<const N: usize>(
    path: &Path,
    header: [&str; N],
    rows: impl Iterator<Item = [String; N]>,
) -> Result<(), IoError> {
    let mut w = csv::Writer::from_path(path).map_err(|e| io_error(path, e))?;
    w.write_record(header).map_err(|e| io_error(path, e))?;
    for row in rows {
        w.write_record(&row).map_err(|e| io_error(path, e))?;
    }
    w.flush().map_err(|e| io_error(path, e))
}

fn write_events(path: &Path, events: &[Event]) -> Result<(), IoError> {
    write_csv(
        path,
        EVENT_HEADER,
        events.iter().map(|e| {
            let landcover: Vec<String> = e
                .landcover_pct
                .iter()
                .map(|(k, v)| format!("{k}:{v}"))
                .collect();
            [
                e.id.clone(),
                e.first.to_iso(),
                e.last.to_iso(),
                e.members.len().to_string(),
                e.centroid.0.to_string(),
                e.centroid.1.to_string(),
                e.bbox.west.to_string(),
                e.bbox.south.to_string(),
                e.bbox.east.to_string(),
                e.bbox.north.to_string(),
                e.footprint_area_ha.to_string(),
                e.frp_total_mw.to_string(),
                e.frp_max_mw.to_string(),
                e.peat_pct.map_or(String::new(), |v| v.to_string()),
                landcover.join(";"),
            ]
        }),
    )
}

fn write_detections(path: &Path, catalog: &Catalog) -> Result<(), IoError> {
    write_csv(
        path,
        DETECTION_HEADER,
        catalog
            .detections
            .iter()
            .zip(&catalog.event_of)
            .map(|(d, &event)| {
                let (y, mo, day, h, mi) = d.time.parts();
                let confidence = match d.confidence {
                    Confidence::Low => "l",
                    Confidence::Nominal => "n",
                    Confidence::High => "h",
                };
                [
                    catalog.events[event].id.clone(),
                    d.lat.to_string(),
                    d.lon.to_string(),
                    d.scan_km.to_string(),
                    d.track_km.to_string(),
                    format!("{y:04}-{mo:02}-{day:02}"),
                    format!("{h:02}{mi:02}"),
                    d.satellite.code().to_string(),
                    confidence.to_string(),
                    d.frp_mw.to_string(),
                    match d.day_night {
                        DayNight::Day => "D".to_string(),
                        DayNight::Night => "N".to_string(),
                    },
                    d.kind.map_or(String::new(), |k| k.to_string()),
                ]
            }),
    )
}

/// The cells of an event as polygons: neighbours merged, a hole for every void.
/// This is the area under hotspots, not burned area.
pub(crate) fn footprint_polygons(e: &Event) -> Vec<Vec<Vec<[f64; 2]>>> {
    let ring = |r: &[karhutla_core::geo::Vertex]| {
        let mut points: Vec<[f64; 2]> = r
            .iter()
            .map(|&v| {
                let (lon, lat) = karhutla_core::geo::vertex_lonlat(v);
                // 1e-9 degree is 0.1 mm: it shortens the file and moves no edge.
                [round9(lon), round9(lat)]
            })
            .collect();
        points.push(points[0]);
        points
    };
    // GeoJSON wants the outer ring counter-clockwise and holes clockwise, which
    // is how `dissolve` returns them in a plane with x east and y north.
    karhutla_core::geo::dissolve(&e.footprint)
        .iter()
        .map(|p| {
            let mut rings = vec![ring(&p.outer)];
            rings.extend(p.holes.iter().map(|h| ring(h)));
            rings
        })
        .collect()
}

fn footprint_feature(e: &Event) -> serde_json::Value {
    let polygons = footprint_polygons(e);
    json!({
        "type": "Feature",
        "geometry": {"type": "MultiPolygon", "coordinates": polygons},
        "properties": {
            "event_id": e.id,
            "first_utc": e.first.to_iso(),
            "last_utc": e.last.to_iso(),
            "footprint_area_ha": e.footprint_area_ha,
        }
    })
}

fn round9(x: f64) -> f64 {
    libm::round(x * 1e9) / 1e9
}

fn feature(e: &Event) -> serde_json::Value {
    json!({
        "type": "Feature",
        "geometry": {"type": "Point", "coordinates": [e.centroid.1, e.centroid.0]},
        "properties": {
            "event_id": e.id,
            "first_utc": e.first.to_iso(),
            "last_utc": e.last.to_iso(),
            "detections": e.members.len(),
            "footprint_area_ha": e.footprint_area_ha,
            "frp_total_mw": e.frp_total_mw,
            "frp_max_mw": e.frp_max_mw,
            "peat_pct": e.peat_pct,
            "landcover_pct": e.landcover_pct,
            "daily": e.daily,
        }
    })
}
