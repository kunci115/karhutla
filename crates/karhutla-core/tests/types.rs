use karhutla_core::*;

#[test]
fn parses_utc_minutes() {
    assert_eq!(
        UtcMinutes::parse("1970-01-02", "0001"),
        Some(UtcMinutes(1441))
    );
    assert_eq!(
        UtcMinutes::parse("1970-01-01", "454"),
        Some(UtcMinutes(294))
    );
    assert_eq!(UtcMinutes(1441).to_iso(), "1970-01-02T00:01Z");
    assert_eq!(
        UtcMinutes::parse("2024-02-29", "0000").unwrap().to_iso(),
        "2024-02-29T00:00Z"
    );
    assert_eq!(UtcMinutes(-1).day(), -1);
}

#[test]
fn rejects_invalid_times() {
    assert_eq!(UtcMinutes::parse("2023-02-29", "0000"), None);
    assert_eq!(UtcMinutes::parse("2023-01-01", "2400"), None);
    assert_eq!(UtcMinutes::parse("2023-01-01", "0060"), None);
    assert_eq!(UtcMinutes::parse("2023-13-01", "0000"), None);
    assert_eq!(UtcMinutes::parse("2023-01-01", ""), None);
    assert_eq!(UtcMinutes::parse("2023-01-01", "+1"), None);
}

fn det(minute: i64, lat: f64) -> Detection {
    Detection {
        lat,
        lon: 113.0,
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

#[test]
fn canonical_order_is_independent_of_input_order() {
    let original = vec![det(2, -2.0), det(1, -1.0), det(1, -3.0), det(3, 0.0)];
    let mut a = original.clone();
    let mut b: Vec<_> = original.into_iter().rev().collect();
    a.sort_by(canonical_cmp);
    b.sort_by(canonical_cmp);
    assert_eq!(a, b);
    assert_eq!((a[0].time.0, a[0].lat), (1, -3.0));
}

#[test]
fn bbox_edges_are_inclusive() {
    let b = BBox {
        west: 110.0,
        south: -3.0,
        east: 111.0,
        north: -2.0,
    };
    assert!(b.contains(-3.0, 110.0) && b.contains(-2.0, 111.0));
    assert!(!b.contains(-1.9, 110.5) && !b.contains(-2.5, 111.1));
}
