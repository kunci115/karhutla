use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use tiff::encoder::{colortype, TiffEncoder};
use tiff::tags::Tag;

const HEADER: &str = "latitude,longitude,bright_ti4,scan,track,acq_date,acq_time,satellite,instrument,confidence,version,bright_ti5,frp,daynight,type\n";
const FILES: [&str; 5] = [
    "elt.csv",
    "ylt.csv",
    "curves.csv",
    "report.json",
    "report.md",
];

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("loss-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Four places burn every year from 2015 to 2019, one event each.
fn fires(years: std::ops::RangeInclusive<i32>) -> String {
    let mut text = HEADER.to_string();
    for year in years {
        for k in 0..4 {
            let (lat, lon) = (-2.1 - 0.3 * f64::from(k), 110.5 + 0.2 * f64::from(k));
            let date = format!("{year}-{:02}-{:02}", 7 + k, 10 + (year - 2015));
            writeln!(
                text,
                "{lat:.4},{lon:.4},330,0.4,0.4,{date},0600,N,VIIRS,n,2,290,2.0,D,0"
            )
            .unwrap();
        }
    }
    text
}

fn exposure() -> String {
    let mut text = String::from("lat,lon,class,value\n");
    for k in 0..4 {
        let (lat, lon) = (-2.1 - 0.3 * f64::from(k), 110.5 + 0.2 * f64::from(k));
        writeln!(text, "{lat:.4},{lon:.4},peat,{}", 1000 * (k + 1)).unwrap();
        writeln!(text, "{lat:.4},{lon:.4},other,{}", 100 * (k + 1)).unwrap();
    }
    text
}

const VULNERABILITY: &str = "class,intensity,mean_ratio,cv\npeat,1.0,0.5,0.2\nother,1.0,0.2,0.1\n";

struct Case {
    dir: PathBuf,
}

impl Case {
    fn new(name: &str) -> Self {
        let dir = dir(name);
        std::fs::write(dir.join("all.csv"), fires(2015..=2019)).unwrap();
        std::fs::write(dir.join("early.csv"), fires(2015..=2017)).unwrap();
        let late = fires(2018..=2019).replace(HEADER, "");
        std::fs::write(dir.join("late.csv"), format!("{HEADER}{late}")).unwrap();
        std::fs::write(dir.join("exposure.csv"), exposure()).unwrap();
        std::fs::write(dir.join("vulnerability.csv"), VULNERABILITY).unwrap();
        Self { dir }
    }

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_string()
    }

    /// Runs `loss run` on the given input files; `extra` goes last.
    fn run(&self, inputs: &[&str], out: &str, extra: &[&str]) -> (Option<i32>, String) {
        let mut args = vec!["loss".to_string(), "run".into()];
        for i in inputs {
            args.extend(["--input".into(), self.path(i)]);
        }
        args.extend([
            "--exposure".into(),
            self.path("exposure.csv"),
            "--vulnerability".into(),
            self.path("vulnerability.csv"),
            "--out".into(),
            self.path(out),
        ]);
        // Defaults for speed, unless the test sets them itself.
        for (flag, value) in [("--years", "3000"), ("--bootstrap", "50")] {
            if !extra.contains(&flag) {
                args.extend([flag.to_string(), value.to_string()]);
            }
        }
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
fn run_writes_all_outputs_and_flags_periods_beyond_the_record() {
    let c = Case::new("outputs");
    let (code, message) = c.run(&["all.csv"], "out", &["--periods", "2,5,20"]);
    assert_eq!(code, Some(0), "{message}");
    for f in FILES {
        assert!(!c.read("out", f).is_empty(), "{f}");
    }
    let curves = c.read("out", "curves.csv");
    let rows: Vec<Vec<&str>> = curves
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .collect();
    assert_eq!(rows.len(), 3);
    // Five seasons: a period of 20 years is beyond the record, and has no interval.
    let flags: Vec<&str> = rows.iter().map(|r| r[3]).collect();
    assert_eq!(flags, ["false", "false", "true"]);
    assert!(!rows[1][4].is_empty() && rows[2][4].is_empty());
    let report: serde_json::Value = serde_json::from_str(&c.read("out", "report.json")).unwrap();
    assert_eq!(report["result"]["seasons"], 5);
    assert_eq!(report["result"]["events"], 20);
    assert!(report["result"]["aal"].as_f64().unwrap() > 0.0);
    assert!(c.read("out", "report.md").contains("Beyond the record"));
    assert_eq!(c.read("out", "ylt.csv").lines().count(), 3001);
}

#[test]
fn reports_are_identical_at_1_and_4_threads() {
    let c = Case::new("threads");
    for model in ["resample", "parametric"] {
        for threads in ["1", "4"] {
            let (code, message) = c.run(
                &["all.csv"],
                &format!("{model}-{threads}"),
                &[
                    "--model",
                    model,
                    "--threads",
                    threads,
                    "--large-per-season",
                    "2",
                ],
            );
            assert_eq!(code, Some(0), "{message}");
        }
        for f in FILES {
            assert_eq!(
                c.read(&format!("{model}-1"), f),
                c.read(&format!("{model}-4"), f),
                "{model} {f}"
            );
        }
    }
}

#[test]
fn reports_are_identical_when_the_input_order_is_reversed() {
    let c = Case::new("order");
    assert_eq!(c.run(&["early.csv", "late.csv"], "a", &[]).0, Some(0));
    assert_eq!(c.run(&["late.csv", "early.csv"], "b", &[]).0, Some(0));
    for f in FILES {
        assert_eq!(c.read("a", f), c.read("b", f), "{f}");
    }
}

#[test]
fn a_noaa20_row_is_refused() {
    let c = Case::new("noaa20");
    let mut text = std::fs::read_to_string(c.path("all.csv")).unwrap();
    text.push_str("-2.1,110.5,330,0.4,0.4,2019-07-11,0600,N20,VIIRS,n,2,290,2.0,D,0\n");
    std::fs::write(c.path("mixed.csv"), text).unwrap();
    let (code, message) = c.run(&["mixed.csv"], "out", &[]);
    assert_eq!(code, Some(2));
    assert!(message.contains("S-NPP"), "{message}");
}

#[test]
fn exposure_with_an_unknown_class_names_the_row() {
    let c = Case::new("class");
    let mut text = exposure();
    text.push_str("-2.1,110.5,water,5\n");
    std::fs::write(c.path("exposure.csv"), text).unwrap();
    let (code, message) = c.run(&["all.csv"], "out", &[]);
    assert_eq!(code, Some(2));
    assert!(
        message.contains("row 9") && message.contains("water"),
        "{message}"
    );
}

#[test]
fn no_exposure_in_the_footprints_gives_zero_loss_not_an_error() {
    let c = Case::new("zero");
    std::fs::write(
        c.path("exposure.csv"),
        "lat,lon,class,value\n-8.0,115.0,peat,1000\n",
    )
    .unwrap();
    let (code, message) = c.run(&["all.csv"], "out", &[]);
    assert_eq!(code, Some(0), "{message}");
    let report: serde_json::Value = serde_json::from_str(&c.read("out", "report.json")).unwrap();
    assert_eq!(report["result"]["aal"], 0.0);
    assert_eq!(report["result"]["events_with_loss"], 0);
    assert!(c
        .read("out", "curves.csv")
        .lines()
        .skip(1)
        .all(|l| l.starts_with(|c: char| c.is_ascii_digit())));
    assert_eq!(c.read("out", "elt.csv").lines().count(), 1);
}

fn write_peat(path: &Path) {
    let mut enc = TiffEncoder::new(std::fs::File::create(path).unwrap()).unwrap();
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
}

#[test]
fn demo_exposure_covers_only_cells_with_a_footprint() {
    let c = Case::new("demo");
    write_peat(&c.dir.join("peat.tif"));
    let run = Command::new(env!("CARGO_BIN_EXE_karhutla"))
        .args([
            "loss",
            "demo-exposure",
            "--input",
            &c.path("all.csv"),
            "--out",
            &c.path("demo"),
        ])
        .args([
            "--peat",
            &c.path("peat.tif"),
            "--value-peat",
            "100",
            "--value-other",
            "10",
        ])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let text = c.read("demo", "exposure.csv");
    let rows: Vec<Vec<&str>> = text
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .collect();
    // Four places, each a few cells: far fewer rows than cells in the raster.
    assert!((4..=40).contains(&rows.len()), "{}", rows.len());
    assert!(
        rows.iter().all(|r| r[2] == "peat" && r[3] == "1406.25"),
        "{text}"
    );
    // The file runs through `loss run`.
    std::fs::copy(c.path("demo/exposure.csv"), c.path("exposure.csv")).unwrap();
    assert_eq!(c.run(&["all.csv"], "out", &[]).0, Some(0));
}

#[test]
fn quiet_years_at_the_ends_of_the_record_count_as_seasons() {
    let c = Case::new("quiet");
    // Fires only in 2017; the files also hold low-confidence rows (dropped by
    // the filter) in 2015 and 2019, which show that those years were observed.
    let mut text = fires(2017..=2017);
    for year in [2015, 2019] {
        writeln!(
            text,
            "-9.5,100.5,330,0.4,0.4,{year}-03-01,0600,N,VIIRS,l,2,290,2.0,D,0"
        )
        .unwrap();
    }
    std::fs::write(c.path("sparse.csv"), text).unwrap();
    let (code, message) = c.run(&["sparse.csv"], "out", &[]);
    assert_eq!(code, Some(0), "{message}");
    let report: serde_json::Value = serde_json::from_str(&c.read("out", "report.json")).unwrap();
    assert_eq!(report["result"]["first_year"], 2015);
    assert_eq!(report["result"]["last_year"], 2019);
    assert_eq!(report["result"]["seasons"], 5);
}

#[test]
fn nonsense_settings_are_refused() {
    let c = Case::new("settings");
    for (extra, expected) in [
        (vec!["--years", "10"], "years"),
        (vec!["--large-per-season", "0"], "large-per-season"),
        (vec!["--periods", "0.5,10"], "period"),
        (vec!["--damage-correlation", "2"], "damage-correlation"),
    ] {
        // Later flags override the defaults of the helper.
        let (code, message) = c.run(&["all.csv"], "out", &extra);
        assert_eq!(code, Some(2), "{extra:?}");
        assert!(message.contains(expected), "{extra:?}: {message}");
    }
}

#[test]
fn without_a_bootstrap_the_interval_columns_are_empty() {
    let c = Case::new("nobootstrap");
    let (code, message) = c.run(&["all.csv"], "out", &["--bootstrap", "0"]);
    assert_eq!(code, Some(0), "{message}");
    for line in c.read("out", "curves.csv").lines().skip(1) {
        assert!(line.ends_with(",,,,"), "{line}");
    }
}

#[test]
fn the_report_says_how_much_exposure_met_the_footprints() {
    let c = Case::new("coverage");
    let (code, message) = c.run(&["all.csv"], "out", &[]);
    assert_eq!(code, Some(0), "{message}");
    let report: serde_json::Value = serde_json::from_str(&c.read("out", "report.json")).unwrap();
    assert_eq!(report["exposure"]["rows"], 8);
    assert_eq!(report["exposure"]["rows_in_footprints"], 8);
    assert!(report["exposure"]["value_in_footprints"].as_f64().unwrap() > 0.0);
    assert!(report["result"]["aal_exact"].as_f64().unwrap() > 0.0);

    // Positions that miss every footprint: a warning, not a silent zero.
    std::fs::write(
        c.path("exposure.csv"),
        "lat,lon,class,value\n-8.0,115.0,peat,1000\n",
    )
    .unwrap();
    let (code, message) = c.run(&["all.csv"], "far", &[]);
    assert_eq!(code, Some(0), "{message}");
    assert!(message.contains("no exposure row meets"), "{message}");

    // Latitude and longitude swapped.
    std::fs::write(
        c.path("exposure.csv"),
        "lat,lon,class,value\n110.5,-2.1,peat,1000\n",
    )
    .unwrap();
    let (code, message) = c.run(&["all.csv"], "swapped", &[]);
    assert_eq!(code, Some(2));
    assert!(message.contains("swapped"), "{message}");
}

#[test]
fn the_parametric_report_gives_the_fit() {
    let c = Case::new("fit");
    let (code, message) = c.run(
        &["all.csv"],
        "out",
        &["--model", "parametric", "--large-per-season", "2"],
    );
    assert_eq!(code, Some(0), "{message}");
    let report: serde_json::Value = serde_json::from_str(&c.read("out", "report.json")).unwrap();
    assert!(report["parametric"]["frequency"]["mean"].as_f64().unwrap() > 0.0);
    assert!(report["parametric"].get("tail").is_some());
    assert_eq!(report["settings"]["large_per_season"], 2);
}
