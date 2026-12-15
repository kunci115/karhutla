//! Scale benchmark, run on request: `cargo test --release -p karhutla-loss
//! --test scale -- --ignored --nocapture`. It prints timings and checks only
//! that time grows about linearly, with generous bounds.
use karhutla_loss::{simulate_resample, Elt, EventLoss};
use std::time::Instant;

fn elt(events: usize, seasons: i32) -> Elt {
    let list = (0..events)
        .map(|i| {
            let mean = 1.0 + (i % 997) as f64;
            (
                format!("e{i}"),
                2000 + (i as i32) % seasons,
                EventLoss {
                    mean,
                    sd: 0.3 * mean,
                    max: 8.0 * mean,
                },
            )
        })
        .collect();
    Elt::build(list, 2000..=2000 + seasons - 1, 200).unwrap()
}

fn seconds(mut f: impl FnMut()) -> f64 {
    let start = Instant::now();
    f();
    start.elapsed().as_secs_f64()
}

#[test]
#[ignore]
fn time_grows_about_linearly() {
    let table = elt(200_000, 14);
    let small = seconds(|| drop(simulate_resample(&table, 20_000, 1)));
    let large = seconds(|| drop(simulate_resample(&table, 200_000, 1)));
    println!(
        "simulate: Y = 20,000 {small:.3} s; Y = 200,000 {large:.3} s; ratio {:.1}",
        large / small
    );
    assert!(
        large / small < 30.0,
        "ten times the years took {:.1} times as long",
        large / small
    );

    let few = seconds(|| drop(elt(100_000, 14)));
    let many = seconds(|| drop(elt(1_000_000, 14)));
    println!(
        "elt build: 100,000 events {few:.3} s; 1,000,000 events {many:.3} s; ratio {:.1}",
        many / few
    );
    assert!(
        many / few < 30.0,
        "ten times the events took {:.1} times as long",
        many / few
    );
}
