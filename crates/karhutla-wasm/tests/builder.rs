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

/// A GeoTIFF in memory: `size` by `size` pixels of 0.01 degree with the top-left
/// corner at (`lon`, `lat`); `epsg` is the coordinate system key; `value(row, col)`
/// gives each pixel.
fn tiff_bytes(lon: f64, lat: f64, size: u32, epsg: u16, value: &dyn Fn(u32, u32) -> u8) -> Vec<u8> {
    use tiff::encoder::{colortype, TiffEncoder};
    use tiff::tags::Tag;
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut enc = TiffEncoder::new(&mut out).unwrap();
        let mut img = enc.new_image::<colortype::Gray8>(size, size).unwrap();
        let tags = img.encoder();
        tags.write_tag(Tag::ModelPixelScaleTag, &[0.01f64, 0.01, 0.0][..])
            .unwrap();
        tags.write_tag(
            Tag::ModelTiepointTag,
            &[0.0f64, 0.0, 0.0, lon, lat, 0.0][..],
        )
        .unwrap();
        tags.write_tag(
            Tag::GeoKeyDirectoryTag,
            &[1u16, 1, 0, 1, 2048, 0, 1, epsg][..],
        )
        .unwrap();
        let data: Vec<u8> = (0..size * size)
            .map(|i| value(i / size, i % size))
            .collect();
        img.write_data(&data).unwrap();
    }
    out.into_inner()
}

#[test]
fn a_burned_map_adds_burned_hectares_and_says_what_it_read() {
    let (early, late) = files();
    let mut b = Builder::new(AREA, "").unwrap();
    b.add_csv("early.csv", &early).unwrap();
    b.add_csv("late.csv", &late).unwrap();
    // Blok A is rows 10 to 19 and columns 0 to 9 of this map: all burned there,
    // plus one pixel of the code 2 outside the block.
    let map = tiff_bytes(110.0, -1.9, 20, 4326, &|r, c| {
        if r >= 10 && c < 10 {
            1
        } else if r == 0 && c == 0 {
            2
        } else {
            0
        }
    });
    let check: serde_json::Value =
        serde_json::from_str(&b.add_burned_map("burned_2015.tif", 2015, &map).unwrap()).unwrap();
    assert_eq!(check["year"], 2015);
    assert_eq!(check["pixels_in_place"], 100);
    assert_eq!(check["burned_pixels"], 100);
    let r: serde_json::Value = serde_json::from_str(&b.finish().unwrap()).unwrap();
    let area = r["area"]["area_ha"].as_f64().unwrap();
    let year = |y: i64| {
        r["years"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["year"] == y)
            .unwrap()
            .clone()
    };
    assert!((year(2015)["burned_ha"].as_f64().unwrap() / area - 1.0).abs() < 0.03);
    assert!(year(2016).get("burned_ha").is_none());
    assert!(r["burned"]["footprint_to_burned"].as_f64().unwrap() > 0.0);
    assert_eq!(r["burned"]["years_with_map"], serde_json::json!([2015]));

    // A code other than 0 and 1 inside the place is counted, so the page can warn.
    let odd = tiff_bytes(110.0, -1.9, 20, 4326, &|r, c| {
        u8::from(r >= 10 && c < 10) * 3
    });
    let check: serde_json::Value = serde_json::from_str(
        &Builder::new(AREA, "")
            .unwrap()
            .add_burned_map("odd.tif", 2015, &odd)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(check["burned_pixels"], 0);
    assert_eq!(check["other_values"], 100);
}

#[test]
fn a_burned_map_that_cannot_be_used_says_why() {
    let mut b = Builder::new(AREA, "").unwrap();
    // Far from the place.
    let far = tiff_bytes(120.0, 5.0, 20, 4326, &|_, _| 1);
    let e = b.add_burned_map("far.tif", 2015, &far).unwrap_err();
    assert!(e.contains("far.tif") && e.contains("does not cover"), "{e}");
    // Not in latitude and longitude.
    let utm = tiff_bytes(110.0, -1.9, 20, 3857, &|_, _| 1);
    let e = b.add_burned_map("utm.tif", 2015, &utm).unwrap_err();
    assert!(e.contains("EPSG:4326") && e.contains("gdalwarp"), "{e}");
    // Not a GeoTIFF at all.
    let e = b.add_burned_map("notes.txt", 2015, b"hello").unwrap_err();
    assert!(e.contains("notes.txt"), "{e}");
    // A year that makes no sense.
    let ok = tiff_bytes(110.0, -1.9, 20, 4326, &|_, _| 1);
    let e = b.add_burned_map("a.tif", 1500, &ok).unwrap_err();
    assert!(e.contains("year"), "{e}");
}
