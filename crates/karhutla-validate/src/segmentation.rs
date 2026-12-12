use crate::RefPixel;
use karhutla_core::geo::{chord_m, dist2, unit_xyz_m};
use karhutla_core::{Catalog, Detection};
use karhutla_events::{track, SpaceTimeLinker};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Key = (i64, i64, i64);

/// The nearest reference pixel within `max_m` and `max_days` of each detection.
/// Ties go to the smaller day difference, then the smaller event id.
pub fn match_detections(
    d: &[Detection],
    refs: &[RefPixel],
    max_m: f64,
    max_days: i64,
) -> Vec<Option<String>> {
    let limit = chord_m(max_m);
    let side = limit.max(1.0);
    let key = |p: [f64; 3]| {
        (
            (p[0] / side).floor() as i64,
            (p[1] / side).floor() as i64,
            (p[2] / side).floor() as i64,
        )
    };
    let mut buckets: BTreeMap<Key, Vec<([f64; 3], &RefPixel)>> = BTreeMap::new();
    for r in refs {
        let p = unit_xyz_m(r.lat, r.lon);
        buckets.entry(key(p)).or_default().push((p, r));
    }
    d.iter()
        .map(|d| {
            let p = unit_xyz_m(d.lat, d.lon);
            let k = key(p);
            let mut found: Option<(f64, i64, &str)> = None;
            for x in -1..=1 {
                for y in -1..=1 {
                    for z in -1..=1 {
                        let Some(bucket) = buckets.get(&(k.0 + x, k.1 + y, k.2 + z)) else {
                            continue;
                        };
                        for (q, r) in bucket {
                            let dist = dist2(p, *q);
                            let days = (d.time.day() - r.day).abs();
                            if dist > limit * limit || days > max_days {
                                continue;
                            }
                            let candidate = (dist, days, r.event.as_str());
                            let better = found.is_none_or(|b| {
                                candidate
                                    .0
                                    .total_cmp(&b.0)
                                    .then((candidate.1, candidate.2).cmp(&(b.1, b.2)))
                                    .is_lt()
                            });
                            if better {
                                found = Some(candidate);
                            }
                        }
                    }
                }
            }
            found.map(|(_, _, event)| event.to_string())
        })
        .collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct SegmentationScore {
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
    /// Mean number of predicted events per reference event.
    pub split: f64,
    /// Mean number of reference events per predicted event.
    pub merge: f64,
    pub matched: usize,
    pub unmatched: usize,
    pub median_start_diff_days: f64,
}

fn pairs(n: usize) -> f64 {
    n as f64 * (n as f64 - 1.0) / 2.0
}

fn ratio(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        0.0
    } else {
        a / b
    }
}

/// Unmatched detections are counted but excluded from the scores.
pub fn score_segmentation(
    catalog: &Catalog,
    refs: &[RefPixel],
    matches: &[Option<String>],
) -> SegmentationScore {
    let mut joint: BTreeMap<(usize, &str), usize> = BTreeMap::new();
    for (&event, m) in catalog.event_of.iter().zip(matches) {
        if let Some(reference) = m {
            *joint.entry((event, reference.as_str())).or_default() += 1;
        }
    }
    let mut predicted: BTreeMap<usize, usize> = BTreeMap::new();
    let mut reference: BTreeMap<&str, usize> = BTreeMap::new();
    for (&(p, r), &n) in &joint {
        *predicted.entry(p).or_default() += n;
        *reference.entry(r).or_default() += n;
    }
    let both: f64 = joint.values().map(|&n| pairs(n)).sum();
    let precision = ratio(both, predicted.values().map(|&n| pairs(n)).sum());
    let recall = ratio(both, reference.values().map(|&n| pairs(n)).sum());

    let mut start: BTreeMap<&str, i64> = BTreeMap::new();
    for r in refs {
        let e = start.entry(r.event.as_str()).or_insert(r.day);
        *e = (*e).min(r.day);
    }
    let compared: BTreeSet<(usize, &str)> = joint.keys().copied().collect();
    let mut diffs: Vec<i64> = compared
        .iter()
        .filter_map(|&(p, r)| {
            start
                .get(r)
                .map(|&s| (catalog.events[p].first.day() - s).abs())
        })
        .collect();
    diffs.sort_unstable();
    let median = match diffs.len() {
        0 => 0.0,
        n => (diffs[(n - 1) / 2] + diffs[n / 2]) as f64 / 2.0,
    };

    let matched = matches.iter().filter(|m| m.is_some()).count();
    SegmentationScore {
        precision,
        recall,
        f1: ratio(2.0 * precision * recall, precision + recall),
        split: ratio(joint.len() as f64, reference.len() as f64),
        merge: ratio(joint.len() as f64, predicted.len() as f64),
        matched,
        unmatched: matches.len() - matched,
        median_start_diff_days: median,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SweepRow {
    pub radius_m: f64,
    pub gap_days: i64,
    pub score: SegmentationScore,
    /// Detections in the largest event; watches for chain merging.
    pub largest_event: usize,
}

/// Score every radius and gap combination. Matching uses 1 km and 3 days.
pub fn sweep(
    d: &[Detection],
    refs: &[RefPixel],
    radii_m: &[f64],
    gaps_days: &[i64],
) -> Vec<SweepRow> {
    let mut d = d.to_vec();
    d.sort_by(karhutla_core::canonical_cmp);
    let matches = match_detections(&d, refs, 1000.0, 3);
    let mut rows = Vec::new();
    for &radius_m in radii_m {
        for &gap_days in gaps_days {
            let linker = SpaceTimeLinker {
                radius_m,
                max_gap_minutes: gap_days * 1440,
            };
            let catalog = track(&d, &linker);
            rows.push(SweepRow {
                radius_m,
                gap_days,
                score: score_segmentation(&catalog, refs, &matches),
                largest_event: catalog
                    .events
                    .iter()
                    .map(|e| e.members.len())
                    .max()
                    .unwrap_or(0),
            });
        }
    }
    rows
}

/// Highest F1; ties go to the smaller radius, then the smaller gap.
pub fn best(rows: &[SweepRow]) -> Option<&SweepRow> {
    rows.iter().min_by(|a, b| {
        b.score
            .f1
            .total_cmp(&a.score.f1)
            .then(a.radius_m.total_cmp(&b.radius_m))
            .then(a.gap_days.cmp(&b.gap_days))
    })
}
