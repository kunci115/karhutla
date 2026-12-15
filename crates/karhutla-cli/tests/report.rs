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
    let (code, message) = c.run(&["noaa.csv"], "area.geojson", "out", &[]);
    assert_eq!(code, Some(2));
    assert!(message.contains("S-NPP"), "{message}");

    let (code, message) = c.run(&["early.csv"], "area.geojson", "out", &["--periods", "0.5"]);
    assert_eq!(code, Some(2));
    assert!(message.contains("period"), "{message}");
}
