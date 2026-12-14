use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

const HEADER: &str = "latitude,longitude,bright_ti4,scan,track,acq_date,acq_time,satellite,instrument,confidence,version,bright_ti5,frp,daynight,type\n";

/// Ten cells; each burns for a run of weeks starting at a year-dependent time.
fn write_input(path: &Path) {
    let mut text = HEADER.to_string();
    for year in 2012..=2021 {
        for cell in 0..10 {
            let first = (cell * 7 + year * 11) % 30;
            for week in first..first + 8 {
                let day = week * 7;
                let (month, dom) = month_day(day);
                writeln!(
                    text,
                    "-2.05,{:.2},330,0.4,0.4,{year}-{month:02}-{dom:02},0600,N,VIIRS,n,2,290,1.0,D,0",
                    110.05 + 0.1 * f64::from(cell)
                )
                .unwrap();
            }
        }
    }
    // One dropped-by-filter row a day shows the satellite was looking.
    for year in 2012..=2021 {
        for day in 0..366 {
            let (month, dom) = month_day(day);
            if (month, dom) == (12, 31) && day > 364 && year % 4 != 0 {
                continue;
            }
            writeln!(
                text,
                "-2.05,110.05,330,0.4,0.4,{year}-{month:02}-{dom:02},0600,N,VIIRS,l,2,290,1.0,D,0"
            )
            .unwrap();
        }
    }
    std::fs::write(path, text).unwrap();
}

fn month_day(mut doy: i32) -> (i32, i32) {
    for (i, len) in [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        .into_iter()
        .enumerate()
    {
        if doy < len {
            return (i as i32 + 1, doy + 1);
        }
        doy -= len;
    }
    (12, 31)
}

/// Monthly 0.1 degree rainfall over the ten cells, drier every third year.
fn write_rain(dir: &Path) {
    use tiff::encoder::{colortype, TiffEncoder};
    use tiff::tags::Tag;
    std::fs::create_dir_all(dir).unwrap();
    for year in 2008..=2021 {
        for month in 1..=12 {
            let path = dir.join(format!("chirps_{year}.{month:02}.tif"));
            let mut enc = TiffEncoder::new(std::fs::File::create(path).unwrap()).unwrap();
            let mut img = enc.new_image::<colortype::Gray32Float>(12, 2).unwrap();
            let tags = img.encoder();
            tags.write_tag(Tag::ModelPixelScaleTag, &[0.1f64, 0.1, 0.0][..])
                .unwrap();
            tags.write_tag(
                Tag::ModelTiepointTag,
                &[0.0f64, 0.0, 0.0, 109.9, -1.9, 0.0][..],
            )
            .unwrap();
            tags.write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1u16, 1, 0, 1, 2048, 0, 1, 4326][..],
            )
            .unwrap();
            let mm = if year % 3 == 0 { 40.0 } else { 200.0 } + month as f32;
            img.write_data(&[mm; 24]).unwrap();
        }
    }
}

fn karhutla(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_karhutla"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn backtest_then_predict() {
    let dir = std::env::temp_dir().join(format!("karhutla-hazard-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("firms.csv");
    write_input(&input);
    let input = input.to_str().unwrap();
    let out = |name: &str| dir.join(name).to_str().unwrap().to_string();

    let mut reports = Vec::new();
    for threads in ["1", "4"] {
        let to = out(threads);
        let run = karhutla(&[
            "hazard",
            "backtest",
            "--input",
            input,
            "--out",
            &to,
            "--threads",
            threads,
            "--fit",
            "2015:2017",
            "--validation",
            "2018:2019",
            "--test",
            "2020:2021",
        ]);
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let json = std::fs::read_to_string(dir.join(threads).join("report.json")).unwrap();
        let md = std::fs::read_to_string(dir.join(threads).join("report.md")).unwrap();
        assert!(md.contains("2021"), "{md}");
        reports.push((json, md));
    }
    assert_eq!(reports[0], reports[1]);

    let report = dir.join("1").join("report.json");
    let to = out("predict");
    let run = karhutla(&[
        "hazard",
        "predict",
        "--input",
        input,
        "--out",
        &to,
        "--date",
        "2021-06-01",
        "--report",
        report.to_str().unwrap(),
    ]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let csv = std::fs::read_to_string(dir.join("predict").join("hazard.csv")).unwrap();
    assert!(csv.starts_with("lat,lon,week_start,probability\n"), "{csv}");
    assert_eq!(csv.lines().count(), 11);
    assert!(csv.contains(",2021-05-28,"), "{csv}");

    let bad = karhutla(&[
        "hazard",
        "backtest",
        "--input",
        input,
        "--out",
        &out("bad"),
        "--fit",
        "2017:2015",
    ]);
    assert_eq!(bad.status.code(), Some(2));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rain_adds_features_and_predict_needs_the_same_ones() {
    let dir = std::env::temp_dir().join(format!("karhutla-rain-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("firms.csv");
    write_input(&input);
    write_rain(&dir.join("rain"));
    let path = |name: &str| dir.join(name).to_str().unwrap().to_string();
    let (input, rain) = (path("firms.csv"), path("rain"));
    let run = karhutla(&[
        "hazard",
        "backtest",
        "--input",
        &input,
        "--rain",
        &rain,
        "--out",
        &path("bt"),
        "--fit",
        "2015:2017",
        "--validation",
        "2018:2019",
        "--test",
        "2020:2021",
    ]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let json = std::fs::read_to_string(dir.join("bt").join("report.json")).unwrap();
    assert!(json.contains("rain_anomaly_3m"), "{json}");
    assert!(
        json.contains("chirps_2008.01.tif"),
        "inputs are hashed: {json}"
    );

    let report = path("bt/report.json");
    let without = karhutla(&[
        "hazard",
        "predict",
        "--input",
        &input,
        "--out",
        &path("p"),
        "--date",
        "2021-06-01",
        "--report",
        &report,
    ]);
    assert_eq!(without.status.code(), Some(2));
    let message = String::from_utf8_lossy(&without.stderr).to_string();
    assert!(message.contains("rain_anomaly_1m"), "{message}");
    let with = karhutla(&[
        "hazard",
        "predict",
        "--input",
        &input,
        "--out",
        &path("p"),
        "--date",
        "2021-06-01",
        "--report",
        &report,
        "--rain",
        &rain,
    ]);
    assert!(
        with.status.success(),
        "{}",
        String::from_utf8_lossy(&with.stderr)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn weather_directories_add_their_own_features() {
    let dir = std::env::temp_dir().join(format!("karhutla-weather-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    write_input(&dir.join("firms.csv"));
    write_rain(&dir.join("monthly"));
    let path = |name: &str| dir.join(name).to_str().unwrap().to_string();
    let run = karhutla(&[
        "hazard",
        "backtest",
        "--input",
        &path("firms.csv"),
        "--out",
        &path("bt"),
        "--vpd",
        &path("monthly"),
        "--wind",
        &path("monthly"),
        "--fit",
        "2015:2017",
        "--validation",
        "2018:2019",
        "--test",
        "2020:2021",
    ]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let json = std::fs::read_to_string(dir.join("bt").join("report.json")).unwrap();
    for name in ["vpd_anomaly_1m", "wind_mean_1m"] {
        assert!(json.contains(name), "{name}: {json}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn predict_refuses_inputs_that_differ_from_the_backtest() {
    let dir = std::env::temp_dir().join(format!("karhutla-differ-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    write_input(&dir.join("firms.csv"));
    write_rain(&dir.join("rain"));
    let path = |name: &str| dir.join(name).to_str().unwrap().to_string();
    let (input, rain, report) = (path("firms.csv"), path("rain"), path("bt/report.json"));
    let run = karhutla(&[
        "hazard",
        "backtest",
        "--input",
        &input,
        "--rain",
        &rain,
        "--out",
        &path("bt"),
        "--fit",
        "2015:2017",
        "--validation",
        "2018:2019",
        "--test",
        "2020:2021",
    ]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let predict = |input: &str, extra: &[&str]| {
        let out = path("p");
        let mut args = vec![
            "hazard",
            "predict",
            "--input",
            input,
            "--out",
            &out,
            "--date",
            "2021-06-01",
            "--report",
            &report,
            "--rain",
            &rain,
        ];
        args.extend_from_slice(extra);
        let run = karhutla(&args);
        (
            run.status.code(),
            String::from_utf8_lossy(&run.stderr).to_string(),
        )
    };
    let (code, message) = predict(&input, &[]);
    assert_eq!(code, Some(0), "{message}");

    let (code, message) = predict(&input, &["--keep-low-confidence"]);
    assert_eq!(code, Some(2));
    assert!(message.contains("low-confidence"), "{message}");

    let text = std::fs::read_to_string(dir.join("firms.csv")).unwrap();
    let short: Vec<&str> = text
        .lines()
        .enumerate()
        .filter(|(i, l)| *i == 0 || !(l.contains(",2012-") || l.contains(",2013-")))
        .map(|(_, l)| l)
        .collect();
    std::fs::write(dir.join("short.csv"), short.join("\n") + "\n").unwrap();
    let (code, message) = predict(&path("short.csv"), &[]);
    assert_eq!(code, Some(2));
    assert!(message.contains("2012"), "{message}");

    // The model is for S-NPP alone.
    let mixed =
        format!("{text}-2.05,110.05,330,0.4,0.4,2021-05-20,0600,N20,VIIRS,n,2,290,1.0,D,0\n");
    std::fs::write(dir.join("mixed.csv"), mixed).unwrap();
    let (code, message) = predict(&path("mixed.csv"), &[]);
    assert_eq!(code, Some(2), "{message}");
    assert!(message.contains("S-NPP"), "{message}");

    // A monthly file with the same name but other content is another source.
    std::fs::copy(
        dir.join("rain/chirps_2008.02.tif"),
        dir.join("rain/chirps_2008.01.tif"),
    )
    .unwrap();
    let (code, message) = predict(&input, &[]);
    assert_eq!(code, Some(2));
    assert!(message.contains("chirps_2008.01.tif"), "{message}");
    std::fs::remove_dir_all(&dir).unwrap();
}
