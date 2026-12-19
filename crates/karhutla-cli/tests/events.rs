use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HEADER: &str =
    "latitude,longitude,scan,track,acq_date,acq_time,satellite,confidence,frp,daynight,type";
const FILES: [&str; 5] = [
    "events.csv",
    "detections.csv",
    "events.geojson",
    "footprints.geojson",
    "manifest.json",
];

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn rows() -> Vec<String> {
    (0..400)
        .map(|i| {
            format!(
                "-2.{:05},113.{:05},0.39,0.36,2019-09-{:02},0612,N,n,{}.5,D,0",
                (i * 7919) % 20000,
                (i * 104_729) % 20000,
                1 + i % 28,
                i % 9
            )
        })
        .collect()
}

fn write_input(folder: &Path, rows: &[String]) -> PathBuf {
    let path = folder.join("in.csv");
    let mut text = format!("{HEADER}\n");
    for r in rows {
        text.push_str(r);
        text.push('\n');
    }
    std::fs::write(&path, text).unwrap();
    path
}

fn events(input: &Path, out: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_karhutla"))
        .arg("events")
        .arg("--input")
        .arg(input)
        .arg("--out")
        .arg(out)
        .args(extra)
        .output()
        .unwrap()
}

fn read(out: &Path, file: &str) -> String {
    std::fs::read_to_string(out.join(file)).unwrap()
}

#[test]
fn same_bytes_across_threads_and_row_order() {
    let d = dir("determinism");
    let input = write_input(&d, &rows());
    let shuffled_dir = d.join("shuffled");
    std::fs::create_dir_all(&shuffled_dir).unwrap();
    let mut reversed = rows();
    reversed.reverse();
    let shuffled = write_input(&shuffled_dir, &reversed);

    for (input, out, threads) in [
        (&input, "a", "1"),
        (&input, "b", "8"),
        (&shuffled, "c", "8"),
    ] {
        let o = events(input, &d.join(out), &["--threads", threads]);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }
    for f in FILES {
        assert_eq!(read(&d.join("a"), f), read(&d.join("b"), f), "{f}");
    }
    for f in &FILES[..4] {
        assert_eq!(read(&d.join("a"), f), read(&d.join("c"), f), "{f}");
    }
    let manifest = |out: &str| {
        let mut m: serde_json::Value =
            serde_json::from_str(&read(&d.join(out), "manifest.json")).unwrap();
        m["inputs"][0].as_object_mut().unwrap().remove("sha256");
        m
    };
    assert_eq!(manifest("a"), manifest("c"));
    assert!(!read(&d.join("a"), "manifest.json").contains(d.to_str().unwrap()));
    assert!(read(&d.join("a"), "events.csv").lines().count() > 2);
    assert!(read(&d.join("a"), "events.csv").starts_with(
        "event_id,first_utc,last_utc,detections,centroid_lat,centroid_lon,west,south,east,north,footprint_area_ha,frp_total_mw,frp_max_mw,peat_pct,landcover_pct\n"
    ));
    serde_json::from_str::<serde_json::Value>(&read(&d.join("a"), "events.geojson")).unwrap();
}

#[test]
fn header_only_input_succeeds() {
    let d = dir("empty");
    let o = events(&write_input(&d, &[]), &d.join("out"), &[]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(read(&d.join("out"), "events.csv").lines().count(), 1);
    let geo: serde_json::Value =
        serde_json::from_str(&read(&d.join("out"), "events.geojson")).unwrap();
    assert_eq!(geo["features"].as_array().unwrap().len(), 0);
}

#[test]
fn bad_row_exits_2_with_line() {
    let d = dir("bad");
    let bad = vec!["99,113,0.39,0.36,2019-09-01,0612,N,n,1,D,0".to_string()];
    let o = events(&write_input(&d, &bad), &d.join("out"), &[]);
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("in.csv") && err.contains("line 2") && err.contains("latitude"),
        "{err}"
    );
}

#[test]
fn invalid_options_exit_2() {
    let d = dir("opts");
    let input = write_input(&d, &[]);
    for args in [
        ["--bbox", "1,2,3"],
        ["--radius-m", "-5"],
        ["--gap-days", "-1"],
    ] {
        let o = events(&input, &d.join("out"), &args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn peat_raster_fills_the_column() {
    use tiff::encoder::{colortype, TiffEncoder};
    use tiff::tags::Tag;
    let d = dir("peat");
    let tif = d.join("peat.tif");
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
    let input = write_input(&d, &rows()[..3]);
    let o = events(&input, &d.join("out"), &["--peat", tif.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let csv = read(&d.join("out"), "events.csv");
    let row: Vec<&str> = csv.lines().nth(1).unwrap().split(',').collect();
    assert_eq!(row[13], "100");
    assert!(read(&d.join("out"), "manifest.json").contains("peat.tif"));
}

#[test]
fn calibrate_writes_the_sweep_table() {
    let d = dir("calibrate");
    let input = write_input(&d, &rows()[..20]);
    let reference = d.join("ref.csv");
    std::fs::write(
        &reference,
        "lat,lon,date,event_id\n-2.00000,113.00000,2019-09-01,1\n",
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_karhutla"))
        .arg("calibrate")
        .arg("--input")
        .arg(&input)
        .arg("--reference")
        .arg(&reference)
        .arg("--out")
        .arg(d.join("out"))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let sweep = read(&d.join("out"), "sweep.csv");
    assert_eq!(sweep.lines().count(), 31);
    assert!(sweep.starts_with(
        "radius_m,gap_days,f1,precision,recall,split,merge,matched,unmatched,median_start_diff_days,largest_event\n"
    ));
    assert!(String::from_utf8_lossy(&o.stdout).contains("best: radius"));
}

#[test]
fn validate_writes_identical_reports() {
    use tiff::encoder::{colortype, TiffEncoder};
    use tiff::tags::Tag;
    let d = dir("validate");
    let input = write_input(&d, &rows()[..50]);
    let reference = d.join("ref.csv");
    std::fs::write(
        &reference,
        "lat,lon,date,event_id\n-2.00000,113.00000,2019-09-01,1\n",
    )
    .unwrap();
    let points = d.join("points.csv");
    std::fs::write(&points, "lat,lon,burned\n-2.0,113.0,1\n-2.19,113.19,0\n").unwrap();
    let tif = d.join("burned.tif");
    let mut enc = TiffEncoder::new(std::fs::File::create(&tif).unwrap()).unwrap();
    let mut img = enc.new_image::<colortype::Gray8>(100, 100).unwrap();
    let tags = img.encoder();
    tags.write_tag(Tag::ModelPixelScaleTag, &[0.003f64, 0.003, 0.0][..])
        .unwrap();
    tags.write_tag(
        Tag::ModelTiepointTag,
        &[0.0f64, 0.0, 0.0, 112.95, -1.95, 0.0][..],
    )
    .unwrap();
    tags.write_tag(
        Tag::GeoKeyDirectoryTag,
        &[1u16, 1, 0, 1, 2048, 0, 1, 4326][..],
    )
    .unwrap();
    img.write_data(&vec![1u8; 10_000]).unwrap();
    for out in ["a", "b"] {
        let o = Command::new(env!("CARGO_BIN_EXE_karhutla"))
            .arg("validate")
            .arg("--input")
            .arg(&input)
            .arg("--reference")
            .arg(&reference)
            .arg("--points")
            .arg(&points)
            .arg("--burned")
            .arg(&tif)
            .args(["--bbox", "112.99,-2.21,113.21,-1.99"])
            .arg("--out")
            .arg(d.join(out))
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }
    for f in ["report.json", "report.md"] {
        assert_eq!(read(&d.join("a"), f), read(&d.join("b"), f), "{f}");
    }
    let r: serde_json::Value = serde_json::from_str(&read(&d.join("a"), "report.json")).unwrap();
    assert!(r["spatial"]["tp_ha"].as_f64().unwrap() > 0.0);
    assert!(r["segmentation"]["baseline_singleton"]["f1"].is_number());
    assert_eq!(r["points"]["burned_total"], 1);
    let md = read(&d.join("a"), "report.md");
    assert!(md.contains("not burned area") && md.contains("cross-check, not an accuracy estimate"));
}

/// The expected file is committed, so every platform must reproduce it byte for byte.
#[test]
fn matches_the_committed_golden_output() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let out = dir("golden");
    let o = events(&fixtures.join("golden_input.csv"), &out, &[]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    for (file, golden) in [
        ("events.csv", "golden_events.csv"),
        ("events.geojson", "golden_events.geojson"),
    ] {
        assert_eq!(
            read(&out, file),
            std::fs::read_to_string(fixtures.join(golden)).unwrap(),
            "{file}"
        );
    }
}

fn write_tif(path: &Path, size: u32, pixel: f64, west: f64, north: f64, value: u8) {
    use tiff::encoder::{colortype, TiffEncoder};
    use tiff::tags::Tag;
    let mut enc = TiffEncoder::new(std::fs::File::create(path).unwrap()).unwrap();
    let mut img = enc.new_image::<colortype::Gray8>(size, size).unwrap();
    let tags = img.encoder();
    tags.write_tag(Tag::ModelPixelScaleTag, &[pixel, pixel, 0.0][..])
        .unwrap();
    tags.write_tag(
        Tag::ModelTiepointTag,
        &[0.0, 0.0, 0.0, west, north, 0.0][..],
    )
    .unwrap();
    tags.write_tag(
        Tag::GeoKeyDirectoryTag,
        &[1u16, 1, 0, 1, 2048, 0, 1, 4326][..],
    )
    .unwrap();
    img.write_data(&vec![value; (size * size) as usize])
        .unwrap();
}

/// Burned area far from every detection must still land in peat or non-peat.
#[test]
fn peat_split_covers_the_whole_study_box() {
    let d = dir("peat_split");
    let (burned, peat) = (d.join("burned.tif"), d.join("peat.tif"));
    write_tif(&burned, 200, 0.005, 113.0, -1.5, 1);
    write_tif(&peat, 14, 0.1, 112.8, -1.3, 0); // wider than the box
    for (name, input) in [("some", &rows()[..20]), ("none", &rows()[..0])] {
        let input = write_input(&d, input);
        let out = d.join(name);
        let o = Command::new(env!("CARGO_BIN_EXE_karhutla"))
            .arg("validate")
            .arg("--input")
            .arg(&input)
            .arg("--burned")
            .arg(&burned)
            .arg("--peat")
            .arg(&peat)
            .args(["--bbox", "113.0,-2.5,114.0,-1.5"])
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let r: serde_json::Value = serde_json::from_str(&read(&out, "report.json")).unwrap();
        let get = |k: &str, f: &str| r[k][f].as_f64().unwrap();
        for field in ["tp_ha", "fp_ha", "fn_ha"] {
            let split = get("spatial_peat", field) + get("spatial_non_peat", field);
            assert!(
                (split - get("spatial", field)).abs() < 1e-6,
                "{name} {field}: {split} vs {}",
                get("spatial", field)
            );
        }
    }
}

#[test]
fn footprints_are_polygons_with_the_area_of_the_events() {
    let d = dir("footprints");
    let o = events(&write_input(&d, &rows()), &d.join("out"), &[]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let events_geo: serde_json::Value =
        serde_json::from_str(&read(&d.join("out"), "events.geojson")).unwrap();
    let foot: serde_json::Value =
        serde_json::from_str(&read(&d.join("out"), "footprints.geojson")).unwrap();
    let (a, b) = (
        events_geo["features"].as_array().unwrap(),
        foot["features"].as_array().unwrap(),
    );
    assert_eq!(a.len(), b.len());
    assert!(!b.is_empty());
    for (e, f) in a.iter().zip(b) {
        assert_eq!(e["properties"]["event_id"], f["properties"]["event_id"]);
        assert_eq!(
            e["properties"]["footprint_area_ha"],
            f["properties"]["footprint_area_ha"]
        );
        assert_eq!(f["geometry"]["type"], "MultiPolygon");
        for polygon in f["geometry"]["coordinates"].as_array().unwrap() {
            for ring in polygon.as_array().unwrap() {
                let ring = ring.as_array().unwrap();
                // GeoJSON closes a ring by repeating its first position.
                assert_eq!(ring.first(), ring.last());
                assert!(ring.len() >= 5);
            }
        }
    }
    // The area of the drawn polygons is the footprint area the event reports.
    let drawn: f64 = b.iter().map(|f| polygon_area_ha(&f["geometry"])).sum();
    let reported: f64 = a
        .iter()
        .map(|e| e["properties"]["footprint_area_ha"].as_f64().unwrap())
        .sum();
    assert!(
        (drawn - reported).abs() / reported < 1e-6,
        "{drawn} {reported}"
    );
}

/// Equal-area area of a MultiPolygon in hectares, from degrees: x = R*lon, y = R*sin(lat).
fn polygon_area_ha(g: &serde_json::Value) -> f64 {
    const R: f64 = 6_371_007.181;
    let ring_area = |ring: &serde_json::Value| -> f64 {
        let pts: Vec<(f64, f64)> = ring
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let lon = p[0].as_f64().unwrap().to_radians();
                let lat = p[1].as_f64().unwrap().to_radians();
                (R * lon, R * libm::sin(lat))
            })
            .collect();
        pts.windows(2)
            .map(|w| w[0].0 * w[1].1 - w[1].0 * w[0].1)
            .sum::<f64>()
            / 2.0
    };
    g["coordinates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|polygon| {
            let rings = polygon.as_array().unwrap();
            ring_area(&rings[0]).abs() - rings[1..].iter().map(|h| ring_area(h).abs()).sum::<f64>()
        })
        .sum::<f64>()
        / 10_000.0
}

#[test]
fn parquet_without_the_feature_says_how_to_get_it() {
    if cfg!(feature = "parquet") {
        return;
    }
    let d = dir("parquet-off");
    let o = events(&write_input(&d, &rows()), &d.join("out"), &["--parquet"]);
    assert_eq!(o.status.code(), Some(2));
    let message = String::from_utf8_lossy(&o.stderr);
    assert!(message.contains("--features parquet"), "{message}");
}

#[cfg(feature = "parquet")]
#[test]
fn parquet_writes_the_footprints_next_to_the_other_files() {
    let d = dir("parquet-on");
    let o = events(&write_input(&d, &rows()), &d.join("out"), &["--parquet"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let bytes = std::fs::read(d.join("out").join("footprints.parquet")).unwrap();
    assert_eq!(&bytes[..4], b"PAR1");
    assert_eq!(&bytes[bytes.len() - 4..], b"PAR1");
    // The other outputs are still there and unchanged by the flag.
    for f in FILES {
        assert!(d.join("out").join(f).exists(), "{f}");
    }
}

#[test]
fn flatgeobuf_without_the_feature_says_how_to_get_it() {
    if cfg!(feature = "flatgeobuf") {
        return;
    }
    let d = dir("fgb-off");
    let o = events(&write_input(&d, &rows()), &d.join("out"), &["--flatgeobuf"]);
    assert_eq!(o.status.code(), Some(2));
    let message = String::from_utf8_lossy(&o.stderr);
    assert!(message.contains("--features flatgeobuf"), "{message}");
}

#[cfg(feature = "flatgeobuf")]
#[test]
fn flatgeobuf_writes_the_footprints_next_to_the_other_files() {
    let d = dir("fgb-on");
    let o = events(&write_input(&d, &rows()), &d.join("out"), &["--flatgeobuf"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let bytes = std::fs::read(d.join("out").join("footprints.fgb")).unwrap();
    assert_eq!(&bytes[..3], b"fgb");
    for f in FILES {
        assert!(d.join("out").join(f).exists(), "{f}");
    }
}
