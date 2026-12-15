#![cfg(feature = "parquet")]
use arrow_array::{Array, BinaryArray, Float64Array, RecordBatchReader, StringArray};
use karhutla_core::geo::{Cell, CELL_HA};
use karhutla_core::{BBox, Catalog, Event, UtcMinutes};
use karhutla_io::write_footprints_parquet;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use std::collections::BTreeMap;

fn event(id: &str, cells: &[(i32, i32)], peat: Option<f64>) -> Event {
    let footprint: Vec<Cell> = cells.iter().map(|&(x, y)| Cell { y, x }).collect();
    Event {
        id: id.to_string(),
        members: vec![0, 1],
        first: UtcMinutes::parse("2019-09-01", "0600").unwrap(),
        last: UtcMinutes::parse("2019-09-03", "0600").unwrap(),
        centroid: (-2.0, 110.0),
        bbox: BBox {
            west: 110.0,
            south: -2.0,
            east: 110.1,
            north: -1.9,
        },
        footprint_area_ha: footprint.len() as f64 * CELL_HA,
        footprint,
        frp_total_mw: 12.5,
        frp_max_mw: 7.0,
        daily: vec![],
        peat_pct: peat,
        landcover_pct: BTreeMap::new(),
    }
}

fn catalog() -> Catalog {
    Catalog {
        detections: vec![],
        event_of: vec![],
        events: vec![
            // An L of three cells, and two cells that only touch at a corner.
            event("a", &[(10, 10), (11, 10), (10, 11)], Some(40.0)),
            event("b", &[(50, 50), (51, 51)], None),
        ],
    }
}

#[test]
fn footprints_round_trip_with_geoparquet_metadata() {
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fp.parquet");
    write_footprints_parquet(&path, &catalog()).unwrap();
    let builder =
        ParquetRecordBatchReaderBuilder::try_new(std::fs::File::open(&path).unwrap()).unwrap();

    // The file-level metadata says which column is the geometry and how it is coded.
    let meta = builder.metadata().file_metadata();
    let geo = meta
        .key_value_metadata()
        .unwrap()
        .iter()
        .find(|kv| kv.key == "geo")
        .and_then(|kv| kv.value.clone())
        .expect("a geo key");
    let geo: serde_json::Value = serde_json::from_str(&geo).unwrap();
    assert_eq!(geo["primary_column"], "geometry");
    assert_eq!(geo["columns"]["geometry"]["encoding"], "WKB");
    assert_eq!(
        geo["columns"]["geometry"]["geometry_types"][0],
        "MultiPolygon"
    );
    assert!(geo["version"].as_str().unwrap().starts_with("1."));
    let bbox = geo["columns"]["geometry"]["bbox"].as_array().unwrap();
    assert_eq!(bbox.len(), 4);
    assert!(bbox[0].as_f64().unwrap() < bbox[2].as_f64().unwrap());

    let mut reader = builder.build().unwrap();
    let schema = reader.schema();
    let names: Vec<&str> = schema.fields().iter().map(|f| f.name().as_str()).collect();
    assert_eq!(
        names,
        [
            "event_id",
            "first_utc",
            "last_utc",
            "detections",
            "footprint_area_ha",
            "frp_total_mw",
            "frp_max_mw",
            "peat_pct",
            "geometry"
        ]
    );
    let batch = reader.next().unwrap().unwrap();
    assert_eq!(batch.num_rows(), 2);
    let ids = batch
        .column(0)
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!((ids.value(0), ids.value(1)), ("a", "b"));
    let area = batch
        .column(4)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    assert!((area.value(0) - 3.0 * CELL_HA).abs() < 1e-9);
    let peat = batch
        .column(7)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    assert_eq!(peat.value(0), 40.0);
    assert!(peat.is_null(1), "no peat map is null, not zero");

    // WKB, little endian, MultiPolygon: the L is one polygon of 6 corners
    // (7 points with the closing one), the two diagonal cells are two polygons.
    let wkb = batch
        .column(8)
        .as_any()
        .downcast_ref::<BinaryArray>()
        .unwrap();
    let w = wkb.value(0);
    assert_eq!(w[0], 1);
    assert_eq!(u32::from_le_bytes(w[1..5].try_into().unwrap()), 6);
    assert_eq!(u32::from_le_bytes(w[5..9].try_into().unwrap()), 1);
    let polygon = &w[9..];
    assert_eq!(u32::from_le_bytes(polygon[5..9].try_into().unwrap()), 1);
    assert_eq!(u32::from_le_bytes(polygon[9..13].try_into().unwrap()), 7);
    let w2 = wkb.value(1);
    assert_eq!(u32::from_le_bytes(w2[5..9].try_into().unwrap()), 2);
}

#[test]
fn the_same_catalog_gives_the_same_bytes() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    write_footprints_parquet(&dir.join("one.parquet"), &catalog()).unwrap();
    write_footprints_parquet(&dir.join("two.parquet"), &catalog()).unwrap();
    assert_eq!(
        std::fs::read(dir.join("one.parquet")).unwrap(),
        std::fs::read(dir.join("two.parquet")).unwrap()
    );
}

#[test]
fn an_empty_catalog_writes_a_valid_empty_file() {
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("empty.parquet");
    let empty = Catalog {
        detections: vec![],
        event_of: vec![],
        events: vec![],
    };
    write_footprints_parquet(&path, &empty).unwrap();
    let builder =
        ParquetRecordBatchReaderBuilder::try_new(std::fs::File::open(&path).unwrap()).unwrap();
    assert_eq!(builder.metadata().file_metadata().num_rows(), 0);
}
