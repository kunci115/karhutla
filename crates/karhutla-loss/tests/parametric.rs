use karhutla_hazard::SplitMix64;
use karhutla_loss::dist::{gpd_quantile, neg_binomial, poisson};
use karhutla_loss::{
    fit_frequency, fit_tail, simulate_parametric, Elt, EventLoss, Frequency, Parametric, Tail,
};

fn counts(n: usize, draw: impl Fn(&mut SplitMix64) -> u64) -> Vec<usize> {
    let mut rng = SplitMix64(11);
    (0..n).map(|_| draw(&mut rng) as usize).collect()
}

#[test]
fn frequency_fit_recovers_poisson_and_overdispersed_counts() {
    let p = fit_frequency(&counts(20_000, |r| poisson(r, 20.0)));
    assert!((p.mean - 20.0).abs() < 0.2, "{p:?}");
    assert!(p.dispersion > 100.0, "{p:?}");
    let nb = fit_frequency(&counts(20_000, |r| neg_binomial(r, 20.0, 4.0)));
    assert!((nb.mean - 20.0).abs() < 0.4, "{nb:?}");
    assert!((nb.dispersion / 4.0 - 1.0).abs() < 0.15, "{nb:?}");
    // Few seasons, no spread: a Poisson, and no division by zero.
    assert_eq!(fit_frequency(&[3, 3, 3]).dispersion, f64::INFINITY);
    assert_eq!(fit_frequency(&[]).mean, 0.0);
    assert_eq!(fit_frequency(&[5]).dispersion, f64::INFINITY);
}

fn gpd_sample(n: usize, shape: f64, scale: f64) -> Vec<f64> {
    let mut rng = SplitMix64(12);
    (0..n)
        .map(|_| gpd_quantile(rng.next_f64(), shape, scale))
        .collect()
}

#[test]
fn gpd_fit_recovers_known_parameters() {
    let tail = fit_tail(&gpd_sample(10_000, 0.2, 5.0)).unwrap();
    // Above a threshold u the excesses are a GPD with scale 5 + 0.2 u.
    let u = gpd_quantile(0.75, 0.2, 5.0);
    assert!((tail.threshold / u - 1.0).abs() < 0.05, "{tail:?}");
    assert!((tail.exceed_prob - 0.25).abs() < 0.01, "{tail:?}");
    assert!((tail.shape - 0.2).abs() < 0.06, "{tail:?}");
    assert!((tail.scale / (5.0 + 0.2 * u) - 1.0).abs() < 0.1, "{tail:?}");
    let exponential = fit_tail(&gpd_sample(10_000, 0.0, 5.0)).unwrap();
    assert!(exponential.shape.abs() < 0.06, "{exponential:?}");
}

#[test]
fn tail_is_not_fitted_with_fewer_than_30_exceedances() {
    assert!(fit_tail(&gpd_sample(100, 0.2, 5.0)).is_none());
    assert!(fit_tail(&[]).is_none());
    assert!(fit_tail(&gpd_sample(200, 0.2, 5.0)).is_some());
}

fn hand_built(frequency: Frequency, body: Vec<(f64, f64, f64)>, tail: Option<Tail>) -> Parametric {
    Parametric {
        frequency,
        body,
        tail,
        small: vec![(0.0, 0.0)],
    }
}

#[test]
fn single_event_rate_r_gives_oep_exceedance_one_minus_exp_minus_r() {
    let r = 0.5;
    let p = hand_built(
        Frequency {
            mean: r,
            dispersion: f64::INFINITY,
        },
        vec![(100.0, 0.0, 100.0)],
        None,
    );
    let n = 100_000;
    let ylt = simulate_parametric(&p, n, 4);
    let hit = ylt.years.iter().filter(|y| y.max_event >= 100.0).count() as f64 / n as f64;
    let expected = 1.0 - libm::exp(-r);
    let se = (expected * (1.0 - expected) / n as f64).sqrt();
    assert!(
        (hit - expected).abs() < 4.0 * se,
        "{hit} against {expected}"
    );
}

#[test]
fn compound_poisson_exponential_matches_the_closed_form() {
    let (lambda, mean_loss) = (3.0, 10.0);
    let tail = Tail {
        threshold: 0.0,
        shape: 0.0,
        scale: mean_loss,
        exceed_prob: 1.0,
    };
    let p = hand_built(
        Frequency {
            mean: lambda,
            dispersion: f64::INFINITY,
        },
        Vec::new(),
        Some(tail),
    );
    let n = 200_000;
    let ylt = simulate_parametric(&p, n, 5);
    let aal = ylt.years.iter().map(|y| y.total).sum::<f64>() / n as f64;
    // Variance of a year: lambda * E[X^2] = 3 * 200.
    let se = (lambda * 2.0 * mean_loss * mean_loss / n as f64).sqrt();
    assert!((aal - lambda * mean_loss).abs() < 4.0 * se, "{aal}");
    // P(largest event of a year >= 10) = 1 - exp(-lambda * exp(-1)).
    let expected = 1.0 - libm::exp(-lambda * libm::exp(-1.0));
    let hit = ylt.years.iter().filter(|y| y.max_event >= 10.0).count() as f64 / n as f64;
    let se = (expected * (1.0 - expected) / n as f64).sqrt();
    assert!(
        (hit - expected).abs() < 4.0 * se,
        "{hit} against {expected}"
    );
}

#[test]
fn identical_for_one_and_many_threads() {
    let events: Vec<_> = (0..400)
        .map(|i| {
            (
                format!("e{i}"),
                2010 + i % 8,
                EventLoss {
                    mean: 1.0 + f64::from(i) * 0.5,
                    sd: 2.0,
                    max: 1000.0,
                },
            )
        })
        .collect();
    let elt = Elt::build(events, 2010..=2017, 10).unwrap();
    let p = Parametric::fit(&elt);
    let run = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| simulate_parametric(&p, 5000, 6))
    };
    assert_eq!(run(1), run(8));
}

#[test]
fn fit_uses_the_large_events_and_counts_quiet_seasons() {
    let events: Vec<_> = (0..40)
        .map(|i| {
            (
                format!("e{i}"),
                2010 + i % 2,
                EventLoss {
                    mean: 10.0 + f64::from(i),
                    sd: 1.0,
                    max: 100.0,
                },
            )
        })
        .collect();
    // Four seasons, two of them empty: 20, 20, 0, 0 large events.
    let elt = Elt::build(events, 2010..=2013, 100).unwrap();
    let p = Parametric::fit(&elt);
    assert!((p.frequency.mean - 10.0).abs() < 1e-12, "{:?}", p.frequency);
    assert!(p.frequency.dispersion.is_finite());
    assert_eq!(p.small.len(), 4);
}
