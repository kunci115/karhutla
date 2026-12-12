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
