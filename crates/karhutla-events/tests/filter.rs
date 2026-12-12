mod common;
use common::det;
use karhutla_core::*;
use karhutla_events::{filter, FilterConfig};

fn run(input: Vec<Detection>, cfg: FilterConfig) -> (Vec<Detection>, FilterReport) {
    let n = input.len();
    let (kept, report) = filter(input, &cfg);
    assert_eq!(report.input, n);
    assert_eq!(report.kept, kept.len());
    assert_eq!(report.kept + report.dropped.values().sum::<usize>(), n);
    (kept, report)
}

fn typed(kind: u8, lat: f64) -> Detection {
    Detection {
        kind: Some(kind),
        ..det(0, lat, 110.0)
    }
}

#[test]
fn duplicates_counted_once() {
    let (kept, r) = run(vec![det(0, -2.0, 113.0); 3], FilterConfig::default());
    assert_eq!((kept.len(), r.dropped["duplicate"]), (1, 2));
}

#[test]
fn static_types_are_dropped() {
    let (kept, r) = run(
        vec![
            typed(0, -1.0),
            typed(1, -2.0),
            typed(2, -3.0),
            typed(3, -4.0),
        ],
        FilterConfig::default(),
    );
    assert_eq!((kept.len(), r.dropped["static_type"]), (1, 3));
    assert_eq!(r.static_filter["N"], StaticFilter::TypeColumn);
}

#[test]
fn untyped_row_near_volcano_is_masked() {
    // 0.0036° ≈ 400 m, 0.0054° ≈ 600 m
    let near = Detection {
        satellite: Satellite::Noaa20,
        ..det(1, -2.0036, 110.0)
    };
    let far = Detection {
        satellite: Satellite::Noaa20,
        ..det(2, -2.0054, 110.0)
    };
    let (kept, r) = run(
        vec![typed(1, -2.0), near, far.clone()],
        FilterConfig::default(),
    );
    assert_eq!(kept, vec![far]);
    assert_eq!(r.dropped["static_mask"], 1);
    assert_eq!(r.static_filter["N20"], StaticFilter::Mask);
}

#[test]
fn vegetation_type_is_never_masked() {
    let (kept, _) = run(
        vec![typed(1, -2.0), typed(0, -2.0001)],
        FilterConfig::default(),
    );
    assert_eq!(kept.len(), 1);
}

#[test]
fn no_type_anywhere_reports_none() {
    let (kept, r) = run(vec![det(0, -2.0, 113.0)], FilterConfig::default());
    assert_eq!(kept.len(), 1);
    assert_eq!(r.static_filter["N"], StaticFilter::None);
}

#[test]
fn mixed_typing_is_reported() {
    let (_, r) = run(
        vec![typed(0, -1.0), det(5, -2.0, 113.0)],
        FilterConfig::default(),
    );
    assert_eq!(r.static_filter["N"], StaticFilter::Mixed);
}

#[test]
fn low_confidence_satellite_and_bbox_rules() {
    let low = Detection {
        confidence: Confidence::Low,
        ..det(0, -2.0, 113.0)
    };
    let n21 = Detection {
        satellite: Satellite::Noaa21,
        ..det(1, -2.0, 113.0)
    };
    let outside = det(2, 5.0, 113.0);
    let bbox = Some(BBox {
        west: 112.0,
        south: -3.0,
        east: 114.0,
        north: -1.0,
    });
    let (kept, r) = run(
        vec![low.clone(), n21, outside],
        FilterConfig {
            bbox,
            ..Default::default()
        },
    );
    assert!(kept.is_empty());
    for key in ["low_confidence", "satellite", "outside_bbox"] {
        assert_eq!(r.dropped[key], 1, "{key}");
    }
    let (kept, _) = run(
        vec![low],
        FilterConfig {
            drop_low_confidence: false,
            ..Default::default()
        },
    );
    assert_eq!(kept.len(), 1);
}

#[test]
fn output_sorted_regardless_of_input_order() {
    let a = vec![
        det(3, -1.0, 113.0),
        det(1, -2.0, 113.0),
        det(2, -3.0, 113.0),
    ];
    let b: Vec<_> = a.iter().rev().cloned().collect();
    let (x, _) = run(a, FilterConfig::default());
    let (y, _) = run(b, FilterConfig::default());
    assert_eq!(x, y);
    assert_eq!(x[0].time.0, 1);
}
