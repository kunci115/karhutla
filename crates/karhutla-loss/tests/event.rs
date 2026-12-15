use karhutla_core::geo::{cell_of, Cell};
use karhutla_loss::{event_loss, Curve, Exposure, ExposureRow, Vulnerability};
use std::collections::BTreeSet;

fn curve(class: &str, points: &[(f64, f64, f64)]) -> Curve {
    Curve {
        class: class.into(),
        points: points.to_vec(),
    }
}

fn vuln() -> Vulnerability {
    Vulnerability::new(vec![
        curve("peat", &[(0.0, 0.0, 0.0), (1.0, 0.5, 0.2)]),
        curve("other", &[(1.0, 0.2, 0.0)]),
    ])
    .unwrap()
}

fn row(lat: f64, lon: f64, class: &str, value: f64) -> ExposureRow {
    ExposureRow {
        lat,
        lon,
        class: class.into(),
        value,
    }
}

fn cells() -> (Cell, Cell) {
    (cell_of(-2.0, 110.0), cell_of(-2.0, 110.05))
}

#[test]
fn curve_interpolates_and_is_flat_beyond_the_ends() {
    let v = Vulnerability::new(vec![curve(
        "a",
        &[(0.2, 0.1, 0.5), (0.6, 0.5, 0.1), (1.0, 0.9, 0.3)],
    )])
    .unwrap();
    assert_eq!(v.at(0, 0.0), (0.0, 0.0));
    assert_eq!(v.at(0, -1.0), (0.0, 0.0));
    assert_eq!(v.at(0, 0.1), (0.1, 0.5));
    let (ratio, cv) = v.at(0, 0.4);
    assert!((ratio - 0.3).abs() < 1e-12 && (cv - 0.3).abs() < 1e-12);
    assert_eq!(v.at(0, 0.6), (0.5, 0.1));
    assert_eq!(v.at(0, 5.0), (0.9, 0.3));
    assert_eq!(v.class_index("a"), Some(0));
    assert_eq!(v.class_index("b"), None);
}

#[test]
fn curve_refuses_unsorted_points_and_bad_ratios() {
    let bad = |points: &[(f64, f64, f64)]| Vulnerability::new(vec![curve("a", points)]).is_err();
    assert!(bad(&[(1.0, 0.5, 0.0), (0.5, 0.6, 0.0)]));
    assert!(bad(&[(0.5, 0.5, 0.0), (0.5, 0.6, 0.0)]));
    assert!(bad(&[(0.5, 1.5, 0.0)]));
    assert!(bad(&[(0.5, -0.1, 0.0)]));
    assert!(bad(&[(0.5, 0.5, -0.1)]));
    assert!(bad(&[(f64::NAN, 0.5, 0.0)]));
    assert!(bad(&[]));
    let duplicate = Vulnerability::new(vec![curve("a", &[(1.0, 0.5, 0.0)]); 2]);
    assert!(duplicate.is_err());
}

#[test]
fn exposure_keeps_only_requested_cells_and_sums_duplicates() {
    let (a, b) = cells();
    let keep = BTreeSet::from([a]);
    let rows = vec![
        row(-2.0, 110.0, "peat", 10.0),
        row(-2.0, 110.0, "peat", 5.0),
        row(-2.0, 110.0, "other", 1.0),
        row(-2.0, 110.05, "peat", 99.0),
    ];
    let e = Exposure::collect(rows, &keep, &vuln()).unwrap();
    // Classes are numbered alphabetically: other is 0, peat is 1.
    assert_eq!(e.at(a), [(0, 1.0), (1, 15.0)]);
    assert!(e.at(b).is_empty());
}

#[test]
fn exposure_refuses_unknown_class_and_negative_or_nan_value() {
    let keep = BTreeSet::new();
    let text = |rows: Vec<ExposureRow>| {
        Exposure::collect(rows, &keep, &vuln())
            .err()
            .unwrap()
            .to_string()
    };
    let ok = row(-2.0, 110.0, "peat", 1.0);
    assert!(text(vec![ok.clone(), row(-2.0, 110.0, "water", 1.0)]).contains("row 2"));
    assert!(text(vec![row(-2.0, 110.0, "peat", -1.0)]).contains("row 1"));
    assert!(text(vec![ok, row(-2.0, 110.0, "peat", f64::NAN)]).contains("row 2"));
}

#[test]
fn event_loss_adds_value_times_ratio() {
    let (a, b) = cells();
    let keep = BTreeSet::from([a, b]);
    let rows = vec![
        row(-2.0, 110.0, "peat", 100.0),
        row(-2.0, 110.0, "other", 50.0),
        row(-2.0, 110.05, "peat", 200.0),
    ];
    let v = vuln();
    let e = Exposure::collect(rows, &keep, &v).unwrap();
    let mut footprint = vec![(a, 1.0), (b, 0.5)];
    footprint.sort_by_key(|f| f.0);
    let loss = event_loss(&footprint, &e, &v, 1.0);
    // peat at intensity 1 is 0.5, other 0.2; peat at 0.5 is 0.25.
    let expected = 100.0 * 0.5 + 50.0 * 0.2 + 200.0 * 0.25;
    assert!((loss.mean - expected).abs() < 1e-9, "{}", loss.mean);
    assert_eq!(loss.max, 350.0);
}

#[test]
fn event_loss_sd_is_comonotonic_at_rho_1_and_quadratic_at_rho_0() {
    let (a, b) = cells();
    let keep = BTreeSet::from([a, b]);
    let v = Vulnerability::new(vec![curve("peat", &[(1.0, 0.5, 0.4)])]).unwrap();
    let e = Exposure::collect(
        vec![
            row(-2.0, 110.0, "peat", 100.0),
            row(-2.0, 110.05, "peat", 200.0),
        ],
        &keep,
        &v,
    )
    .unwrap();
    let mut footprint = vec![(a, 1.0), (b, 1.0)];
    footprint.sort_by_key(|f| f.0);
    // Per cell sd: 100*0.5*0.4 = 20 and 200*0.5*0.4 = 40.
    let together = event_loss(&footprint, &e, &v, 1.0).sd;
    assert!((together - 60.0).abs() < 1e-9, "{together}");
    let apart = event_loss(&footprint, &e, &v, 0.0).sd;
    assert!(
        (apart - (20.0f64 * 20.0 + 40.0 * 40.0).sqrt()).abs() < 1e-9,
        "{apart}"
    );
    let half = event_loss(&footprint, &e, &v, 0.5).sd;
    let expected = (0.5 * 2000.0 + 0.5 * 3600.0f64).sqrt();
    assert!((half - expected).abs() < 1e-9, "{half}");
}

#[test]
fn event_without_exposure_has_zero_loss_and_zero_max() {
    let (a, _) = cells();
    let v = vuln();
    let e = Exposure::collect(Vec::new(), &BTreeSet::from([a]), &v).unwrap();
    let loss = event_loss(&[(a, 1.0)], &e, &v, 1.0);
    assert_eq!((loss.mean, loss.sd, loss.max), (0.0, 0.0, 0.0));
}

#[test]
fn event_loss_does_not_depend_on_exposure_insertion_order() {
    let (a, b) = cells();
    let keep = BTreeSet::from([a, b]);
    let v = vuln();
    let rows = vec![
        row(-2.0, 110.0, "peat", 0.1),
        row(-2.0, 110.05, "other", 0.2),
        row(-2.0, 110.0, "other", 0.3),
        row(-2.0, 110.0, "peat", 0.7),
    ];
    let mut reversed = rows.clone();
    reversed.reverse();
    let mut footprint = vec![(a, 1.0), (b, 1.0)];
    footprint.sort_by_key(|f| f.0);
    let one = event_loss(
        &footprint,
        &Exposure::collect(rows, &keep, &v).unwrap(),
        &v,
        1.0,
    );
    let two = event_loss(
        &footprint,
        &Exposure::collect(reversed, &keep, &v).unwrap(),
        &v,
        1.0,
    );
    assert_eq!(one, two);
}

#[test]
fn class_order_in_the_vulnerability_file_does_not_change_the_loss() {
    let (a, b) = cells();
    let keep = BTreeSet::from([a, b]);
    let rows = vec![
        row(-2.0, 110.0, "peat", 100.0),
        row(-2.0, 110.0, "other", 50.0),
        row(-2.0, 110.05, "other", 70.0),
    ];
    let one = vuln();
    let two = Vulnerability::new(vec![
        curve("other", &[(1.0, 0.2, 0.0)]),
        curve("peat", &[(0.0, 0.0, 0.0), (1.0, 0.5, 0.2)]),
    ])
    .unwrap();
    let mut footprint = vec![(a, 1.0), (b, 1.0)];
    footprint.sort_by_key(|f| f.0);
    let first = event_loss(
        &footprint,
        &Exposure::collect(rows.clone(), &keep, &one).unwrap(),
        &one,
        1.0,
    );
    let second = event_loss(
        &footprint,
        &Exposure::collect(rows, &keep, &two).unwrap(),
        &two,
        1.0,
    );
    assert_eq!(first, second);
}

#[test]
fn exposure_refuses_positions_outside_the_globe() {
    let keep = BTreeSet::new();
    // Latitude and longitude swapped.
    let e = Exposure::collect(vec![row(110.5, -2.1, "peat", 1.0)], &keep, &vuln())
        .err()
        .unwrap()
        .to_string();
    assert!(e.contains("row 1") && e.contains("latitude"), "{e}");
    assert!(Exposure::collect(vec![row(0.0, 181.0, "peat", 1.0)], &keep, &vuln()).is_err());
}

#[test]
fn exposure_counts_rows_and_the_value_that_meets_a_footprint() {
    let (a, _) = cells();
    let keep = BTreeSet::from([a]);
    let rows = vec![
        row(-2.0, 110.0, "peat", 10.0),
        row(-2.0, 110.0, "other", 5.0),
        row(-2.0, 110.05, "peat", 99.0),
    ];
    let e = Exposure::collect(rows, &keep, &vuln()).unwrap();
    let stats = e.stats();
    assert_eq!((stats.rows, stats.rows_in_footprints), (3, 2));
    assert_eq!(stats.value_in_footprints, 15.0);
}
