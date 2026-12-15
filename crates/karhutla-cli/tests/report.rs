use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Command;

const HEADER: &str = "latitude,longitude,bright_ti4,scan,track,acq_date,acq_time,satellite,instrument,confidence,version,bright_ti5,frp,daynight,type\n";
const AREA: &str = r#"{"type":"Feature","properties":{"name":"Blok A"},"geometry":
{"type":"Polygon","coordinates":[[[110.0,-2.1],[110.1,-2.1],[110.1,-2.0],[110.0,-2.0],[110.0,-2.1]]]}}"#;

fn row(lat: f64, lon: f64, date: &str, satellite: &str, confidence: &str) -> String {
    format!(
        "{lat:.4},{lon:.4},330,0.4,0.4,{date},0600,{satellite},VIIRS,{confidence},2,290,2.0,D,0\n"
    )
}

struct Case {
    dir: PathBuf,
}

impl Case {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("report-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Inside the area in 2015 and 2017, outside in 2016. A low-confidence
        // row (dropped) shows that 2014 and 2018 were observed.
        let mut early = HEADER.to_string();
        early += &row(-9.5, 100.5, "2014-03-01", "N", "l");
        early += &row(-2.05, 110.05, "2015-09-01", "N", "n");
        early += &row(-2.052, 110.052, "2015-09-02", "N", "n");
        early += &row(-3.5, 112.0, "2016-09-01", "N", "n");
        let mut late = HEADER.to_string();
        late += &row(-2.02, 110.02, "2017-08-10", "N", "n");
        late += &row(-9.5, 100.5, "2018-03-01", "N", "l");
        std::fs::write(dir.join("early.csv"), early).unwrap();
        std::fs::write(dir.join("late.csv"), late).unwrap();
        std::fs::write(dir.join("area.geojson"), AREA).unwrap();
        Self { dir }
    }

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_string()
    }

    fn run(&self, inputs: &[&str], area: &str, out: &str, extra: &[&str]) -> (Option<i32>, String) {
        let mut args = vec!["report".to_string()];
        for i in inputs {
            args.extend(["--input".into(), self.path(i)]);
        }
        args.extend([
            "--area".into(),
            self.path(area),
            "--out".into(),
            self.path(out),
        ]);
        args.extend(extra.iter().map(ToString::to_string));
        let run = Command::new(env!("CARGO_BIN_EXE_karhutla"))
            .args(&args)
            .output()
            .unwrap();
        (
            run.status.code(),
            String::from_utf8_lossy(&run.stderr).to_string(),
        )
    }

    fn read(&self, out: &str, file: &str) -> String {
        std::fs::read_to_string(self.dir.join(out).join(file)).unwrap()
    }
}

#[test]
fn writes_the_report_for_the_area() {
    let c = Case::new("basic");
    let (code, message) = c.run(&["early.csv", "late.csv"], "area.geojson", "out", &[]);
    assert_eq!(code, Some(0), "{message}");
    let r: serde_json::Value = serde_json::from_str(&c.read("out", "report.json")).unwrap();
    assert_eq!(r["schema"], "karhutla.area-report/1");
    assert_eq!(r["area"]["name"], "Blok A");
    assert_eq!(r["record"]["first_year"], 2014);
    assert_eq!(r["record"]["seasons"], 5);
    let detections: Vec<_> = r["years"]
        .as_array()
        .unwrap()
        .iter()
        .map(|y| y["detections"].as_u64().unwrap())
        .collect();
    assert_eq!(detections, [0, 2, 0, 1, 0]);
    assert_eq!(r["summary"]["years_with_fire"], 2);
    assert_eq!(r["run"]["inputs"].as_array().unwrap().len(), 3);
    assert_eq!(r["run"]["linker"]["radius_m"], 1000.0);
    assert!(c.read("out", "report.md").contains("Blok A"));
}

#[test]
fn the_report_does_not_depend_on_file_order_or_threads() {
    let c = Case::new("order");
    assert_eq!(
        c.run(&["early.csv", "late.csv"], "area.geojson", "a", &[])
            .0,
        Some(0)
    );
    assert_eq!(
        c.run(
            &["late.csv", "early.csv"],
            "area.geojson",
            "b",
            &["--threads", "1"]
        )
        .0,
        Some(0)
    );
    for file in ["report.json", "report.md"] {
        assert_eq!(c.read("a", file), c.read("b", file), "{file}");
    }
}

#[test]
fn refuses_bad_input() {
    let c = Case::new("bad");
    std::fs::write(
        c.dir.join("point.geojson"),
        r#"{"type":"Point","coordinates":[110.0,-2.0]}"#,
    )
    .unwrap();
    let (code, message) = c.run(&["early.csv"], "point.geojson", "out", &[]);
    assert_eq!(code, Some(2));
    assert!(
        message.contains("point.geojson") && message.contains("Polygon"),
        "{message}"
    );

    let (code, message) = c.run(&["early.csv"], "missing.geojson", "out", &[]);
    assert_eq!(code, Some(2));
    assert!(message.contains("missing.geojson"), "{message}");

    let mut other = HEADER.to_string();
    writeln!(
        other,
        "{}",
        row(-2.05, 110.05, "2015-09-01", "N20", "n").trim_end()
    )
    .unwrap();
    std::fs::write(c.dir.join("noaa.csv"), other).unwrap();
    // One satellite on its own is a record of its own, named in the report.
    let (code, message) = c.run(&["noaa.csv"], "area.geojson", "noaa-out", &[]);
    assert_eq!(code, Some(0), "{message}");
    let report: serde_json::Value =
        serde_json::from_str(&c.read("noaa-out", "report.json")).unwrap();
    assert_eq!(report["satellite"], "NOAA-20");
    assert_eq!(report["run"]["satellite"], "NOAA-20");
    assert!(report["caveats"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x.as_str().unwrap().contains("NOAA-20 alone")));
    let (code, _) = c.run(&["early.csv"], "area.geojson", "snpp-out", &[]);
    assert_eq!(code, Some(0));
    let report: serde_json::Value =
        serde_json::from_str(&c.read("snpp-out", "report.json")).unwrap();
    assert_eq!(report["satellite"], "S-NPP");
    assert!(!report["caveats"].to_string().contains("alone"));
    // Two satellites in one run are refused: their counts cannot be added.
    let (code, message) = c.run(&["early.csv", "noaa.csv"], "area.geojson", "mix-out", &[]);
    assert_eq!(code, Some(2));
    assert!(
        message.contains("one satellite") && message.contains("N20"),
        "{message}"
    );

    let (code, message) = c.run(&["early.csv"], "area.geojson", "out", &["--periods", "0.5"]);
    assert_eq!(code, Some(2));
    assert!(message.contains("period"), "{message}");
}

#[test]
fn input_takes_several_files_or_a_directory() {
    let c = Case::new("inputs");
    std::fs::create_dir_all(c.dir.join("firms")).unwrap();
    for f in ["early.csv", "late.csv"] {
        std::fs::copy(c.dir.join(f), c.dir.join("firms").join(f)).unwrap();
    }
    std::fs::write(c.dir.join("firms").join("notes.txt"), "not a csv").unwrap();
    assert_eq!(
        c.run(&["early.csv", "late.csv"], "area.geojson", "a", &[])
            .0,
        Some(0)
    );
    // One --input with two values, and one --input with a directory.
    let run = |args: &[String]| {
        Command::new(env!("CARGO_BIN_EXE_karhutla"))
            .args(args)
            .output()
            .unwrap()
    };
    let base = |out: &str| {
        vec![
            "report".to_string(),
            "--area".into(),
            c.path("area.geojson"),
            "--out".into(),
            c.path(out),
        ]
    };
    let mut two = base("b");
    two.extend(["--input".into(), c.path("late.csv"), c.path("early.csv")]);
    assert!(run(&two).status.success());
    let mut dir = base("c");
    dir.extend(["--input".into(), c.path("firms")]);
    let out = run(&dir);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for other in ["b", "c"] {
        assert_eq!(
            c.read("a", "report.json"),
            c.read(other, "report.json"),
            "{other}"
        );
    }
    // A directory without CSV files is an error that names it.
    std::fs::create_dir_all(c.dir.join("empty")).unwrap();
    let mut none = base("d");
    none.extend(["--input".into(), c.path("empty")]);
    let out = run(&none);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("empty"));
}

#[test]
fn the_report_lists_days_without_data_and_cells_for_a_map() {
    let c = Case::new("gaps");
    let (code, message) = c.run(&["early.csv", "late.csv"], "area.geojson", "out", &[]);
    assert_eq!(code, Some(0), "{message}");
    let r: serde_json::Value = serde_json::from_str(&c.read("out", "report.json")).unwrap();
    // 2015 has rows on two days only.
    assert_eq!(r["years"][1]["days_without_data"], 363);
    assert_eq!(r["data_gaps"][0]["first"], "2014-01-01");
    let cells = c.read("out", "cells.csv");
    let mut lines = cells.lines();
    assert_eq!(lines.next(), Some("lat,lon,years"));
    let first: Vec<&str> = lines.next().unwrap().split(',').collect();
    assert_eq!(first.len(), 3);
    assert_eq!(first[2], "1");

    // Land cover is not used by this command, so naming one is an error.
    let (code, message) = c.run(
        &["early.csv"],
        "area.geojson",
        "x",
        &["--landcover", "p.tif"],
    );
    assert_eq!(code, Some(2));
    assert!(message.contains("--landcover"), "{message}");
}

#[test]
fn a_report_per_feature_links_events_once() {
    let c = Case::new("features");
    std::fs::write(
        c.dir.join("two.geojson"),
        format!(
            r#"{{"type":"FeatureCollection","features":[{AREA},
            {{"type":"Feature","properties":{{"name":"Blok, \"B\""}},"geometry":{{"type":"Polygon","coordinates":[[[111.95,-3.55],[112.05,-3.55],[112.05,-3.45],[111.95,-3.45],[111.95,-3.55]]]}}}},
            {{"type":"Feature","properties":{{}},"geometry":{{"type":"Polygon","coordinates":[[[110.0501,-2.0501],[110.0502,-2.0501],[110.0502,-2.0500],[110.0501,-2.0500],[110.0501,-2.0501]]]}}}}]}}"#
        ),
    )
    .unwrap();
    let (code, message) = c.run(
        &["early.csv", "late.csv"],
        "two.geojson",
        "out",
        &["--per-feature"],
    );
    assert_eq!(code, Some(0), "{message}");
    let lines: Vec<serde_json::Value> = c
        .read("out", "reports.jsonl")
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["feature"], 0);
    assert_eq!(lines[0]["report"]["area"]["name"], "Blok A");
    assert_eq!(lines[0]["report"]["summary"]["years_with_fire"], 2);
    assert_eq!(lines[1]["report"]["summary"]["worst_year"], 2016);
    // The third is smaller than a cell: an error for that feature, not for the run.
    assert!(lines[2]["error"].as_str().unwrap().contains("smaller"));
    assert!(lines[2]["report"].is_null());
    let csv = c.read("out", "summary.csv");
    let rows: Vec<&str> = csv.lines().collect();
    assert_eq!(rows[0], "feature,name,area_ha,seasons,years_with_fire,mean_annual_footprint_ha,worst_year,worst_year_footprint_ha,error,peat_area_share,peat_footprint_share");
    assert!(rows[1].starts_with("0,Blok A,"));
    assert!(rows[2].starts_with("1,\"Blok, \"\"B\"\"\","), "{}", rows[2]);
    assert!(rows[3].starts_with("2,,") && rows[3].contains("smaller"));
    // The single report of the same collection still merges the features.
    assert_eq!(
        c.run(&["early.csv", "late.csv"], "two.geojson", "one", &[])
            .0,
        Some(0)
    );
    let one: serde_json::Value = serde_json::from_str(&c.read("one", "report.json")).unwrap();
    assert_eq!(one["summary"]["years_with_fire"], 3);
}

#[test]
fn a_peat_map_adds_the_peat_shares() {
    use tiff::encoder::{colortype, TiffEncoder};
    use tiff::tags::Tag;
    let c = Case::new("peat");
    // One pixel of 10 degrees from (110, 0): peat over the whole area.
    let tif = c.dir.join("peat.tif");
    let mut enc = TiffEncoder::new(std::fs::File::create(&tif).unwrap()).unwrap();
    let mut img = enc.new_image::<colortype::Gray8>(1, 1).unwrap();
    let tags = img.encoder();
    tags.write_tag(Tag::ModelPixelScaleTag, &[10.0f64, 10.0, 0.0][..])
        .unwrap();
    tags.write_tag(
        Tag::ModelTiepointTag,
        &[0.0f64, 0.0, 0.0, 110.0, 0.0, 0.0][..],
    )
    .unwrap();
    tags.write_tag(
        Tag::GeoKeyDirectoryTag,
        &[1u16, 1, 0, 1, 2048, 0, 1, 4326][..],
    )
    .unwrap();
    img.write_data(&[1u8]).unwrap();
    let (code, message) = c.run(
        &["early.csv", "late.csv"],
        "area.geojson",
        "out",
        &["--peat", tif.to_str().unwrap()],
    );
    assert_eq!(code, Some(0), "{message}");
    let r: serde_json::Value = serde_json::from_str(&c.read("out", "report.json")).unwrap();
    assert_eq!(r["peat"]["area_share"], 1.0);
    assert_eq!(r["peat"]["footprint_share"], 1.0);
    assert_eq!(r["peat"]["coverage"], 1.0);
    assert!(r["run"]["inputs"].to_string().contains("peat.tif"));
    assert!(c.read("out", "report.md").contains("peat"));

    // Without a map the field is null, not zero.
    let (code, _) = c.run(&["early.csv"], "area.geojson", "plain", &[]);
    assert_eq!(code, Some(0));
    let r: serde_json::Value = serde_json::from_str(&c.read("plain", "report.json")).unwrap();
    assert!(r["peat"].is_null());
}

#[test]
fn since_adds_the_years_with_fire_after_a_cut_off_year() {
    let c = Case::new("since");
    std::fs::write(
        c.dir.join("two.geojson"),
        format!(
            r#"{{"type":"FeatureCollection","features":[{AREA},
            {{"type":"Feature","properties":{{"name":"B"}},"geometry":{{"type":"Polygon","coordinates":[[[111.95,-3.55],[112.05,-3.55],[112.05,-3.45],[111.95,-3.45],[111.95,-3.55]]]}}}}]}}"#
        ),
    )
    .unwrap();
    let (code, message) = c.run(
        &["early.csv", "late.csv"],
        "two.geojson",
        "out",
        &["--per-feature", "--since", "2017"],
    );
    assert_eq!(code, Some(0), "{message}");
    let csv = c.read("out", "summary.csv");
    let rows: Vec<&str> = csv.lines().collect();
    assert!(
        rows[0]
            .ends_with(",peat_footprint_share,years_with_fire_since_2017,footprint_ha_since_2017"),
        "{}",
        rows[0]
    );
    let cell = |row: &str, i: usize| row.split(',').nth(i).unwrap().to_string();
    let n = rows[0].split(',').count();
    // Blok A burned in 2015 and 2017: one year since 2017. Blok B only in 2016: none.
    assert_eq!(cell(rows[1], n - 2), "1", "{}", rows[1]);
    assert!(cell(rows[1], n - 1).parse::<f64>().unwrap() > 0.0);
    assert_eq!(cell(rows[2], n - 2), "0", "{}", rows[2]);
    assert_eq!(cell(rows[2], n - 1).parse::<f64>().unwrap(), 0.0);
    // Without the flag the columns are not there.
    let (code, _) = c.run(
        &["early.csv", "late.csv"],
        "two.geojson",
        "plain",
        &["--per-feature"],
    );
    assert_eq!(code, Some(0));
    assert!(!c.read("plain", "summary.csv").contains("since"));
}

/// A 20 by 20 GeoTIFF of 0.01 degree pixels with its top-left corner at
/// 110.0 E, 1.9 S: `rows_on` rows from `first_row` are 1, the rest 0.
fn burned_tif(path: &std::path::Path, first_row: usize, rows_on: usize) {
    use tiff::encoder::{colortype, TiffEncoder};
    use tiff::tags::Tag;
    let mut enc = TiffEncoder::new(std::fs::File::create(path).unwrap()).unwrap();
    let mut img = enc.new_image::<colortype::Gray8>(20, 20).unwrap();
    let tags = img.encoder();
    tags.write_tag(Tag::ModelPixelScaleTag, &[0.01f64, 0.01, 0.0][..])
        .unwrap();
    tags.write_tag(
        Tag::ModelTiepointTag,
        &[0.0f64, 0.0, 0.0, 110.0, -1.9, 0.0][..],
    )
    .unwrap();
    tags.write_tag(
        Tag::GeoKeyDirectoryTag,
        &[1u16, 1, 0, 1, 2048, 0, 1, 4326][..],
    )
    .unwrap();
    let data: Vec<u8> = (0..400)
        .map(|i| u8::from((first_row..first_row + rows_on).contains(&(i / 20))))
        .collect();
    img.write_data(&data).unwrap();
}

#[test]
fn burned_maps_add_burned_hectares_by_year_and_the_ratio() {
    let c = Case::new("burned");
    // Blok A is the 10 by 10 pixels at rows 10 to 19, columns 0 to 9.
    burned_tif(&c.dir.join("y2015.tif"), 10, 10); // all of the block
    burned_tif(&c.dir.join("y2017a.tif"), 0, 0); // nothing
    burned_tif(&c.dir.join("y2017b.tif"), 10, 5); // half of the block
    let p = |n: &str| format!("{}={}", &n[1..5], c.dir.join(n).to_str().unwrap());
    let (code, message) = c.run(
        &["early.csv", "late.csv"],
        "area.geojson",
        "out",
        &[
            "--burned",
            &p("y2015.tif"),
            "--burned",
            &p("y2017a.tif"),
            "--burned",
            &p("y2017b.tif"),
        ],
    );
    assert_eq!(code, Some(0), "{message}");
    let r: serde_json::Value = serde_json::from_str(&c.read("out", "report.json")).unwrap();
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
    let b15 = year(2015)["burned_ha"].as_f64().unwrap();
    let b17 = year(2017)["burned_ha"].as_f64().unwrap();
    assert!((b15 / area - 1.0).abs() < 0.03, "{b15} of {area}");
    // Two maps of one year are united: the burned pixels are not counted twice.
    assert!((b17 / area - 0.5).abs() < 0.03, "{b17} of {area}");
    assert!(year(2016).get("burned_ha").is_none(), "no map for 2016");
    let ratio = r["burned"]["footprint_to_burned"].as_f64().unwrap();
    assert!(ratio > 0.0);
    assert_eq!(
        r["burned"]["years_with_map"],
        serde_json::json!([2015, 2017])
    );
    assert!(r["run"]["inputs"].to_string().contains("y2015.tif"));
    assert!(c.read("out", "report.md").contains("burned area"));

    // Without maps there is nothing new in the report.
    let (code, _) = c.run(&["early.csv"], "area.geojson", "plain", &[]);
    assert_eq!(code, Some(0));
    let plain: serde_json::Value = serde_json::from_str(&c.read("plain", "report.json")).unwrap();
    assert!(plain["burned"].is_null());
    assert!(plain["years"][0].get("burned_ha").is_none());

    // A flag that is not YEAR=PATH is refused with the way to write it.
    let (code, message) = c.run(
        &["early.csv"],
        "area.geojson",
        "bad",
        &["--burned", "oops.tif"],
    );
    assert_eq!(code, Some(2));
    assert!(message.contains("YEAR=PATH"), "{message}");
}
