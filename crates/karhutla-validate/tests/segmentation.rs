use karhutla_core::*;
use karhutla_events::*;
use karhutla_validate::*;
use std::path::PathBuf;

fn det(minute: i64, lat: f64) -> Detection {
    Detection {
        lat,
        lon: 110.0,
        scan_km: 0.375,
        track_km: 0.375,
        time: UtcMinutes(minute),
        satellite: Satellite::SNpp,
        confidence: Confidence::Nominal,
        frp_mw: 1.0,
        day_night: DayNight::Day,
        kind: None,
    }
}

fn refpx(lat: f64, day: i64, event: &str) -> RefPixel {
    RefPixel {
        lat,
        lon: 110.0,
        day,
        event: event.into(),
    }
}

#[test]
fn pairwise_scores_split_and_merge() {
    // predicted {a,b} and {c,d}; reference X = {a,b,c}, Y = {d}
    let d = [det(0, 0.0), det(1, 0.001), det(2, 1.0), det(3, 1.001)];
    let catalog = track(&d, &SpaceTimeLinker::default());
    assert_eq!(catalog.events.len(), 2);
    let refs = [refpx(0.0, 0, "X"), refpx(1.001, 3, "Y")];
    let matches: Vec<Option<String>> = ["X", "X", "X", "Y"]
        .iter()
        .map(|s| Some(s.to_string()))
        .collect();
    let s = score_segmentation(&catalog, &refs, &matches);
    assert_eq!((s.precision, s.recall), (0.5, 1.0 / 3.0));
    assert!((s.f1 - 0.4).abs() < 1e-12);
    assert_eq!((s.split, s.merge), (1.5, 1.5));
    assert_eq!((s.matched, s.unmatched), (4, 0));
}

#[test]
fn start_date_difference_and_empty_input() {
    let catalog = track(&[det(3 * 1440, 0.0)], &SpaceTimeLinker::default());
    let refs = [refpx(0.0, 1, "X")];
    let s = score_segmentation(&catalog, &refs, &[Some("X".into())]);
    assert_eq!(s.median_start_diff_days, 2.0);
    assert_eq!((s.precision, s.recall, s.f1), (0.0, 0.0, 0.0));
    let empty = score_segmentation(&track(&[], &SingletonLinker), &refs, &[]);
    assert_eq!(
        (empty.matched, empty.split, empty.merge, empty.f1),
        (0, 0.0, 0.0, 0.0)
    );
}

#[test]
fn matching_limits() {
    // 0.0081° ≈ 900 m, 0.0099° ≈ 1100 m
    let d = [
        det(0, 0.0081),
        det(0, -0.0099),
        det(3 * 1440, 0.0),
        det(4 * 1440, 0.0),
    ];
    let m = match_detections(&d, &[refpx(0.0, 0, "X")], 1000.0, 3);
    assert_eq!(m, vec![Some("X".into()), None, Some("X".into()), None]);
}

#[test]
fn nearest_reference_wins() {
    let refs = [
        refpx(0.005, 0, "far"),
        refpx(0.001, 2, "near"),
        refpx(-0.001, 1, "sooner"),
    ];
    let m = match_detections(&[det(0, 0.0)], &refs, 1000.0, 3);
    assert_eq!(m, vec![Some("sooner".into())]);
}

#[test]
fn best_prefers_f1_then_smaller_radius_then_gap() {
    let row = |radius_m, gap_days, f1| SweepRow {
        radius_m,
        gap_days,
        score: SegmentationScore {
            f1,
            ..Default::default()
        },
        largest_event: 0,
    };
    let rows = [
        row(1500.0, 1, 0.8),
        row(750.0, 5, 0.8),
        row(750.0, 2, 0.8),
        row(500.0, 1, 0.5),
    ];
    let b = best(&rows).unwrap();
    assert_eq!((b.radius_m, b.gap_days), (750.0, 2));
    assert!(best(&[]).is_none());
}

#[test]
fn sweep_covers_the_grid() {
    let d = [det(0, 0.0), det(2 * 1440, 0.0)];
    let rows = sweep(
        &d,
        &[refpx(0.0, 0, "X"), refpx(0.0, 2, "X")],
        &[500.0, 1000.0],
        &[1, 3],
    );
    assert_eq!(rows.len(), 4);
    let b = best(&rows).unwrap();
    assert_eq!((b.radius_m, b.gap_days, b.largest_event), (500.0, 3, 2));
}

#[test]
fn reads_reference_csv() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let good = dir.join("ref.csv");
    std::fs::write(&good, "lat,lon,date,event_id\n-2,113,1970-01-02,7\n").unwrap();
    assert_eq!(
        read_reference(&good).unwrap(),
        vec![RefPixel {
            lat: -2.0,
            lon: 113.0,
            day: 1,
            event: "7".into()
        }]
    );
    let bad = dir.join("badref.csv");
    std::fs::write(&bad, "lat,lon,date,event_id\n-2,113,1970-13-02,7\n").unwrap();
    let e = read_reference(&bad).unwrap_err().to_string();
    assert!(
        e.contains("badref.csv") && e.contains("line 2") && e.contains("date"),
        "{e}"
    );
}
