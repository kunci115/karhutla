use karhutla_loss::{simulate_resample, Elt, EventLoss, Ylt};

fn ev(id: &str, year: i32, mean: f64, sd: f64) -> (String, i32, EventLoss) {
    (
        id.into(),
        year,
        EventLoss {
            mean,
            sd,
            max: mean * 4.0 + 1.0,
        },
    )
}

fn on_threads(n: usize, elt: &Elt, years: usize, seed: u64) -> Ylt {
    rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .build()
        .unwrap()
        .install(|| simulate_resample(elt, years, seed))
}

#[test]
fn one_season_one_event_fixed_loss_gives_that_loss_every_year() {
    let elt = Elt::build(vec![ev("a", 2012, 10.0, 0.0)], 2012..=2012, 5).unwrap();
    let ylt = simulate_resample(&elt, 1000, 1);
    assert_eq!(ylt.years.len(), 1000);
    assert!(ylt
        .years
        .iter()
        .all(|y| y.n_large == 1 && y.max_event == 10.0 && y.total == 10.0));
}

#[test]
fn average_total_converges_to_the_mean_season_total() {
    // Season totals 10, 20 and 55 (the last with a small event of 5 whose loss
    // varies); the mean is 85/3 and the spread of one year is about 19.3.
    let elt = Elt::build(
        vec![
            ev("a", 2012, 10.0, 0.0),
            ev("b", 2013, 20.0, 0.0),
            ev("c", 2014, 50.0, 0.0),
            ev("s", 2014, 5.0, 1.0),
        ],
        2012..=2014,
        1,
    )
    .unwrap();
    assert_eq!(elt.large, [0, 1, 2]);
    // The number of years is rounded up to a multiple of the 3 seasons.
    let ylt = simulate_resample(&elt, 200_000, 3);
    let n = ylt.years.len();
    assert_eq!(n, 200_001);
    let mean = ylt.years.iter().map(|y| y.total).sum::<f64>() / n as f64;
    let se = 20.0 / (n as f64).sqrt();
    assert!((mean - 85.0 / 3.0).abs() < 4.0 * se, "{mean}");
    let biggest = ylt.years.iter().map(|y| y.max_event).fold(0.0, f64::max);
    assert_eq!(biggest, 50.0);
}

#[test]
fn result_is_identical_for_one_and_many_threads() {
    let events: Vec<_> = (0..300)
        .map(|i| ev(&format!("e{i}"), 2010 + i % 5, 1.0 + f64::from(i), 3.0))
        .collect();
    let elt = Elt::build(events, 2010..=2014, 20).unwrap();
    // More years than one chunk, so that chunks are spread over threads.
    let one = on_threads(1, &elt, 5000, 9);
    assert_eq!(one, on_threads(8, &elt, 5000, 9));
    assert_eq!(one, on_threads(3, &elt, 5000, 9));
}

#[test]
fn same_seed_same_result_other_seed_different() {
    let events: Vec<_> = (0..50)
        .map(|i| ev(&format!("e{i}"), 2010 + i % 5, 1.0 + f64::from(i), 3.0))
        .collect();
    let elt = Elt::build(events, 2010..=2014, 5).unwrap();
    assert_eq!(
        simulate_resample(&elt, 500, 1),
        simulate_resample(&elt, 500, 1)
    );
    assert_ne!(
        simulate_resample(&elt, 500, 1),
        simulate_resample(&elt, 500, 2)
    );
}

#[test]
fn years_zero_returns_an_empty_table() {
    let elt = Elt::build(vec![ev("a", 2012, 10.0, 0.0)], 2012..=2012, 5).unwrap();
    assert!(simulate_resample(&elt, 0, 1).years.is_empty());
}

#[test]
fn a_record_without_any_loss_gives_zero_years() {
    let elt = Elt::build(vec![ev("a", 2012, 0.0, 0.0)], 2012..=2013, 5).unwrap();
    let ylt = simulate_resample(&elt, 10, 1);
    assert!(ylt.years.iter().all(|y| y.total == 0.0 && y.n_large == 0));
}

#[test]
fn every_season_is_replayed_the_same_number_of_times() {
    let events: Vec<_> = (0..14)
        .map(|i| ev(&format!("e{i}"), 2000 + i, 10.0 * f64::from(i + 1), 0.0))
        .collect();
    let elt = Elt::build(events, 2000..=2013, 20).unwrap();
    // 14 seasons, 100,000 years rounded up to 100,002 = 7,143 of each.
    let ylt = simulate_resample(&elt, 100_000, 1);
    assert_eq!(ylt.years.len(), 100_002);
    for i in 1..=14 {
        let n = ylt
            .years
            .iter()
            .filter(|y| y.total == 10.0 * f64::from(i))
            .count();
        assert_eq!(n, 7143, "season {i}");
    }
}

#[test]
fn curves_on_the_edge_of_a_step_do_not_depend_on_the_seed() {
    // With fixed losses nothing is random but the order of the seasons.
    let events: Vec<_> = (0..14)
        .map(|i| ev(&format!("e{i}"), 2000 + i, 10.0 * f64::from(i + 1), 0.0))
        .collect();
    let elt = Elt::build(events, 2000..=2013, 20).unwrap();
    let at = |seed| {
        let ylt = simulate_resample(&elt, 100_000, seed);
        karhutla_loss::curves(&ylt, &[2.0, 14.0], 14)
            .iter()
            .map(|c| c.aep)
            .collect::<Vec<_>>()
    };
    let reference = at(1);
    for seed in 2..8 {
        assert_eq!(at(seed), reference, "seed {seed}");
    }
    // Periods are 2 and 14. Midway between the 7th and 8th season at 2 years
    // (the median of 14 seasons), and just under the worst season (140) at 14.
    assert!((reference[0] - 75.0).abs() < 0.1, "{reference:?}");
    assert!(
        reference[1] > 139.0 && reference[1] <= 140.0,
        "{reference:?}"
    );
}
