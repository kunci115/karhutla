#![cfg(feature = "flatgeobuf")]
use karhutla_core::geo::{Cell, CELL_HA};
use karhutla_core::{BBox, Catalog, Event, UtcMinutes};
use karhutla_io::write_footprints_flatgeobuf;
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

fn read_back(path: &std::path::Path) -> serde_json::Value {
    use geozero::geojson::GeoJsonWriter;
    use geozero::GeozeroDatasource;
    let mut file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut fgb = flatgeobuf::FgbReader::open(&mut file)
        .unwrap()
        .select_all_seq()
        .unwrap();
    let mut out = Vec::new();
    fgb.process(&mut GeoJsonWriter::new(&mut out)).unwrap();
    serde_json::from_slice(&out).unwrap()
}

#[test]
fn footprints_round_trip_with_properties_and_an_index() {
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fp.fgb");
    write_footprints_flatgeobuf(&path, &catalog()).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..3], b"fgb");

    let fc = read_back(&path);
    let features = fc["features"].as_array().unwrap();
    assert_eq!(features.len(), 2);
    // The index sorts the features along a Hilbert curve, so find them by id.
    let by_id = |id: &str| {
        features
            .iter()
            .find(|f| f["properties"]["event_id"] == id)
            .unwrap()
    };
    let (a, b) = (by_id("a"), by_id("b"));
    assert_eq!(a["properties"]["detections"], 2);
    assert_eq!(a["properties"]["peat_pct"], 40.0);
    assert!(b["properties"].get("peat_pct").is_none_or(|v| v.is_null()));
    assert_eq!(a["geometry"]["type"], "MultiPolygon");
    // The L of three cells is one polygon; the two cells touching at a corner are two.
    assert_eq!(a["geometry"]["coordinates"].as_array().unwrap().len(), 1);
    assert_eq!(b["geometry"]["coordinates"].as_array().unwrap().len(), 2);
    let area = a["properties"]["footprint_area_ha"].as_f64().unwrap();
    assert!((area - 3.0 * CELL_HA).abs() < 1e-9);
}

#[test]
fn the_same_catalog_gives_the_same_bytes() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    write_footprints_flatgeobuf(&dir.join("one.fgb"), &catalog()).unwrap();
    write_footprints_flatgeobuf(&dir.join("two.fgb"), &catalog()).unwrap();
    assert_eq!(
        std::fs::read(dir.join("one.fgb")).unwrap(),
        std::fs::read(dir.join("two.fgb")).unwrap()
    );
}
