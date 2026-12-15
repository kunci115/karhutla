use karhutla_core::geo::CELL_HA;
use karhutla_core::{Confidence, DayNight, Detection, Satellite, UtcMinutes};
use karhutla_events::{track, SpaceTimeLinker};
use karhutla_report::{area_report, return_value, Area, SCHEMA};

const SQUARE: &str = r#"{"type":"Feature","properties":{"name":"Blok A"},"geometry":
{"type":"Polygon","coordinates":[[[110.0,-2.1],[110.1,-2.1],[110.1,-2.0],[110.0,-2.0],[110.0,-2.1]]]}}"#;

fn detection(lat: f64, lon: f64, date: &str) -> Detection {
    Detection {
        lat,
        lon,
        scan_km: 0.4,
        track_km: 0.4,
        time: UtcMinutes::parse(date, "0600").unwrap(),
        satellite: Satellite::SNpp,
        confidence: Confidence::Nominal,
        frp_mw: 5.0,
        day_night: DayNight::Day,
        kind: Some(0),
    }
}

fn linker() -> SpaceTimeLinker {
    SpaceTimeLinker {
        radius_m: 1000.0,
        max_gap_minutes: 5 * 1440,
    }
}

#[test]
fn reads_a_feature_with_its_name() {
    let a = Area::from_geojson(SQUARE).unwrap();
    assert_eq!(a.name.as_deref(), Some("Blok A"));
    assert!(a.contains(-2.05, 110.05));
    assert!(!a.contains(-2.05, 110.2));
    assert!(!a.contains(-1.95, 110.05));
}

#[test]
fn reads_collections_multipolygons_and_holes() {
    let collection = format!(r#"{{"type":"FeatureCollection","features":[{SQUARE}]}}"#);
    assert!(Area::from_geojson(&collection)
        .unwrap()
        .contains(-2.05, 110.05));

    let multi = r#"{"type":"MultiPolygon","coordinates":[
      [[[110.0,-2.1],[110.1,-2.1],[110.1,-2.0],[110.0,-2.0],[110.0,-2.1]]],
      [[[111.0,-3.1],[111.1,-3.1],[111.1,-3.0],[111.0,-3.0],[111.0,-3.1]]]]}"#;
    let a = Area::from_geojson(multi).unwrap();
    assert!(a.contains(-2.05, 110.05) && a.contains(-3.05, 111.05));
    assert!(!a.contains(-2.5, 110.5));

    let hole = r#"{"type":"Polygon","coordinates":[
      [[110.0,-2.1],[110.1,-2.1],[110.1,-2.0],[110.0,-2.0],[110.0,-2.1]],
      [[110.04,-2.06],[110.06,-2.06],[110.06,-2.04],[110.04,-2.04],[110.04,-2.06]]]}"#;
    let a = Area::from_geojson(hole).unwrap();
    assert!(a.contains(-2.02, 110.02));
    assert!(!a.contains(-2.05, 110.05));
}

#[test]
fn the_area_in_hectares_is_close_to_the_true_area() {
    let half_degree = r#"{"type":"Polygon","coordinates":[[[110.0,-2.5],[110.5,-2.5],[110.5,-2.0],[110.0,-2.0],[110.0,-2.5]]]}"#;
    let cells = Area::from_geojson(half_degree).unwrap().cells().unwrap();
    // R² · Δλ · (sin φ₂ − sin φ₁) = 308,869 hectares. Cells are in or out by
    // their centre, so a small area is off by up to a row of cells.
    let ha = cells.len() as f64 * CELL_HA;
    assert!((ha - 308_869.0).abs() < 0.01 * 308_869.0, "{ha}");
}

#[test]
fn refuses_what_is_not_a_usable_polygon() {
    for (text, expected) in [
        ("not json", "GeoJSON"),
        (r#"{"type":"Point","coordinates":[110.0,-2.0]}"#, "Polygon"),
        (
            r#"{"type":"FeatureCollection","features":[]}"#,
            "no polygon",
        ),
        (
            r#"{"type":"Polygon","coordinates":[[[110.0,-2.1],[110.1,-2.1],[110.0,-2.1]]]}"#,
            "at least 4",
        ),
        // Latitude first: 110 is not a latitude.
        (
            r#"{"type":"Polygon","coordinates":[[[-2.1,110.0],[-2.1,110.1],[-2.0,110.1],[-2.0,110.0],[-2.1,110.0]]]}"#,
            "longitude, latitude",
        ),
        (
            r#"{"type":"Polygon","coordinates":[[[110.0,-2.1],[110.1,-2.1],[110.1,-2.0],[110.0,-2.0],[110.0,-2.05]]]}"#,
            "closed",
        ),
    ] {
        let e = Area::from_geojson(text).expect_err(text).to_string();
        assert!(e.contains(expected), "{text}: {e}");
    }
    // The whole of Indonesia in one area is too much for one report.
    let huge = r#"{"type":"Polygon","coordinates":[[[60.0,-40.0],[160.0,-40.0],[160.0,40.0],[60.0,40.0],[60.0,-40.0]]]}"#;
    let e = Area::from_geojson(huge)
        .unwrap()
        .cells()
        .err()
        .unwrap()
        .to_string();
    assert!(e.contains("too large"), "{e}");
}

#[test]
fn return_value_reads_the_seasons_as_a_staircase() {
    let worst_first = [40.0, 30.0, 20.0, 10.0];
    // Rank (S+1)/R: 5 years is the worst of 4 seasons.
    assert_eq!(return_value(&worst_first, 5.0), (40.0, false));
    assert_eq!(return_value(&worst_first, 2.5), (30.0, false));
    assert_eq!(return_value(&worst_first, 2.0), (25.0, false));
    assert_eq!(return_value(&worst_first, 1.0), (10.0, false));
    // Longer than the record: the worst season, and flagged.
    assert_eq!(return_value(&worst_first, 10.0), (40.0, true));
    assert_eq!(return_value(&[], 10.0), (0.0, true));
}

#[test]
fn report_counts_fire_inside_the_area_by_year() {
    let detections = vec![
        // One event inside, 2015.
        detection(-2.050, 110.050, "2015-09-01"),
        detection(-2.052, 110.052, "2015-09-02"),
        detection(-2.054, 110.054, "2015-09-03"),
        // Outside, 2016.
        detection(-3.5, 112.0, "2016-09-01"),
        // Inside, 2017, two separate events.
        detection(-2.02, 110.02, "2017-08-10"),
        detection(-2.08, 110.08, "2017-10-10"),
    ];
    let catalog = track(&detections, &linker());
    let area = Area::from_geojson(SQUARE).unwrap();
    let r = area_report(&area, &catalog, 2014..=2018, &[2.0, 5.0, 20.0]).unwrap();

    assert_eq!(r.schema, SCHEMA);
    assert_eq!(r.area.name.as_deref(), Some("Blok A"));
    assert_eq!(
        (r.record.first_year, r.record.last_year, r.record.seasons),
        (2014, 2018, 5)
    );
    let years: Vec<_> = r
        .years
        .iter()
        .map(|y| (y.year, y.detections, y.events))
        .collect();
    assert_eq!(
        years,
        [
            (2014, 0, 0),
            (2015, 3, 1),
            (2016, 0, 0),
            (2017, 2, 2),
            (2018, 0, 0)
        ]
    );
    assert!(r.years[1].footprint_ha > 0.0 && r.years[2].footprint_ha == 0.0);
    assert!(r.years[1].share_of_area > 0.0 && r.years[1].share_of_area < 0.1);
    assert_eq!(r.summary.years_with_fire, 2);
    let mean = (r.years[1].footprint_ha + r.years[3].footprint_ha) / 5.0;
    assert!((r.summary.mean_annual_footprint_ha - mean).abs() < 1e-9);
    assert_eq!(
        r.summary.worst_year,
        Some(if r.years[1].footprint_ha >= r.years[3].footprint_ha {
            2015
        } else {
            2017
        })
    );
    // Detections by month, January first.
    assert_eq!(r.months[7], 1);
    assert_eq!(r.months[8], 3);
    assert_eq!(r.months[9], 1);
    assert_eq!(r.months.iter().sum::<usize>(), 5);

    assert_eq!(r.return_periods.len(), 3);
    assert!(!r.return_periods[0].beyond_record && r.return_periods[2].beyond_record);
    assert_eq!(r.largest_events.len(), 3);
    assert!(r.largest_events[0].ha_in_area >= r.largest_events[1].ha_in_area);
    assert!(!r.caveats.is_empty());

    // JSON is the contract for interfaces.
    let json: serde_json::Value =
        serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(json["schema"], SCHEMA);
    assert_eq!(json["years"][1]["year"], 2015);
    assert!(r.to_markdown().contains("Blok A"));
}

#[test]
fn an_event_across_the_edge_counts_only_its_part_inside() {
    // On the eastern edge of the square.
    let detections = vec![
        detection(-2.05, 110.0995, "2015-09-01"),
        detection(-2.05, 110.1030, "2015-09-01"),
    ];
    let catalog = track(&detections, &linker());
    assert_eq!(catalog.events.len(), 1);
    let area = Area::from_geojson(SQUARE).unwrap();
    let r = area_report(&area, &catalog, 2015..=2015, &[2.0]).unwrap();
    let e = &r.largest_events[0];
    assert!(e.ha_in_area > 0.0 && e.ha_in_area < e.footprint_ha, "{e:?}");
    assert_eq!(r.years[0].detections, 1);
}

#[test]
fn an_area_without_fire_gives_zeros_not_an_error() {
    let catalog = track(&[detection(-3.5, 112.0, "2016-09-01")], &linker());
    let area = Area::from_geojson(SQUARE).unwrap();
    let r = area_report(&area, &catalog, 2016..=2017, &[2.0]).unwrap();
    assert_eq!(r.summary.years_with_fire, 0);
    assert_eq!(r.summary.worst_year, None);
    assert_eq!(r.return_periods[0].footprint_ha, 0.0);
    assert!(r.largest_events.is_empty());
}

#[test]
fn burn_years_counts_the_years_each_cell_was_under_hotspots() {
    let detections = vec![
        // The same spot in 2015 and 2017, another spot in 2017 only.
        detection(-2.05, 110.05, "2015-09-01"),
        detection(-2.05, 110.05, "2017-09-01"),
        detection(-2.08, 110.08, "2017-10-10"),
        // Outside the area.
        detection(-3.5, 112.0, "2016-09-01"),
    ];
    let catalog = track(&detections, &linker());
    let area = Area::from_geojson(SQUARE).unwrap();
    let cells = karhutla_report::burn_years(&area, &catalog, 2014..=2018).unwrap();
    assert!(!cells.is_empty());
    assert!(cells.iter().all(|c| area.contains(c.lat, c.lon)));
    let twice = cells.iter().filter(|c| c.years == 2).count();
    let once = cells.iter().filter(|c| c.years == 1).count();
    assert!(twice > 0 && once > 0 && twice + once == cells.len());
    // The cell of the repeated spot burned twice.
    let near = cells
        .iter()
        .min_by(|a, b| {
            let d = |c: &karhutla_report::CellYears| (c.lat + 2.05).abs() + (c.lon - 110.05).abs();
            d(a).total_cmp(&d(b))
        })
        .unwrap();
    assert_eq!(near.years, 2);
    // An event of a year outside the record is not counted.
    let short = karhutla_report::burn_years(&area, &catalog, 2015..=2015).unwrap();
    assert!(short.iter().all(|c| c.years == 1));
}
