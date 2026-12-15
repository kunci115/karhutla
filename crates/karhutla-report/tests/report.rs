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

#[test]
fn an_area_smaller_than_a_cell_is_refused() {
    // About 10 m across: no cell centre falls inside.
    let tiny = r#"{"type":"Polygon","coordinates":[[[110.0501,-2.0501],[110.0502,-2.0501],[110.0502,-2.0500],[110.0501,-2.0500],[110.0501,-2.0501]]]}"#;
    let area = Area::from_geojson(tiny).unwrap();
    let catalog = track(&[detection(-2.05, 110.05, "2015-09-01")], &linker());
    let e = area_report(&area, &catalog, 2015..=2015, &[2.0]).unwrap_err();
    assert!(e.to_string().contains("smaller than one 375 m cell"), "{e}");
}

#[test]
fn a_small_area_says_so() {
    // About 1.1 km across: fewer than 20 cells.
    let small = r#"{"type":"Polygon","coordinates":[[[110.05,-2.06],[110.06,-2.06],[110.06,-2.05],[110.05,-2.05],[110.05,-2.06]]]}"#;
    let area = Area::from_geojson(small).unwrap();
    let catalog = track(&[detection(-2.055, 110.055, "2015-09-01")], &linker());
    let r = area_report(&area, &catalog, 2015..=2015, &[2.0]).unwrap();
    assert!(r.area.cells > 0 && r.area.cells < 20);
    assert!(r
        .caveats
        .iter()
        .any(|c| c.contains("has only") && c.contains("cells")));
    // The large test square has no such line.
    let big = area_report(
        &Area::from_geojson(SQUARE).unwrap(),
        &catalog,
        2015..=2015,
        &[2.0],
    )
    .unwrap();
    assert!(!big.caveats.iter().any(|c| c.contains("has only")));
    // Every report says how the footprint compares with burned area.
    assert!(big.caveats.iter().any(|c| c.contains("2 to 3 times")));
}

#[test]
fn days_without_any_row_are_found_and_shown_per_year() {
    use karhutla_report::data_gaps;
    let day = |date: &str| UtcMinutes::parse(date, "0000").unwrap().day();
    // 2015 has data on every day but 3 to 5 March; 2016 only on 1 January.
    let mut days: std::collections::BTreeSet<i64> =
        (day("2015-01-01")..=day("2016-01-01")).collect();
    for d in day("2015-03-03")..=day("2015-03-05") {
        days.remove(&d);
    }
    let gaps = data_gaps(&days, 2015..=2016);
    assert_eq!(gaps.len(), 2);
    assert_eq!(
        (gaps[0].first.as_str(), gaps[0].last.as_str(), gaps[0].days),
        ("2015-03-03", "2015-03-05", 3)
    );
    assert_eq!(
        (gaps[1].first.as_str(), gaps[1].last.as_str(), gaps[1].days),
        ("2016-01-02", "2016-12-31", 365)
    );

    let catalog = track(&[detection(-2.05, 110.05, "2015-09-01")], &linker());
    let area = Area::from_geojson(SQUARE).unwrap();
    let mut r = area_report(&area, &catalog, 2015..=2016, &[2.0]).unwrap();
    assert_eq!(r.years[0].days_without_data, None);
    let before = r.caveats.len();
    r.set_data_gaps(gaps).unwrap();
    assert_eq!(r.years[0].days_without_data, Some(3));
    assert_eq!(r.years[1].days_without_data, Some(365));
    assert_eq!(r.data_gaps.as_ref().unwrap().len(), 2);
    assert_eq!(r.caveats.len(), before + 1);
    assert!(r.to_markdown().contains("Days without data"));

    // A gap across new year is split between the years.
    let mut r = area_report(&area, &catalog, 2015..=2016, &[2.0]).unwrap();
    r.set_data_gaps(vec![karhutla_report::DataGap::new(
        "2015-12-30",
        "2016-01-02",
    )
    .unwrap()])
        .unwrap();
    assert_eq!(r.years[0].days_without_data, Some(2));
    assert_eq!(r.years[1].days_without_data, Some(2));
    assert!(karhutla_report::DataGap::new("2016-01-02", "2015-12-30").is_err());
    assert!(karhutla_report::DataGap::new("soon", "2015-12-30").is_err());
}

#[test]
fn features_can_be_read_one_by_one() {
    let two = format!(
        r#"{{"type":"FeatureCollection","features":[{SQUARE},
        {{"type":"Feature","properties":{{"name":"Blok B","id":7}},"geometry":{{"type":"Polygon","coordinates":[[[111.0,-3.1],[111.1,-3.1],[111.1,-3.0],[111.0,-3.0],[111.0,-3.1]]]}}}}]}}"#
    );
    let areas = Area::features(&two).unwrap();
    assert_eq!(areas.len(), 2);
    assert_eq!(areas[0].name.as_deref(), Some("Blok A"));
    assert_eq!(areas[1].name.as_deref(), Some("Blok B"));
    assert!(areas[1].contains(-3.05, 111.05) && !areas[1].contains(-2.05, 110.05));
    // A bare geometry is one area.
    assert_eq!(Area::features(SQUARE).unwrap().len(), 1);
}

/// Peat west of longitude 110.05, other land east of it.
struct Split;
impl karhutla_core::CellSampler for Split {
    fn sample(&self, _lat: f64, lon: f64) -> Option<u8> {
        Some(u8::from(lon < 110.05))
    }
}
struct Nothing;
impl karhutla_core::CellSampler for Nothing {
    fn sample(&self, _lat: f64, _lon: f64) -> Option<u8> {
        None
    }
}

#[test]
fn peat_share_of_the_area_and_of_the_footprint() {
    let area = Area::from_geojson(SQUARE).unwrap();
    let catalog = track(
        &[
            detection(-2.05, 110.02, "2015-09-01"),
            detection(-2.05, 110.08, "2017-09-01"),
            detection(-2.05, 110.081, "2017-09-02"),
        ],
        &linker(),
    );
    let info = karhutla_report::peat_info(&area, &catalog, 2014..=2018, &Split).unwrap();
    assert!((info.area_share.unwrap() - 0.5).abs() < 0.03, "{info:?}");
    // One footprint on peat in 2015 and one off peat in 2017: cell-years on
    // peat are fewer than half, because the 2017 event is the larger one.
    let f = info.footprint_share.unwrap();
    assert!(f > 0.0 && f < 0.5, "{f}");
    assert_eq!(info.coverage, 1.0);

    let none = karhutla_report::peat_info(&area, &catalog, 2014..=2018, &Nothing).unwrap();
    assert_eq!(none.coverage, 0.0);
    assert!(none.area_share.is_none() && none.footprint_share.is_none());

    // No fire in the area: no footprint share, but the area share is known.
    let quiet = track(&[detection(-9.0, 100.0, "2015-09-01")], &linker());
    let info = karhutla_report::peat_info(&area, &quiet, 2014..=2018, &Split).unwrap();
    assert!(info.footprint_share.is_none());
    assert!(info.area_share.is_some());

    let mut report = area_report(&area, &catalog, 2014..=2018, &[2.0]).unwrap();
    let low = karhutla_report::PeatInfo {
        area_share: Some(0.1),
        footprint_share: None,
        coverage: 0.5,
    };
    report.set_peat(low);
    assert!(report.caveats.iter().any(|c| c.contains("peat map")));
}
