//! Spherical geometry. All transcendentals go through `libm`.
use serde::{Deserialize, Serialize};

/// Authalic Earth radius.
pub const EARTH_RADIUS_M: f64 = 6_371_007.181;
/// Side of a cell on the Lambert cylindrical equal-area grid (x = R·λ, y = R·sin φ).
pub const CELL_M: f64 = 375.0;
pub const CELL_HA: f64 = CELL_M * CELL_M / 10_000.0;

const RAD: f64 = std::f64::consts::PI / 180.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Cell {
    pub y: i32,
    pub x: i32,
}

pub fn cell_x(lon: f64) -> i32 {
    libm::floor(EARTH_RADIUS_M * lon * RAD / CELL_M) as i32
}

pub fn cell_y(lat: f64) -> i32 {
    libm::floor(EARTH_RADIUS_M * libm::sin(lat * RAD) / CELL_M) as i32
}

pub fn cell_of(lat: f64, lon: f64) -> Cell {
    Cell {
        y: cell_y(lat),
        x: cell_x(lon),
    }
}

/// `(lat, lon)` of the cell centre.
pub fn cell_center(c: Cell) -> (f64, f64) {
    let y = (f64::from(c.y) + 0.5) * CELL_M;
    let x = (f64::from(c.x) + 0.5) * CELL_M;
    (
        libm::asin(y / EARTH_RADIUS_M) / RAD,
        x / EARTH_RADIUS_M / RAD,
    )
}

/// Earth-centred position in metres on the sphere.
pub fn unit_xyz_m(lat: f64, lon: f64) -> [f64; 3] {
    let (p, l) = (lat * RAD, lon * RAD);
    let c = libm::cos(p);
    [
        EARTH_RADIUS_M * c * libm::cos(l),
        EARTH_RADIUS_M * c * libm::sin(l),
        EARTH_RADIUS_M * libm::sin(p),
    ]
}

/// Straight-line length of an arc.
pub fn chord_m(arc_m: f64) -> f64 {
    2.0 * EARTH_RADIUS_M * libm::sin(arc_m / (2.0 * EARTH_RADIUS_M))
}

pub fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// Great-circle distance between `(lat, lon)` points.
pub fn distance_m(a: (f64, f64), b: (f64, f64)) -> f64 {
    let chord = libm::sqrt(dist2(unit_xyz_m(a.0, a.1), unit_xyz_m(b.0, b.1)));
    2.0 * EARTH_RADIUS_M * libm::asin((chord / (2.0 * EARTH_RADIUS_M)).min(1.0))
}

/// Initial bearing in degrees: 0 is north, clockwise.
pub fn bearing_deg(from: (f64, f64), to: (f64, f64)) -> f64 {
    let (p1, p2) = (from.0 * RAD, to.0 * RAD);
    let dl = (to.1 - from.1) * RAD;
    let y = libm::sin(dl) * libm::cos(p2);
    let x = libm::cos(p1) * libm::sin(p2) - libm::sin(p1) * libm::cos(p2) * libm::cos(dl);
    (libm::atan2(y, x) / RAD + 360.0) % 360.0
}

/// A corner of the cell grid, as integer steps of [`CELL_M`]: the corner
/// shared by the cells `(x - 1, y - 1)`, `(x, y - 1)`, `(x - 1, y)` and `(x, y)`.
pub type Vertex = (i32, i32);

/// `(lon, lat)` in degrees of a grid corner. Cell edges run along lines of
/// constant longitude and latitude, so a polygon on these corners has straight
/// sides in a longitude-latitude plane.
pub fn vertex_lonlat(v: Vertex) -> (f64, f64) {
    let x = f64::from(v.0) * CELL_M;
    let y = f64::from(v.1) * CELL_M;
    (
        x / EARTH_RADIUS_M / RAD,
        libm::asin((y / EARTH_RADIUS_M).clamp(-1.0, 1.0)) / RAD,
    )
}

/// An outer ring and its holes. Rings are not closed by repeating the first
/// vertex. The outer ring runs counter-clockwise and the holes clockwise, in
/// the `(x, y)` of the grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Polygon {
    pub outer: Vec<Vertex>,
    pub holes: Vec<Vec<Vertex>>,
}

fn ring_area2(ring: &[Vertex]) -> i64 {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            i64::from(a.0) * i64::from(b.1) - i64::from(b.0) * i64::from(a.1)
        })
        .sum()
}

/// Whether `(px, py)`, in quarter steps, is inside the ring (even-odd rule).
fn ring_has(ring: &[Vertex], px: i64, py: i64) -> bool {
    let mut odd = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let (x1, y1, x2, y2) = (
            i64::from(a.0) * 4,
            i64::from(a.1) * 4,
            i64::from(b.0) * 4,
            i64::from(b.1) * 4,
        );
        if (y1 > py) != (y2 > py) {
            let crossing = x1 as f64 + (py - y1) as f64 * (x2 - x1) as f64 / (y2 - y1) as f64;
            if (px as f64) < crossing {
                odd = !odd;
            }
        }
    }
    odd
}

/// A ring that passes through the same corner twice is two rings that touch
/// there (two voids that meet at a corner): split it, so no ring touches itself.
fn split_at_repeats(ring: Vec<Vertex>) -> Vec<Vec<Vertex>> {
    use std::collections::HashMap;
    let mut done = Vec::new();
    let mut stack: Vec<Vertex> = Vec::new();
    let mut at: HashMap<Vertex, usize> = HashMap::new();
    for v in ring {
        if let Some(&i) = at.get(&v) {
            let lobe: Vec<Vertex> = stack.drain(i..).collect();
            for u in &lobe {
                at.remove(u);
            }
            done.push(lobe);
        }
        at.insert(v, stack.len());
        stack.push(v);
    }
    done.push(stack);
    done
}

/// The outline of a set of cells: neighbours are merged, and a polygon has a
/// hole for every void inside it. Cells that touch only at a corner stay in
/// separate polygons. The order of `cells` does not matter, and the result is
/// sorted, so the same cells always give the same polygons.
pub fn dissolve(cells: &[Cell]) -> Vec<Polygon> {
    use std::collections::{BTreeMap, BTreeSet};
    // Every cell contributes its four sides counter-clockwise. A side shared
    // with a neighbour is met twice, in opposite directions, and cancels.
    let mut edges: BTreeSet<(Vertex, Vertex)> = BTreeSet::new();
    for c in cells.iter().collect::<BTreeSet<_>>() {
        let (x, y) = (c.x, c.y);
        for (a, b) in [
            ((x, y), (x + 1, y)),
            ((x + 1, y), (x + 1, y + 1)),
            ((x + 1, y + 1), (x, y + 1)),
            ((x, y + 1), (x, y)),
        ] {
            if !edges.remove(&(b, a)) {
                edges.insert((a, b));
            }
        }
    }
    let mut from: BTreeMap<Vertex, Vec<Vertex>> = BTreeMap::new();
    for &(a, b) in &edges {
        from.entry(a).or_default().push(b);
    }
    // Turn left first at a vertex with two ways out: the cells keep to the left
    // of every edge, so this keeps corner-touching cells apart.
    let turn = |d: (i32, i32), to: (i32, i32)| {
        let cross = d.0 * to.1 - d.1 * to.0;
        if cross > 0 {
            0
        } else if cross == 0 {
            1
        } else {
            2
        }
    };
    let mut rings: Vec<Vec<Vertex>> = Vec::new();
    while let Some(&(start, first)) = edges.iter().next() {
        let mut ring = vec![start];
        let (mut at, mut next) = (start, first);
        loop {
            edges.remove(&(at, next));
            if let Some(outs) = from.get_mut(&at) {
                outs.retain(|&v| v != next);
            }
            at = next;
            if at == start {
                break;
            }
            ring.push(at);
            let d = (at.0 - ring[ring.len() - 2].0, at.1 - ring[ring.len() - 2].1);
            let outs = &from[&at];
            next = *outs
                .iter()
                .min_by_key(|v| turn(d, (v.0 - at.0, v.1 - at.1)))
                .unwrap_or(&start);
        }
        for ring in split_at_repeats(ring) {
            // Drop the vertices in the middle of a straight side.
            let n = ring.len();
            let keep: Vec<Vertex> = (0..n)
                .filter(|&i| {
                    let (p, c, q) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
                    (c.0 - p.0, c.1 - p.1) != (q.0 - c.0, q.1 - c.1)
                })
                .map(|i| ring[i])
                .collect();
            // Start every ring at its smallest vertex.
            let low = (0..keep.len()).min_by_key(|&i| keep[i]).unwrap_or(0);
            rings.push(keep[low..].iter().chain(&keep[..low]).copied().collect());
        }
    }
    let (mut outers, holes): (Vec<_>, Vec<_>) = rings.into_iter().partition(|r| ring_area2(r) > 0);
    outers.sort();
    let mut polygons: Vec<Polygon> = outers
        .into_iter()
        .map(|outer| Polygon {
            outer,
            holes: Vec::new(),
        })
        .collect();
    for hole in holes {
        // A point just beside the first side of the hole, on the void's side.
        let (a, b) = (hole[0], hole[1]);
        let (mx, my) = (i64::from(a.0 + b.0) * 2, i64::from(a.1 + b.1) * 2);
        let (dx, dy) = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
        let (px, py) = (mx + dy, my - dx);
        let parent = polygons
            .iter_mut()
            .filter(|p| ring_has(&p.outer, px, py))
            .min_by_key(|p| ring_area2(&p.outer));
        if let Some(p) = parent {
            p.holes.push(hole);
        }
    }
    for p in &mut polygons {
        p.holes.sort();
    }
    polygons
}
