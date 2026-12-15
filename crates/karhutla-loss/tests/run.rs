use karhutla_loss::dist::{normal, stream};
use karhutla_loss::{run, Elt, EventLoss, Model, Settings};

/// `seasons` seasons of `per_season` events whose mean losses are lognormal.
fn synthetic(seasons: i32, per_season: usize, large_per_season: usize) -> Elt {
    let mut rng = stream(77, 0);
    let mut events = Vec::new();
    for s in 0..seasons {
        // Some seasons are much worse than others.
        let weight = 1.0 + 0.6 * f64::from(s % 5);
        for i in 0..per_season {
            let mean = weight * libm::exp(normal(&mut rng));
            events.push((
                format!("s{s}e{i}"),
                2000 + s,
                EventLoss {
                    mean,
                    sd: 0.5 * mean,
                    max: 10.0 * mean,
                },
            ));
        }
    }
    Elt::build(events, 2000..=2000 + seasons - 1, large_per_season).unwrap()
}

fn settings(model: Model, years: usize) -> Settings {
    Settings {
        years,
        seed: 3,
        model,
        periods: vec![2.0, 5.0, 10.0, 20.0, 100.0],
        reps: 300,
        years_b: 2000,
    }
}

#[test]
fn interval_contains_the_point_estimate_for_periods_within_the_record() {
    let out = run(synthetic(14, 400, 50), &settings(Model::Resample, 20_000));
    for (point, interval) in out.curves.iter().zip(&out.intervals) {
        if point.period > 14.0 {
            continue;
        }
        let i = interval.expect("an interval within the record");
        assert!(
            i.aep_lo <= point.aep && point.aep <= i.aep_hi,
            "{point:?} {i:?}"
        );
        assert!(i.oep_lo <= i.oep_hi && i.aep_lo <= i.aep_hi, "{i:?}");
    }
}

#[test]
fn resample_has_no_interval_beyond_the_record() {
    let out = run(synthetic(14, 100, 50), &settings(Model::Resample, 2000));
    let beyond: Vec<bool> = out.curves.iter().map(|c| c.beyond_record).collect();
    assert_eq!(beyond, [false, false, false, true, true]);
    for (c, i) in out.curves.iter().zip(&out.intervals) {
        assert_eq!(i.is_some(), !c.beyond_record, "{c:?}");
    }
}

#[test]
fn parametric_gives_an_interval_beyond_the_record() {
    let out = run(synthetic(14, 400, 50), &settings(Model::Parametric, 5000));
    assert_eq!(out.tail_fitted, Some(true));
    for (c, i) in out.curves.iter().zip(&out.intervals) {
        let i = i.expect("every period has an interval");
        assert!(0.0 < i.aep_lo && i.aep_lo <= i.aep_hi, "{c:?} {i:?}");
    }
    // A longer period is not cheaper.
    assert!(out.curves[4].aep >= out.curves[0].aep);
}

#[test]
fn condensing_matches_full_simulation_within_tolerance() {
    // With 12 seasons the curve is a staircase of 12 steps. Periods that fall
    // exactly on an edge (2 years: 6 of 12) flip between two steps with the
    // random draws, so the comparison uses periods in the middle of a step.
    let mut s = settings(Model::Resample, 10_000);
    s.periods = vec![5.0, 10.0];
    let full = run(synthetic(12, 3000, usize::MAX), &s);
    let condensed = run(synthetic(12, 3000, 100), &s);
    assert!(condensed.elt.large.len() < full.elt.large.len() / 10);
    // Measured on 2026-12-15: the AAL differs by 1.2%, the AEP by 0.5% (5 years)
    // and 0.1% (10 years). The tolerance is 3%.
    let relative = |a: f64, b: f64| (a - b).abs() / b;
    assert!(
        relative(condensed.aal, full.aal) < 0.03,
        "{} {}",
        condensed.aal,
        full.aal
    );
    for (c, f) in condensed.curves.iter().zip(&full.curves) {
        assert!(relative(c.aep, f.aep) < 0.03, "{c:?} {f:?}");
    }
}

#[test]
fn run_is_identical_across_thread_counts() {
    for model in [Model::Resample, Model::Parametric] {
        let at = |threads| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap()
                .install(|| {
                    let o = run(synthetic(14, 200, 30), &settings(model, 3000));
                    format!("{:?} {:?} {:?} {}", o.ylt, o.curves, o.intervals, o.aal)
                })
        };
        assert_eq!(at(1), at(8), "{model:?}");
    }
}

#[test]
fn no_bootstrap_gives_no_interval() {
    for model in [Model::Resample, Model::Parametric] {
        let mut s = settings(model, 3000);
        s.reps = 0;
        let out = run(synthetic(14, 100, 30), &s);
        assert!(out.intervals.iter().all(Option::is_none), "{model:?}");
    }
}

#[test]
fn parametric_outcome_reports_its_fit_and_the_exact_mean() {
    let out = run(synthetic(14, 400, 50), &settings(Model::Parametric, 3000));
    let fit = out.fit.as_ref().expect("the parametric fit");
    assert!(fit.frequency.mean > 0.0 && fit.tail.is_some());
    let exact: f64 = out.elt.rows.iter().map(|r| r.mean * r.rate).sum();
    assert!((out.aal_exact - exact).abs() < 1e-9 * exact);
    let resample = run(synthetic(14, 400, 50), &settings(Model::Resample, 3000));
    assert!(resample.fit.is_none());
}
