use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;
use tiff::encoder::{colortype, TiffEncoder};
use tiff::tags::Tag;

const HEADER: &str = "latitude,longitude,bright_ti4,scan,track,acq_date,acq_time,satellite,instrument,confidence,version,bright_ti5,frp,daynight,type\n";
const MONTHS: [i32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Every day one row the filter drops, to show the satellite looked. In the
/// season, five fires a day that sometimes move one cell east.
fn write_input(path: &Path) {
    let mut text = HEADER.to_string();
    let mut row = |year: i32, month: i32, day: i32, lat: f64, lon: f64, confidence: &str| {
        writeln!(
            text,
            "{lat:.3},{lon:.3},330,0.4,0.4,{year}-{month:02}-{day:02},0600,N,VIIRS,{confidence},2,290,2.0,D,0"
        )
        .unwrap();
    };
    for year in 2012..=2019 {
        for (month, &length) in (1..).zip(&MONTHS) {
            for day in 1..=length {
                row(year, month, day, -2.005, 110.005, "l");
                if (7..=11).contains(&month) {
                    for k in 0..5 {
                        let lat = -2.105 - 0.2 * f64::from(k);
                        let lon = 110.505 + 0.1 * f64::from((day * 7 + k * 3) % 20);
                        row(year, month, day, lat, lon, "n");
                        if (day + k) % 3 > 0 && day < length {
                            row(year, month, day + 1, lat, lon + 0.01, "n");
                        }
                    }
                }
            }
        }
    }
    std::fs::write(path, text).unwrap();
}

fn write_wind(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    for year in 2015..=2019 {
        for month in 7..=11 {
            for day in 1..=MONTHS[month - 1] {
                for (part, speed) in [("u", 3.0f32), ("v", -1.0)] {
                    let path = dir.join(format!("{part}_{year}.{month:02}.{day:02}.tif"));
                    let mut enc = TiffEncoder::new(std::fs::File::create(path).unwrap()).unwrap();
                    let mut img = enc.new_image::<colortype::Gray32Float>(2, 2).unwrap();
                    let tags = img.encoder();
                    tags.write_tag(Tag::ModelPixelScaleTag, &[3.0f64, 3.0, 0.0][..])
                        .unwrap();
                    tags.write_tag(
                        Tag::ModelTiepointTag,
                        &[0.0f64, 0.0, 0.0, 108.0, 0.0, 0.0][..],
                    )
                    .unwrap();
                    tags.write_tag(
                        Tag::GeoKeyDirectoryTag,
                        &[1u16, 1, 0, 1, 2048, 0, 1, 4326][..],
                    )
                    .unwrap();
                    img.write_data(&[speed; 4]).unwrap();
                }
            }
        }
    }
}

fn karhutla(args: &[&str]) -> (Option<i32>, String) {
    let run = Command::new(env!("CARGO_BIN_EXE_karhutla"))
        .args(args)
        .output()
        .unwrap();
    (
        run.status.code(),
        String::from_utf8_lossy(&run.stderr).to_string(),
    )
}

#[test]
fn backtest_then_predict() {
    let dir = std::env::temp_dir().join(format!("karhutla-spread-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    write_input(&dir.join("firms.csv"));
    write_wind(&dir.join("wind"));
    let path = |name: &str| dir.join(name).to_str().unwrap().to_string();
    let (input, wind) = (path("firms.csv"), path("wind"));

    let mut reports = Vec::new();
    for threads in ["1", "4"] {
        let out = path(threads);
        let (code, message) = karhutla(&[
            "spread",
            "backtest",
            "--input",
            &input,
            "--wind",
            &wind,
            "--out",
            &out,
            "--threads",
            threads,
            "--fit",
            "2015:2016",
            "--validation",
            "2017:2017",
            "--test",
            "2018:2019",
        ]);
        assert_eq!(code, Some(0), "{message}");
        let json = std::fs::read_to_string(dir.join(threads).join("report.json")).unwrap();
        let md = std::fs::read_to_string(dir.join(threads).join("report.md")).unwrap();
        assert!(md.contains("| wind |") && md.contains("| 2019 |"), "{md}");
        reports.push((json, md));
    }
    assert_eq!(reports[0], reports[1]);

    let report = path("1/report.json");
    let predict = |date: &str, extra: &[&str]| {
        let out = path("p");
        let mut args = vec![
            "spread", "predict", "--input", &input, "--wind", &wind, "--report", &report, "--date",
            date, "--out", &out,
        ];
        args.extend_from_slice(extra);
        karhutla(&args)
    };
    let (code, message) = predict("2019-08-10", &[]);
    assert_eq!(code, Some(0), "{message}");
    let csv = std::fs::read_to_string(dir.join("p").join("spread.csv")).unwrap();
    assert!(csv.starts_with("lat,lon,date,probability\n"), "{csv}");
    assert!(
        csv.lines().count() > 10 && csv.contains(",2019-08-11,"),
        "{csv}"
    );

    let (code, message) = predict("2017-08-10", &[]);
    assert_eq!(code, Some(2));
    assert!(message.contains("2018"), "{message}");
    let (code, message) = predict("2019-08-10", &["--keep-low-confidence"]);
    assert_eq!(code, Some(2));
    assert!(message.contains("low-confidence"), "{message}");
    // The model is for S-NPP alone.
    let mut mixed = std::fs::read_to_string(&input).unwrap();
    mixed.push_str("-2.105,110.505,330,0.4,0.4,2019-08-09,0600,N20,VIIRS,n,2,290,2.0,D,0\n");
    std::fs::write(dir.join("mixed.csv"), mixed).unwrap();
    let (code, message) = karhutla(&[
        "spread",
        "predict",
        "--input",
        &path("mixed.csv"),
        "--wind",
        &wind,
        "--report",
        &report,
        "--date",
        "2019-08-10",
        "--out",
        &path("p"),
    ]);
    assert_eq!(code, Some(2), "{message}");
    assert!(message.contains("S-NPP"), "{message}");
    std::fs::remove_file(dir.join("wind/u_2019.08.10.tif")).unwrap();
    let (code, message) = predict("2019-08-10", &[]);
    assert_eq!(code, Some(2));
    assert!(message.contains("2019-08-10"), "{message}");
    std::fs::remove_dir_all(&dir).unwrap();
}
