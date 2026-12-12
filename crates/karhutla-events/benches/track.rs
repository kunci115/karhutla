//! Tracking throughput on seeded synthetic hotspots.
use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use karhutla_core::*;
use karhutla_events::{track, SpaceTimeLinker};

/// Clusters of 50 detections over 90 days across an Indonesia-sized box.
fn synthetic(n: usize) -> Vec<Detection> {
    let mut state = 42u64;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        let (lat, lon, start) = (
            -8.0 + next() * 12.0,
            96.0 + next() * 44.0,
            next() * 90.0 * 1440.0,
        );
        for _ in 0..50.min(n - out.len()) {
            out.push(Detection {
                lat: lat + next() * 0.03,
                lon: lon + next() * 0.03,
                scan_km: 0.39,
                track_km: 0.36,
                time: UtcMinutes((start + next() * 5.0 * 1440.0) as i64),
                satellite: Satellite::SNpp,
                confidence: Confidence::Nominal,
                frp_mw: 5.0,
                day_night: DayNight::Day,
                kind: None,
            });
        }
    }
    out
}

fn bench(c: &mut Criterion) {
    let mut group = c.benchmark_group("track");
    group.sample_size(10);
    for n in [10_000, 100_000, 1_000_000] {
        let points = synthetic(n);
        group.throughput(Throughput::Elements(n as u64));
        for threads in [1, 4, 10] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            let id = BenchmarkId::new(format!("{threads}-threads"), n);
            group.bench_function(id, |b| {
                b.iter(|| pool.install(|| track(&points, &SpaceTimeLinker::default())))
            });
        }
    }
    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
