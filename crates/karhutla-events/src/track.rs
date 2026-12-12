use crate::{grid, Linker};
use karhutla_core::geo::{chord_m, dist2, unit_xyz_m};
use karhutla_core::{canonical_cmp, BBox, Catalog, Detection, Event};
use rayon::prelude::*;
use std::collections::BTreeMap;

/// Edges are searched in parallel one block at a time to bound memory.
const BLOCK: usize = 8192;

/// Group detections into events. Input order does not affect the result.
pub fn track(detections: &[Detection], linker: &dyn Linker) -> Catalog {
    let mut detections = detections.to_vec();
    detections.sort_by(canonical_cmp);
    let roots = components(&detections, linker);

    // Roots are the smallest member index, so first appearance orders events.
    let mut event_of = vec![0; detections.len()];
    let mut members: Vec<Vec<usize>> = Vec::new();
    for (i, &r) in roots.iter().enumerate() {
        if r == i {
            event_of[i] = members.len();
            members.push(vec![i]);
        } else {
            event_of[i] = event_of[r];
            members[event_of[r]].push(i);
        }
    }
    let events = members
        .into_par_iter()
        .map(|m| new_event(&detections, m))
        .collect();
    Catalog {
        detections,
        event_of,
        events,
    }
}

fn components(d: &[Detection], linker: &dyn Linker) -> Vec<usize> {
    let limit = chord_m(linker.radius_m());
    let side = limit.max(1.0);
    let gap = linker.max_gap_minutes();
    let xyz: Vec<[f64; 3]> = d.par_iter().map(|d| unit_xyz_m(d.lat, d.lon)).collect();

    // Indices go in ascending, so every bucket is sorted by time.
    let mut buckets: BTreeMap<grid::Key, Vec<usize>> = BTreeMap::new();
    for (i, p) in xyz.iter().enumerate() {
        buckets.entry(grid::key(*p, side)).or_default().push(i);
    }

    let neighbours = |i: usize| -> Vec<usize> {
        let mut found = Vec::new();
        for k in grid::around(grid::key(xyz[i], side)) {
            let Some(bucket) = buckets.get(&k) else {
                continue;
            };
            let start = bucket.partition_point(|&j| j <= i);
            for &j in &bucket[start..] {
                if d[j].time.0 - d[i].time.0 > gap {
                    break;
                }
                if dist2(xyz[i], xyz[j]) <= limit * limit && linker.linked(&d[i], &d[j]) {
                    found.push(j);
                }
            }
        }
        found
    };

    let mut parent: Vec<usize> = (0..d.len()).collect();
    for start in (0..d.len()).step_by(BLOCK) {
        let block: Vec<Vec<usize>> = (start..d.len().min(start + BLOCK))
            .into_par_iter()
            .map(neighbours)
            .collect();
        for (offset, found) in block.into_iter().enumerate() {
            for j in found {
                let (a, b) = (root(&mut parent, start + offset), root(&mut parent, j));
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    (0..d.len()).map(|i| root(&mut parent, i)).collect()
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

fn new_event(d: &[Detection], members: Vec<usize>) -> Event {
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
    Event {
        id,
        first: first.time,
        last: last.time,
        centroid: (first.lat, first.lon),
        bbox: BBox {
            west: first.lon,
            south: first.lat,
            east: first.lon,
            north: first.lat,
        },
        footprint: Vec::new(),
        footprint_area_ha: 0.0,
        frp_total_mw: 0.0,
        frp_max_mw: 0.0,
        daily: Vec::new(),
        peat_pct: None,
        landcover_pct: BTreeMap::new(),
        members,
    }
}
