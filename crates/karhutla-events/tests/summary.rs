mod common;
use common::det;
use karhutla_core::geo::*;
use karhutla_core::*;
use karhutla_events::*;

fn centre() -> (f64, f64) {
    cell_center(cell_of(0.001, 110.0))
}

fn at_centre(minute: i64) -> Detection {
    let (lat, lon) = centre();
    det(minute, lat, lon)
}

fn one(d: &[Detection]) -> Catalog {
    let c = track(d, &SpaceTimeLinker::default());
    assert_eq!(c.events.len(), 1);
    c
}

#[test]
fn single_pixel_covers_one_cell() {
    let c = one(&[at_centre(0)]);
    assert_eq!(c.events[0].footprint_area_ha, 14.0625);
    assert_eq!(c.events[0].footprint, vec![cell_of(centre().0, centre().1)]);
}

#[test]
fn wide_scan_covers_three_cells() {
    let c = one(&[Detection {
        scan_km: 1.125,
        ..at_centre(0)
    }]);
    assert_eq!(c.events[0].footprint_area_ha, 42.1875);
}

#[test]
fn repeated_position_counts_area_once() {
    let c = one(&[
        at_centre(0),
        Detection {
            frp_mw: 3.0,
            ..at_centre(1440)
        },
    ]);
    let e = &c.events[0];
    assert_eq!(
        (e.footprint_area_ha, e.frp_total_mw, e.frp_max_mw),
        (14.0625, 4.0, 3.0)
    );
    assert_eq!(e.daily.len(), 2);
}

#[test]
fn centroid_shift_and_bbox() {
    let c = one(&[det(0, 0.0, 110.0), det(1440, 0.0, 110.005)]);
    let e = &c.events[0];
    assert_eq!(
        (e.daily[0].distance_m, e.daily[0].bearing_deg),
        (None, None)
    );
    assert!((e.daily[1].bearing_deg.unwrap() - 90.0).abs() < 0.01);
    assert!((e.daily[1].distance_m.unwrap() - 556.0).abs() < 1.0);
    assert!((e.centroid.1 - 110.0025).abs() < 1e-9);
    assert_eq!(
        e.bbox,
        BBox {
            west: 110.0,
            south: 0.0,
            east: 110.005,
            north: 0.0
        }
    );
}

struct WestOf(f64);
impl CellSampler for WestOf {
    fn sample(&self, _: f64, lon: f64) -> Option<u8> {
        Some(u8::from(lon < self.0))
    }
}

#[test]
fn annotate_reports_peat_and_landcover_shares() {
    let (lat, lon) = centre();
    let mut c = one(&[det(0, lat, lon), det(1, lat, lon + 375.0 / 111_195.0)]);
    assert_eq!(c.events[0].footprint.len(), 2);
    assert_eq!(c.events[0].peat_pct, None);
    let s = WestOf(lon + 0.001);
    annotate(&mut c, Some(&s), Some(&s));
    assert_eq!(c.events[0].peat_pct, Some(50.0));
    assert_eq!(c.events[0].landcover_pct[&0], 50.0);
    assert_eq!(c.events[0].landcover_pct[&1], 50.0);
}
