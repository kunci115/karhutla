use karhutla_core::geo::{dissolve, vertex_lonlat, Cell, Polygon, CELL_M, EARTH_RADIUS_M};
use std::collections::BTreeSet;

fn cells(points: &[(i32, i32)]) -> Vec<Cell> {
    points.iter().map(|&(x, y)| Cell { y, x }).collect()
}

/// Twice the signed area of a ring in lattice units, counter-clockwise positive.
fn area2(ring: &[(i32, i32)]) -> i64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            i64::from(a.0) * i64::from(b.1) - i64::from(b.0) * i64::from(a.1)
        })
        .sum()
}

fn cell_count(p: &Polygon) -> i64 {
    (area2(&p.outer) - p.holes.iter().map(|h| area2(h)).map(i64::abs).sum::<i64>()) / 2
}

#[test]
fn one_cell_is_one_square() {
    let p = dissolve(&cells(&[(5, 7)]));
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].outer.len(), 4);
    assert!(p[0].holes.is_empty());
    assert_eq!(cell_count(&p[0]), 1);
    assert!(area2(&p[0].outer) > 0, "outer rings run counter-clockwise");
}

#[test]
fn a_straight_run_has_no_vertices_in_the_middle() {
    let p = dissolve(&cells(&[(0, 0), (1, 0), (2, 0), (3, 0)]));
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].outer.len(), 4);
    assert_eq!(cell_count(&p[0]), 4);
}

#[test]
fn a_ring_of_cells_has_a_hole() {
    let mut all = Vec::new();
    for x in 0..3 {
        for y in 0..3 {
            if (x, y) != (1, 1) {
                all.push((x, y));
            }
        }
    }
    let p = dissolve(&cells(&all));
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].holes.len(), 1);
    assert_eq!(p[0].holes[0].len(), 4);
    assert_eq!(cell_count(&p[0]), 8);
}

#[test]
fn cells_that_only_touch_at_a_corner_stay_separate() {
    let p = dissolve(&cells(&[(0, 0), (1, 1)]));
    assert_eq!(p.len(), 2);
    assert!(p.iter().all(|q| q.outer.len() == 4 && q.holes.is_empty()));
}

#[test]
fn an_island_in_a_hole_is_its_own_polygon() {
    // A 5x5 ring with a 3x3 void and one cell in the middle of the void.
    let mut all = Vec::new();
    for x in 0..5 {
        for y in 0..5 {
            let ring = x == 0 || y == 0 || x == 4 || y == 4;
            if ring || (x, y) == (2, 2) {
                all.push((x, y));
            }
        }
    }
    let p = dissolve(&cells(&all));
    assert_eq!(p.len(), 2);
    let big = p.iter().find(|q| !q.holes.is_empty()).unwrap();
    assert_eq!(big.holes.len(), 1);
    assert_eq!(cell_count(big), 16);
    assert_eq!(p.iter().map(cell_count).sum::<i64>(), 17);
}

#[test]
fn the_area_of_the_polygons_is_the_number_of_cells_for_any_shape() {
    // A deterministic scatter with clusters, holes and diagonal contacts.
    let mut state = 12345u64;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as i32
    };
    for _ in 0..200 {
        let set: BTreeSet<(i32, i32)> = (0..60).map(|_| (next() % 9 - 4, next() % 9 - 4)).collect();
        let list: Vec<(i32, i32)> = set.iter().copied().collect();
        let polygons = dissolve(&cells(&list));
        assert_eq!(
            polygons.iter().map(cell_count).sum::<i64>(),
            set.len() as i64,
            "{list:?}"
        );
        // Every ring is closed by repetition, never by an edge back on itself.
        for q in &polygons {
            for ring in std::iter::once(&q.outer).chain(&q.holes) {
                assert!(ring.len() >= 4);
                assert_eq!(
                    ring.iter().collect::<BTreeSet<_>>().len(),
                    ring.len(),
                    "no repeated vertex"
                );
            }
        }
    }
}

#[test]
fn the_result_does_not_depend_on_the_order_of_the_cells() {
    let a = cells(&[(0, 0), (1, 0), (1, 1), (3, 3), (4, 3), (0, 1)]);
    let mut b = a.clone();
    b.reverse();
    assert_eq!(dissolve(&a), dissolve(&b));
}

#[test]
fn vertices_are_on_the_cell_grid_in_degrees() {
    // x = R * lon, y = R * sin(lat), in cells of 375 m.
    let (lon, lat) = vertex_lonlat((100, 0));
    assert!((lon - 100.0 * CELL_M / EARTH_RADIUS_M * 180.0 / std::f64::consts::PI).abs() < 1e-9);
    assert_eq!(lat, 0.0);
    let (_, lat2) = vertex_lonlat((0, 1));
    assert!(lat2 > 0.0 && lat2 < 0.004);
}
