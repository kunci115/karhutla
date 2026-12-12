use karhutla_core::geo::{
    bearing_deg, cell_center, cell_of, cell_x, cell_y, distance_m, Cell, CELL_HA, EARTH_RADIUS_M,
};
use karhutla_core::{BBox, Catalog, CellSampler, DailyShift, Detection, Event};
use std::collections::{BTreeMap, BTreeSet};

/// The containing cell plus every cell whose centre lies inside the
/// `scan_km` (east-west) × `track_km` (north-south) rectangle around the
/// detection. Swath orientation is ignored.
fn add_footprint(d: &Detection, out: &mut BTreeSet<Cell>) {
    let m_per_deg = EARTH_RADIUS_M * std::f64::consts::PI / 180.0;
    let dlat = d.track_km * 500.0 / m_per_deg;
    let dlon = d.scan_km * 500.0 / (m_per_deg * libm::cos(d.lat.to_radians()).max(0.01));
    out.insert(cell_of(d.lat, d.lon));
    for y in cell_y(d.lat - dlat)..=cell_y(d.lat + dlat) {
        for x in cell_x(d.lon - dlon)..=cell_x(d.lon + dlon) {
            let cell = Cell { y, x };
            let (lat, lon) = cell_center(cell);
            if (lat - d.lat).abs() <= dlat && (lon - d.lon).abs() <= dlon {
                out.insert(cell);
            }
        }
    }
}

fn centroid<'a>(d: impl Iterator<Item = &'a Detection>) -> (f64, f64) {
    let (mut lat, mut lon, mut n) = (0.0, 0.0, 0.0);
    for p in d {
        lat += p.lat;
        lon += p.lon;
        n += 1.0;
    }
    (lat / n, lon / n)
}

/// `members` must be non-empty, ascending indices into canonically sorted `d`.
pub(crate) fn summarise(d: &[Detection], members: Vec<usize>) -> Event {
    let first = &d[members[0]];
    let last = &d[members[members.len() - 1]];
    let (y, mo, day, h, mi) = first.time.parts();
    let e5 = |v: f64| (v * 1e5).round() as i64;
    let id = format!(
        "{y:04}{mo:02}{day:02}{h:02}{mi:02}-{}-{}-{}",
        e5(first.lat),
        e5(first.lon),
        first.satellite.code()
    );

    let mut bbox = BBox {
        west: first.lon,
        south: first.lat,
        east: first.lon,
        north: first.lat,
    };
    let mut cells = BTreeSet::new();
    let (mut total, mut max) = (0.0, f64::MIN);
    for &i in &members {
        let p = &d[i];
        bbox.west = bbox.west.min(p.lon);
        bbox.east = bbox.east.max(p.lon);
        bbox.south = bbox.south.min(p.lat);
        bbox.north = bbox.north.max(p.lat);
        total += p.frp_mw;
        max = f64::max(max, p.frp_mw);
        add_footprint(p, &mut cells);
    }

    let mut daily: Vec<DailyShift> = Vec::new();
    for group in members.chunk_by(|&a, &b| d[a].time.day() == d[b].time.day()) {
        let (lat, lon) = centroid(group.iter().map(|&i| &d[i]));
        let previous = daily.last().map(|p| (p.lat, p.lon));
        daily.push(DailyShift {
            day: d[group[0]].time.day(),
            lat,
            lon,
            distance_m: previous.map(|p| distance_m(p, (lat, lon))),
            bearing_deg: previous.map(|p| bearing_deg(p, (lat, lon))),
        });
    }

    Event {
        id,
        first: first.time,
        last: last.time,
        centroid: centroid(members.iter().map(|&i| &d[i])),
        bbox,
        footprint_area_ha: cells.len() as f64 * CELL_HA,
        footprint: cells.into_iter().collect(),
        frp_total_mw: total,
        frp_max_mw: max,
        daily,
        peat_pct: None,
        landcover_pct: BTreeMap::new(),
        members,
    }
}

/// Fill peat and land-cover shares from the footprint cell centres.
/// Cells where a sampler has no value are left out of the percentages.
pub fn annotate(
    catalog: &mut Catalog,
    peat: Option<&dyn CellSampler>,
    landcover: Option<&dyn CellSampler>,
) {
    for event in &mut catalog.events {
        let classes = |s: &dyn CellSampler| -> Vec<u8> {
            event
                .footprint
                .iter()
                .filter_map(|&c| {
                    let (lat, lon) = cell_center(c);
                    s.sample(lat, lon)
                })
                .collect()
        };
        event.peat_pct = peat.and_then(|s| {
            let v = classes(s);
            (!v.is_empty())
                .then(|| 100.0 * v.iter().filter(|&&c| c == 1).count() as f64 / v.len() as f64)
        });
        event.landcover_pct = BTreeMap::new();
        if let Some(s) = landcover {
            let v = classes(s);
            let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
            for c in &v {
                *counts.entry(*c).or_default() += 1;
            }
            event.landcover_pct = counts
                .into_iter()
                .map(|(k, n)| (k, 100.0 * n as f64 / v.len() as f64))
                .collect();
        }
    }
}
