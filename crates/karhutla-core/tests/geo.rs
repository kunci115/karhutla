use karhutla_core::geo::*;

#[test]
fn distances_match_reference_values() {
    assert!((distance_m((0.0, 110.0), (0.008, 110.0)) - 889.56).abs() < 0.01);
    assert!((distance_m((0.0, 110.0), (0.01, 110.0)) - 1111.95).abs() < 0.01);
}

#[test]
fn cell_centre_maps_back_to_its_cell() {
    let c = cell_of(-2.2, 113.9);
    let (lat, lon) = cell_center(c);
    assert_eq!(cell_of(lat, lon), c);
    assert_eq!(
        c,
        Cell {
            y: cell_y(-2.2),
            x: cell_x(113.9)
        }
    );
    assert!(distance_m((-2.2, 113.9), (lat, lon)) < 375.0);
}

#[test]
fn bearing_is_clockwise_from_north() {
    assert_eq!(bearing_deg((0.0, 110.0), (0.0, 110.1)).round(), 90.0);
    assert_eq!(bearing_deg((0.0, 110.0), (0.1, 110.0)).round(), 0.0);
    assert_eq!(bearing_deg((0.0, 110.0), (0.0, 109.9)).round(), 270.0);
}

#[test]
fn chord_is_slightly_shorter_than_the_arc() {
    let c = chord_m(1000.0);
    assert!(c < 1000.0 && c > 999.999);
}
