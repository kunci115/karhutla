//! FlatGeobuf output of the event footprints (feature `flatgeobuf`).
//!
//! The file has a packed spatial index, so a web map can fetch only the part it
//! shows with HTTP range requests.
use crate::write::footprint_polygons;
use crate::{file_name, IoError};
use flatgeobuf::{ColumnType, FgbCrs, FgbWriter, FgbWriterOptions, GeometryType};
use geo_types::{Coord, Geometry, LineString, MultiPolygon, Polygon};
use geozero::{ColumnValue, PropertyProcessor};
use karhutla_core::Catalog;
use std::io::BufWriter;
use std::path::Path;

fn fail(path: &Path, e: impl std::fmt::Display) -> IoError {
    IoError::Io {
        path: file_name(path),
        message: e.to_string(),
    }
}

fn ring(points: &[[f64; 2]]) -> LineString<f64> {
    LineString::new(points.iter().map(|p| Coord { x: p[0], y: p[1] }).collect())
}

/// Writes one feature per event: its footprint as a MultiPolygon in longitude
/// and latitude (EPSG:4326) and the same properties as the Parquet file. Same
/// catalog, same bytes, for one version of this library.
pub fn write_footprints_flatgeobuf(path: &Path, catalog: &Catalog) -> Result<(), IoError> {
    let options = FgbWriterOptions {
        write_index: true,
        crs: FgbCrs {
            code: 4326,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut fgb = FgbWriter::create_with_options("footprints", GeometryType::MultiPolygon, options)
        .map_err(|e| fail(path, e))?;
    for (name, kind, nullable) in [
        ("event_id", ColumnType::String, false),
        ("first_utc", ColumnType::String, false),
        ("last_utc", ColumnType::String, false),
        ("detections", ColumnType::Long, false),
        ("footprint_area_ha", ColumnType::Double, false),
        ("frp_total_mw", ColumnType::Double, false),
        ("frp_max_mw", ColumnType::Double, false),
        ("peat_pct", ColumnType::Double, true),
    ] {
        fgb.add_column(name, kind, |_, col| col.nullable = nullable);
    }
    for e in &catalog.events {
        let polygons: Vec<Polygon<f64>> = footprint_polygons(e)
            .iter()
            .map(|rings| {
                let mut r = rings.iter().map(|r| ring(r));
                let outer = r.next().unwrap_or_else(|| LineString::new(vec![]));
                Polygon::new(outer, r.collect())
            })
            .collect();
        let geometry = Geometry::MultiPolygon(MultiPolygon::new(polygons));
        let (first, last) = (e.first.to_iso(), e.last.to_iso());
        fgb.add_feature_geom(geometry, |f| {
            let _ = f.property(0, "event_id", &ColumnValue::String(&e.id));
            let _ = f.property(1, "first_utc", &ColumnValue::String(&first));
            let _ = f.property(2, "last_utc", &ColumnValue::String(&last));
            let _ = f.property(3, "detections", &ColumnValue::Long(e.members.len() as i64));
            let _ = f.property(
                4,
                "footprint_area_ha",
                &ColumnValue::Double(e.footprint_area_ha),
            );
            let _ = f.property(5, "frp_total_mw", &ColumnValue::Double(e.frp_total_mw));
            let _ = f.property(6, "frp_max_mw", &ColumnValue::Double(e.frp_max_mw));
            if let Some(p) = e.peat_pct {
                let _ = f.property(7, "peat_pct", &ColumnValue::Double(p));
            }
        })
        .map_err(|e| fail(path, e))?;
    }
    let file = std::fs::File::create(path).map_err(|e| fail(path, e))?;
    fgb.write(&mut BufWriter::new(file))
        .map_err(|e| fail(path, e))?;
    Ok(())
}
