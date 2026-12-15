use std::io::Read as _;
use std::path::PathBuf;
use std::process::Command;

const HEADER: &str = "latitude,longitude,bright_ti4,scan,track,acq_date,acq_time,satellite,instrument,confidence,version,bright_ti5,frp,daynight,type\n";

fn row(lat: f64, lon: f64, date: &str, satellite: &str, confidence: &str) -> String {
    format!("{lat},{lon},330,0.41,0.37,{date},0607,{satellite},VIIRS,{confidence},2,290,2.35,D,0\n")
}

struct Case {
    dir: PathBuf,
}

impl Case {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("tiles-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let early = format!(
            "{HEADER}{}{}{}",
            row(-2.05123, 110.05456, "2015-09-01", "N", "n"),
            row(-2.95, 110.99, "2015-09-02", "N", "l"),
            row(0.5, 101.25, "2016-03-04", "N", "h"),
        );
        let late = format!("{HEADER}{}", row(-2.5, 110.5, "2018-08-10", "N", "n"));
        std::fs::write(dir.join("early.csv"), early).unwrap();
        std::fs::write(dir.join("late.csv"), late).unwrap();
        Self { dir }
    }

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_string()
    }

    fn run(&self, inputs: &[&str], out: &str) -> (Option<i32>, String) {
        let mut args = vec!["tiles".to_string()];
        for i in inputs {
            args.extend(["--input".into(), self.path(i)]);
        }
        args.extend(["--out".into(), self.path(out)]);
        let run = Command::new(env!("CARGO_BIN_EXE_karhutla"))
            .args(&args)
            .output()
            .unwrap();
        (
            run.status.code(),
            String::from_utf8_lossy(&run.stderr).to_string(),
        )
    }

    fn tile(&self, out: &str, name: &str) -> String {
        let bytes = std::fs::read(
            self.dir
                .join(out)
                .join("tiles")
                .join(format!("{name}.csv.gz")),
        )
        .unwrap();
        let mut text = String::new();
        flate2::read::GzDecoder::new(&bytes[..])
            .read_to_string(&mut text)
            .unwrap();
        text
    }
}

#[test]
fn writes_one_degree_tiles_and_an_index() {
    let c = Case::new("basic");
    let (code, message) = c.run(&["early.csv", "late.csv"], "out");
    assert_eq!(code, Some(0), "{message}");
    let index: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(c.dir.join("out/index.json")).unwrap())
            .unwrap();
    assert_eq!(index["schema"], "karhutla.tiles/1");
    assert_eq!(index["first_year"], 2015);
    assert_eq!(index["last_year"], 2018);
    assert_eq!(index["rows"], 4);
    assert_eq!(index["tile_deg"], 1);
    // Days with no row in any file, for the reports made from the tiles.
    let gaps = index["data_gaps"].as_array().unwrap();
    assert_eq!(gaps[0]["first"], "2015-01-01");
    assert!(gaps.iter().all(|g| g["days"].as_u64().unwrap() >= 1));
    // Tiles are named by their south-west corner.
    let names: Vec<_> = index["tiles"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    assert_eq!(names, ["N00_E101", "S03_E110"]);
    assert_eq!(index["tiles"]["S03_E110"]["rows"], 3);

    // A tile is a FIRMS CSV the readers accept, with every row of its square.
    let text = c.tile("out", "S03_E110");
    let rows = karhutla_io::read_firms_from(text.as_bytes(), "tile").unwrap();
    assert_eq!(rows.len(), 3);
    let first = &rows[0];
    assert_eq!((first.lat, first.lon), (-2.05123, 110.05456));
    assert_eq!(
        (first.scan_km, first.track_km, first.frp_mw),
        (0.41, 0.37, 2.35)
    );
    assert_eq!(first.time.to_iso(), "2015-09-01T06:07Z");
    assert_eq!(first.kind, Some(0));
    // Low-confidence rows are kept: the reader of the tile decides.
    assert_eq!(rows[1].confidence, karhutla_core::Confidence::Low);
}

#[test]
fn tiles_do_not_depend_on_the_order_of_the_files() {
    let c = Case::new("order");
    assert_eq!(c.run(&["early.csv", "late.csv"], "a").0, Some(0));
    assert_eq!(c.run(&["late.csv", "early.csv"], "b").0, Some(0));
    for file in [
        "index.json",
        "tiles/S03_E110.csv.gz",
        "tiles/N00_E101.csv.gz",
    ] {
        assert_eq!(
            std::fs::read(c.dir.join("a").join(file)).unwrap(),
            std::fs::read(c.dir.join("b").join(file)).unwrap(),
            "{file}"
        );
    }
}

#[test]
fn another_satellite_is_refused() {
    let c = Case::new("noaa");
    std::fs::write(
        c.dir.join("noaa.csv"),
        format!("{HEADER}{}", row(-2.0, 110.0, "2015-09-01", "N20", "n")),
    )
    .unwrap();
    let (code, message) = c.run(&["noaa.csv"], "out");
    assert_eq!(code, Some(2));
    assert!(message.contains("S-NPP"), "{message}");
}
