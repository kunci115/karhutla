use karhutla_wasm::Builder;

const HEADER: &str = "latitude,longitude,bright_ti4,scan,track,acq_date,acq_time,satellite,instrument,confidence,version,bright_ti5,frp,daynight,type\n";
const AREA: &str = r#"{"type":"Feature","properties":{"name":"Blok A"},"geometry":
{"type":"Polygon","coordinates":[[[110.0,-2.1],[110.1,-2.1],[110.1,-2.0],[110.0,-2.0],[110.0,-2.1]]]}}"#;

fn row(lat: f64, lon: f64, date: &str, satellite: &str, confidence: &str) -> String {
    format!(
        "{lat:.4},{lon:.4},330,0.4,0.4,{date},0600,{satellite},VIIRS,{confidence},2,290,2.0,D,0\n"
    )
}

/// Inside the area in 2015 and 2017, far away in 2016; a low-confidence row
/// (dropped) shows that 2014 and 2018 were observed.
fn files() -> (String, String) {
    let mut early = HEADER.to_string();
    early += &row(-9.5, 100.5, "2014-03-01", "N", "l");
    early += &row(-2.05, 110.05, "2015-09-01", "N", "n");
    early += &row(-2.052, 110.052, "2015-09-02", "N", "n");
    early += &row(-3.5, 112.0, "2016-09-01", "N", "n");
    let mut late = HEADER.to_string();
    late += &row(-2.02, 110.02, "2017-08-10", "N", "n");
    late += &row(-9.5, 100.5, "2018-03-01", "N", "l");
    (early, late)
}

fn report(options: &str, order: [usize; 2]) -> serde_json::Value {
    let (early, late) = files();
    let texts = [("early.csv", early), ("late.csv", late)];
    let mut b = Builder::new(AREA, options).unwrap();
    for i in order {
        b.add_csv(texts[i].0, &texts[i].1).unwrap();
    }
    serde_json::from_str(&b.finish().unwrap()).unwrap()
}

fn detections(r: &serde_json::Value) -> Vec<u64> {
    r["years"]
        .as_array()
        .unwrap()
        .iter()
        .map(|y| y["detections"].as_u64().unwrap())
        .collect()
}

#[test]
fn builds_the_report_from_file_texts() {
    let r = report("", [0, 1]);
    assert_eq!(r["schema"], "karhutla.area-report/1");
    assert_eq!(r["area"]["name"], "Blok A");
    assert_eq!(r["record"]["seasons"], 5);
    assert_eq!(detections(&r), [0, 2, 0, 1, 0]);
    assert_eq!(r["run"]["files"], 2);
    assert_eq!(r["run"]["rows_read"], 6);
    assert_eq!(r["return_periods"].as_array().unwrap().len(), 5);
}

#[test]
fn the_order_of_the_files_does_not_matter() {
    assert_eq!(report("", [0, 1]), report("", [1, 0]));
}

#[test]
fn a_margin_drops_far_rows_but_keeps_the_record_and_the_numbers_inside() {
    let whole = report("", [0, 1]);
    let cut = report(r#"{"margin_deg": 0.25}"#, [0, 1]);
    assert_eq!(cut["record"], whole["record"]);
    assert_eq!(cut["years"], whole["years"]);
    assert_eq!(cut["run"]["rows_read"], 6);
    assert_eq!(cut["run"]["rows_near_area"], 3);
    assert_eq!(whole["run"]["rows_near_area"], 6);
}

#[test]
fn options_are_read_and_checked() {
    let r = report(
        r#"{"periods": [3], "radius_m": 2000, "gap_days": 10}"#,
        [0, 1],
    );
    assert_eq!(r["return_periods"][0]["period"], 3.0);
    assert_eq!(r["run"]["linker"]["radius_m"], 2000.0);
    for (options, expected) in [
        ("{", "options"),
        (r#"{"perods": [3]}"#, "perods"),
        (r#"{"periods": [0.5]}"#, "period"),
        (r#"{"radius_m": -1}"#, "radius_m"),
        (r#"{"gap_days": 9999}"#, "gap_days"),
        (r#"{"margin_deg": -1}"#, "margin_deg"),
    ] {
        let e = match Builder::new(AREA, options) {
            Err(e) => e,
            Ok(mut b) => {
                let (early, _) = files();
                b.add_csv("early.csv", &early).unwrap();
                b.finish().expect_err(options)
            }
        };
        assert!(e.contains(expected), "{options}: {e}");
    }
}

#[test]
fn refuses_bad_input() {
    let e = Builder::new(r#"{"type":"Point","coordinates":[1,2]}"#, "")
        .err()
        .unwrap();
    assert!(e.contains("Polygon"), "{e}");

    let mut b = Builder::new(AREA, "").unwrap();
    assert!(b.cells().unwrap_err().contains("finish"));
    let e = b.finish().unwrap_err();
    assert!(e.contains("no file"), "{e}");

    let noaa = format!("{HEADER}{}", row(-2.05, 110.05, "2019-09-01", "N20", "n"));
    b.add_csv("noaa.csv", &noaa).unwrap();
    let snpp = format!("{HEADER}{}", row(-2.05, 110.05, "2019-09-02", "N", "n"));
    let e = b.add_csv("snpp.csv", &snpp).unwrap_err();
    assert!(e.contains("one satellite") && e.contains("snpp.csv"), "{e}");
    assert!(e.contains("NOAA-20") && e.contains("S-NPP"), "{e}");
    let mixed = format!(
        "{HEADER}{}{}",
        row(-2.05, 110.05, "2019-09-03", "N20", "n"),
        row(-2.05, 110.05, "2019-09-03", "N", "n")
    );
    let e = Builder::new(AREA, "")
        .unwrap()
        .add_csv("mix.csv", &mixed)
        .unwrap_err();
    assert!(e.contains("mix.csv"), "{e}");
    let named: serde_json::Value = serde_json::from_str(&b.finish().unwrap()).unwrap();
    assert_eq!(named["satellite"], "NOAA-20");

    let e = b.add_csv("broken.csv", "latitude\n1\n").unwrap_err();
    assert!(e.contains("broken.csv"), "{e}");
}

#[test]
fn a_given_record_counts_quiet_years_the_rows_do_not_show() {
    // Tiles near an area may have no row at all in a quiet year.
    let (early, _) = files();
    let mut b = Builder::new(AREA, r#"{"record": [2012, 2020]}"#).unwrap();
    b.add_csv("early.csv", &early).unwrap();
    let r: serde_json::Value = serde_json::from_str(&b.finish().unwrap()).unwrap();
    assert_eq!(r["record"]["first_year"], 2012);
    assert_eq!(r["record"]["last_year"], 2020);
    assert_eq!(r["record"]["seasons"], 9);

    for bad in [r#"{"record": [2020, 2012]}"#, r#"{"record": [1800, 2012]}"#] {
        let e = Builder::new(AREA, bad).err().unwrap();
        assert!(e.contains("record"), "{bad}: {e}");
    }
    // A row outside the stated record is a mistake in the data source.
    let mut b = Builder::new(AREA, r#"{"record": [2016, 2020]}"#).unwrap();
    b.add_csv("early.csv", &early).unwrap();
    let e = b.finish().unwrap_err();
    assert!(e.contains("outside the record"), "{e}");
}

#[test]
fn cells_for_a_map_come_after_finish() {
    let (early, late) = files();
    let mut b = Builder::new(AREA, "").unwrap();
    b.add_csv("early.csv", &early).unwrap();
    b.add_csv("late.csv", &late).unwrap();
    b.finish().unwrap();
    let v: serde_json::Value = serde_json::from_str(&b.cells().unwrap()).unwrap();
    assert_eq!(v["cell_m"], 375.0);
    let cells = v["cells"].as_array().unwrap();
    assert!(!cells.is_empty());
    let first = cells[0].as_array().unwrap();
    assert!((-2.1..=-2.0).contains(&first[0].as_f64().unwrap()));
    assert!((110.0..=110.1).contains(&first[1].as_f64().unwrap()));
    assert_eq!(first[2], 1);
}

#[test]
fn days_without_data_come_from_the_options_only() {
    // Rows cut around an area cannot show an outage, so nothing is guessed.
    let plain = report("", [0, 1]);
    assert!(plain["years"][0]["days_without_data"].is_null());
    assert!(plain["data_gaps"].is_null());
    let r = report(
        r#"{"data_gaps":[{"first":"2015-03-03","last":"2015-03-05","days":3}]}"#,
        [0, 1],
    );
    assert_eq!(r["years"][0]["days_without_data"], 0);
    assert_eq!(r["years"][1]["days_without_data"], 3);
    assert_eq!(r["data_gaps"][0]["days"], 3);
    let e = Builder::new(
        AREA,
        r#"{"data_gaps":[{"first":"2015-03-09","last":"2015-03-05"}]}"#,
    )
    .err()
    .unwrap();
    assert!(e.contains("data_gaps"), "{e}");
}
