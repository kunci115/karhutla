//! GeoParquet 1.1 output of the event footprints (feature `parquet`).
use crate::write::footprint_polygons;
use crate::{file_name, IoError};
use arrow_array::{ArrayRef, BinaryArray, Float64Array, Int64Array, RecordBatch, StringArray};
use arrow_schema::{DataType, Field, Schema};
use karhutla_core::{Catalog, Event};
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::metadata::KeyValue;
use parquet::file::properties::WriterProperties;
use std::path::Path;
use std::sync::Arc;

/// Events per record batch and per row group.
const CHUNK: usize = 50_000;

fn fail(path: &Path, e: impl std::fmt::Display) -> IoError {
    IoError::Io {
        path: file_name(path),
        message: e.to_string(),
    }
}

/// A MultiPolygon as little-endian WKB.
fn wkb(polygons: &[Vec<Vec<[f64; 2]>>]) -> Vec<u8> {
    let mut out = vec![1u8];
    out.extend(6u32.to_le_bytes());
    out.extend((polygons.len() as u32).to_le_bytes());
    for rings in polygons {
        out.push(1);
        out.extend(3u32.to_le_bytes());
        out.extend((rings.len() as u32).to_le_bytes());
        for ring in rings {
            out.extend((ring.len() as u32).to_le_bytes());
            for p in ring {
                out.extend(p[0].to_le_bytes());
                out.extend(p[1].to_le_bytes());
            }
        }
    }
    out
}

fn schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("event_id", DataType::Utf8, false),
        Field::new("first_utc", DataType::Utf8, false),
        Field::new("last_utc", DataType::Utf8, false),
        Field::new("detections", DataType::Int64, false),
        Field::new("footprint_area_ha", DataType::Float64, false),
        Field::new("frp_total_mw", DataType::Float64, false),
        Field::new("frp_max_mw", DataType::Float64, false),
        Field::new("peat_pct", DataType::Float64, true),
        Field::new("geometry", DataType::Binary, false),
    ]))
}

/// Writes one row per event: its properties and its footprint as a
/// MultiPolygon in longitude and latitude (OGC:CRS84, the GeoParquet default).
/// Same catalog, same bytes, for one version of this library.
pub fn write_footprints_parquet(path: &Path, catalog: &Catalog) -> Result<(), IoError> {
    let mut bbox = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut any = false;
    let geo = |bbox: Option<[f64; 4]>| {
        let mut column = serde_json::json!({
            "encoding": "WKB",
            "geometry_types": ["MultiPolygon"],
        });
        if let Some(b) = bbox {
            column["bbox"] = serde_json::json!(b);
        }
        serde_json::json!({
            "version": "1.1.0",
            "primary_column": "geometry",
            "columns": { "geometry": column },
        })
        .to_string()
    };
    // The bounding box goes into the footer, so it is known before the first
    // row is written.
    let polygons: Vec<Vec<Vec<Vec<[f64; 2]>>>> = catalog
        .events
        .iter()
        .map(|e| {
            let p = footprint_polygons(e);
            for rings in &p {
                for ring in rings {
                    for q in ring {
                        any = true;
                        bbox = [
                            bbox[0].min(q[0]),
                            bbox[1].min(q[1]),
                            bbox[2].max(q[0]),
                            bbox[3].max(q[1]),
                        ];
                    }
                }
            }
            p
        })
        .collect();
    let props = WriterProperties::builder()
        .set_created_by("karhutla".to_string())
        .set_compression(Compression::SNAPPY)
        .set_max_row_group_row_count(Some(CHUNK))
        .set_key_value_metadata(Some(vec![KeyValue::new(
            "geo".to_string(),
            geo(any.then_some(bbox)),
        )]))
        .build();
    let file = std::fs::File::create(path).map_err(|e| fail(path, e))?;
    let schema = schema();
    let mut writer =
        ArrowWriter::try_new(file, schema.clone(), Some(props)).map_err(|e| fail(path, e))?;
    for (events, polys) in catalog.events.chunks(CHUNK).zip(polygons.chunks(CHUNK)) {
        let col = |f: &dyn Fn(&Event) -> f64| -> ArrayRef {
            Arc::new(Float64Array::from_iter_values(events.iter().map(f)))
        };
        let text = |f: &dyn Fn(&Event) -> String| -> ArrayRef {
            Arc::new(StringArray::from_iter_values(events.iter().map(f)))
        };
        let geometry: Vec<Vec<u8>> = polys.iter().map(|p| wkb(p)).collect();
        let columns: Vec<ArrayRef> = vec![
            text(&|e| e.id.clone()),
            text(&|e| e.first.to_iso()),
            text(&|e| e.last.to_iso()),
            Arc::new(Int64Array::from_iter_values(
                events.iter().map(|e| e.members.len() as i64),
            )),
            col(&|e| e.footprint_area_ha),
            col(&|e| e.frp_total_mw),
            col(&|e| e.frp_max_mw),
            Arc::new(Float64Array::from_iter(events.iter().map(|e| e.peat_pct))),
            Arc::new(BinaryArray::from_iter_values(geometry.iter())),
        ];
        let batch = RecordBatch::try_new(schema.clone(), columns).map_err(|e| fail(path, e))?;
        writer.write(&batch).map_err(|e| fail(path, e))?;
    }
    writer.close().map_err(|e| fail(path, e))?;
    Ok(())
}
