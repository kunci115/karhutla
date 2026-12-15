use karhutla_core::*;
use karhutla_io::{read_firms, IoError};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

const HEADER: &str =
    "latitude,longitude,scan,track,acq_date,acq_time,satellite,confidence,frp,daynight";

fn read_text(name: &str, body: &str) -> Result<Vec<Detection>, IoError> {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, body).unwrap();
    read_firms(&path)
}

fn row_error(name: &str, row: &str) -> (u64, String) {
    let body = format!("{HEADER}\n-2,113,0.4,0.4,2019-01-01,0100,N,n,1,D\n{row}\n");
    match read_text(name, &body) {
        Err(IoError::Row { line, column, .. }) => (line, column),
        other => panic!("expected a row error, got {other:?}"),
    }
}

#[test]
fn reads_viirs_rows() {
    let d = read_firms(&fixture("viirs.csv")).unwrap();
    assert_eq!(d.len(), 2);
    assert_eq!(
        d[0],
        Detection {
            lat: -2.2,
            lon: 113.9,
            scan_km: 0.39,
            track_km: 0.36,
            time: UtcMinutes::parse("2019-09-15", "0612").unwrap(),
            satellite: Satellite::SNpp,
            confidence: Confidence::Nominal,
            frp_mw: 4.5,
            day_night: DayNight::Day,
            kind: Some(0),
        }
    );
    assert_eq!(d[1].satellite, Satellite::Noaa20);
    assert_eq!(d[1].confidence, Confidence::High);
    assert_eq!(d[1].day_night, DayNight::Night);
    assert_eq!(d[1].kind, Some(1));
}

#[test]
fn type_column_is_optional() {
    let d = read_firms(&fixture("notype.csv")).unwrap();
    assert_eq!(
        (d[0].kind, d[0].satellite, d[0].confidence),
        (None, Satellite::Noaa20, Confidence::Low)
    );
}

#[test]
fn header_only_is_empty() {
    assert!(read_firms(&fixture("empty.csv")).unwrap().is_empty());
}

#[test]
fn bad_values_report_line_and_column() {
    for (i, (row, column)) in [
        ("91,113,0.4,0.4,2019-01-01,0100,N,n,1,D", "latitude"),
        ("NaN,113,0.4,0.4,2019-01-01,0100,N,n,1,D", "latitude"),
        ("-2,181,0.4,0.4,2019-01-01,0100,N,n,1,D", "longitude"),
        ("-2,113,0,0.4,2019-01-01,0100,N,n,1,D", "scan"),
        ("-2,113,0.4,x,2019-01-01,0100,N,n,1,D", "track"),
        ("-2,113,0.4,0.4,2019-02-30,0100,N,n,1,D", "acq_date"),
        ("-2,113,0.4,0.4,2019-01-01,2400,N,n,1,D", "acq_time"),
        ("-2,113,0.4,0.4,2019-01-01,0100,N,n,inf,D", "frp"),
        ("-2,113,0.4,0.4,2019-01-01,0100,N,n,1,X", "daynight"),
        ("-2,113,0.4,0.4,2019-01-01,0100", "satellite"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            row_error(&format!("bad{i}.csv"), row),
            (3, column.to_string()),
            "{row}"
        );
    }
}

#[test]
fn modis_file_is_rejected() {
    assert_eq!(
        row_error("modis.csv", "-2,113,1,1,2019-01-01,0100,Terra,83,1,D"),
        (3, "satellite".into())
    );
    assert_eq!(
        row_error("modis2.csv", "-2,113,1,1,2019-01-01,0100,N,83,1,D"),
        (3, "confidence".into())
    );
}

#[test]
fn missing_column_is_named() {
    let err = read_text(
        "nofrp.csv",
        "latitude,longitude,scan,track,acq_date,acq_time,satellite,confidence,daynight\n",
    );
    match err {
        Err(IoError::MissingColumn { path, column }) => {
            assert_eq!((path.as_str(), column.as_str()), ("nofrp.csv", "frp"))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_file_is_an_io_error() {
    assert!(matches!(
        read_firms(&fixture("nope.csv")),
        Err(IoError::Io { .. })
    ));
}

#[test]
fn reading_from_memory_gives_the_same_rows_as_reading_the_file() {
    let path = fixture("viirs.csv");
    let text = std::fs::read_to_string(&path).unwrap();
    let from_memory = karhutla_io::read_firms_from(text.as_bytes(), "upload.csv").unwrap();
    assert_eq!(from_memory, read_firms(&path).unwrap());
    assert!(!from_memory.is_empty());

    let e = karhutla_io::read_firms_from("latitude\n1\n".as_bytes(), "upload.csv").unwrap_err();
    assert!(e.to_string().contains("upload.csv"), "{e}");
}
