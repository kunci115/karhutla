mod common;
use common::det;
use karhutla_core::geo::distance_m;
use karhutla_core::*;
use karhutla_events::*;

const LINK: SpaceTimeLinker = SpaceTimeLinker {
    radius_m: 1000.0,
    max_gap_minutes: 7200,
};

fn events(d: &[Detection]) -> usize {
    track(d, &LINK).events.len()
}

#[test]
fn default_linker_is_1km_5_days() {
    assert_eq!(SpaceTimeLinker::default(), LINK);
}

#[test]
fn radius_boundary() {
    // 0.008° ≈ 889 m, 0.01° ≈ 1112 m
    assert_eq!(events(&[det(0, 0.0, 110.0), det(0, 0.008, 110.0)]), 1);
    assert_eq!(events(&[det(0, 0.0, 110.0), det(0, 0.01, 110.0)]), 2);
}

#[test]
fn time_boundary() {
    assert_eq!(events(&[det(0, 0.0, 110.0), det(7200, 0.0, 110.0)]), 1);
    assert_eq!(events(&[det(0, 0.0, 110.0), det(7201, 0.0, 110.0)]), 2);
}

#[test]
fn chains_are_one_event() {
    let d = [
        det(0, 0.0, 110.0),
        det(10, 0.008, 110.0),
        det(20, 0.016, 110.0),
    ];
    let c = track(&d, &LINK);
    assert_eq!(c.events.len(), 1);
    assert_eq!(c.events[0].members, vec![0, 1, 2]);
    assert_eq!((c.events[0].first.0, c.events[0].last.0), (0, 20));
    assert_eq!(c.events[0].id, "197001010000-0-11000000-N");
}

#[test]
fn baselines() {
    let d = [
        det(1439, 0.0, 110.0),
        det(1440, 0.0, 110.0),
        det(1441, 0.0, 110.0),
    ];
    assert_eq!(track(&d, &SingletonLinker).events.len(), 3);
    assert_eq!(
        track(&d, &SameDayLinker { radius_m: 1000.0 }).events.len(),
        2
    );
    assert_eq!(events(&d), 1);
}

#[test]
fn empty_input() {
    let c = track(&[], &LINK);
    assert!(c.events.is_empty() && c.detections.is_empty() && c.event_of.is_empty());
}

fn random_points(n: usize) -> Vec<Detection> {
    let mut s = 42u64;
    let mut next = move || {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (s >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..n)
        .map(|_| {
            det(
                (next() * 43_200.0) as i64,
                -2.0 + next() * 0.15,
                113.0 + next() * 0.15,
            )
        })
        .collect()
}

#[test]
fn matches_brute_force() {
    let c = track(&random_points(2000), &LINK);
    let d = &c.detections;
    let mut parent: Vec<usize> = (0..d.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for i in 0..d.len() {
        for j in i + 1..d.len() {
            if (d[j].time.0 - d[i].time.0).abs() <= 7200
                && distance_m((d[i].lat, d[i].lon), (d[j].lat, d[j].lon)) <= 1000.0
            {
                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    for i in 0..d.len() {
        for j in i + 1..d.len() {
            let same = root(&mut parent, i) == root(&mut parent, j);
            assert_eq!(same, c.event_of[i] == c.event_of[j], "{i} {j}");
        }
    }
    assert!(c.events.len() > 1 && c.events.len() < d.len());
}

#[test]
fn input_order_and_thread_count_do_not_matter() {
    let a = random_points(3000);
    let b: Vec<_> = a.iter().rev().cloned().collect();
    let run = |threads: usize, d: &[Detection]| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| track(d, &LINK))
    };
    let one = run(1, &a);
    assert_eq!(one, run(8, &a));
    assert_eq!(one, run(8, &b));
}
