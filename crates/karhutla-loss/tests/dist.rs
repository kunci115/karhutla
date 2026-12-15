use karhutla_hazard::SplitMix64;
use karhutla_loss::dist::*;

const N: usize = 200_000;

fn mean_var(xs: &[f64]) -> (f64, f64) {
    let m = xs.iter().sum::<f64>() / xs.len() as f64;
    let v = xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / xs.len() as f64;
    (m, v)
}

#[test]
fn streams_differ_by_index_and_repeat_for_same_pair() {
    let first = |seed, index| stream(seed, index).next_u64();
    assert_eq!(first(1, 0), first(1, 0));
    assert_ne!(first(1, 0), first(1, 1));
    assert_ne!(first(1, 0), first(2, 0));
    // Neighbouring streams are not shifted copies of each other.
    let mut a = stream(7, 0);
    let mut b = stream(7, 1);
    let xs: Vec<u64> = (0..64).map(|_| a.next_u64()).collect();
    let ys: Vec<u64> = (0..64).map(|_| b.next_u64()).collect();
    assert!(xs.iter().all(|x| !ys.contains(x)));
}

#[test]
fn normal_has_mean_0_sd_1() {
    let mut r = SplitMix64(1);
    let xs: Vec<f64> = (0..N).map(|_| normal(&mut r)).collect();
    let (m, v) = mean_var(&xs);
    assert!(m.abs() < 4.0 / (N as f64).sqrt(), "{m}");
    assert!((v.sqrt() - 1.0).abs() < 0.02, "{v}");
}

#[test]
fn gamma_mean_equals_shape() {
    for shape in [0.5, 2.0, 9.0] {
        let mut r = SplitMix64(2);
        let xs: Vec<f64> = (0..N).map(|_| gamma(&mut r, shape)).collect();
        let (m, v) = mean_var(&xs);
        let se = (shape / N as f64).sqrt();
        assert!((m - shape).abs() < 4.0 * se, "shape {shape}: mean {m}");
        assert!((v / shape - 1.0).abs() < 0.05, "shape {shape}: var {v}");
    }
}

#[test]
fn beta_stays_in_range_and_matches_moments() {
    let mut r = SplitMix64(3);
    let xs: Vec<f64> = (0..N)
        .map(|_| beta_mean_sd(&mut r, 30.0, 10.0, 100.0))
        .collect();
    assert!(xs.iter().all(|&x| (0.0..=100.0).contains(&x)));
    let (m, v) = mean_var(&xs);
    assert!((m - 30.0).abs() < 0.15, "{m}");
    assert!((v.sqrt() - 10.0).abs() < 0.2, "{v}");
}

#[test]
fn beta_degenerate_cases_return_the_mean() {
    let mut r = SplitMix64(4);
    assert_eq!(beta_mean_sd(&mut r, 30.0, 0.0, 100.0), 30.0);
    assert_eq!(beta_mean_sd(&mut r, 0.0, 5.0, 100.0), 0.0);
    assert_eq!(beta_mean_sd(&mut r, 100.0, 5.0, 100.0), 100.0);
    assert_eq!(beta_mean_sd(&mut r, 30.0, 10.0, 0.0), 30.0);
}

#[test]
fn neg_binomial_matches_mean_and_variance() {
    let (mean, k) = (8.0, 2.0);
    let mut r = SplitMix64(5);
    let xs: Vec<f64> = (0..N)
        .map(|_| neg_binomial(&mut r, mean, k) as f64)
        .collect();
    let (m, v) = mean_var(&xs);
    let expected = mean + mean * mean / k;
    assert!((m - mean).abs() < 4.0 * (expected / N as f64).sqrt(), "{m}");
    assert!((v / expected - 1.0).abs() < 0.06, "{v} against {expected}");
    // An infinite dispersion is a Poisson.
    let ys: Vec<f64> = (0..N)
        .map(|_| neg_binomial(&mut r, mean, f64::INFINITY) as f64)
        .collect();
    let (m, v) = mean_var(&ys);
    assert!(
        (m - mean).abs() < 0.05 && (v / mean - 1.0).abs() < 0.05,
        "{m} {v}"
    );
}

#[test]
fn poisson_matches_mean_for_small_and_large_lambda() {
    for lambda in [3.0, 400.0] {
        let mut r = SplitMix64(6);
        let xs: Vec<f64> = (0..N).map(|_| poisson(&mut r, lambda) as f64).collect();
        let (m, v) = mean_var(&xs);
        assert!(
            (m - lambda).abs() < 4.0 * (lambda / N as f64).sqrt(),
            "{lambda}: {m}"
        );
        assert!((v / lambda - 1.0).abs() < 0.05, "{lambda}: {v}");
    }
    assert_eq!(poisson(&mut SplitMix64(1), 0.0), 0);
}

#[test]
fn gpd_quantile_matches_closed_form() {
    let u = 0.9_f64;
    let with_shape = 5.0 / 0.2 * (libm::pow(1.0 - u, -0.2) - 1.0);
    assert!((gpd_quantile(u, 0.2, 5.0) - with_shape).abs() < 1e-9);
    let exponential = -5.0 * libm::log(1.0 - u);
    assert!((gpd_quantile(u, 0.0, 5.0) - exponential).abs() < 1e-9);
    assert_eq!(gpd_quantile(0.0, 0.2, 5.0), 0.0);
}

#[test]
fn alias_frequencies_match_weights() {
    let a = Alias::new(&[1.0, 3.0, 6.0, 0.0]);
    let mut r = SplitMix64(7);
    let mut counts = [0usize; 4];
    for _ in 0..N {
        counts[a.sample(&mut r)] += 1;
    }
    assert_eq!(counts[3], 0);
    for (c, w) in counts.iter().zip([0.1, 0.3, 0.6]) {
        let share = *c as f64 / N as f64;
        assert!(
            (share - w).abs() < 4.0 * (w * (1.0 - w) / N as f64).sqrt(),
            "{share} {w}"
        );
    }
}

#[test]
fn beta_with_too_large_a_deviation_keeps_the_mean_and_the_range() {
    // No Beta has mean 30 and deviation 60 on [0, 100]; the nearest one has the
    // largest possible spread: nearly all or nothing, with the right mean.
    let mut r = SplitMix64(8);
    let xs: Vec<f64> = (0..N)
        .map(|_| beta_mean_sd(&mut r, 99.0, 30.0, 100.0))
        .collect();
    assert!(xs.iter().all(|&x| (0.0..=100.0).contains(&x)));
    let (m, v) = mean_var(&xs);
    assert!((m - 99.0).abs() < 0.3, "{m}");
    assert!(v.sqrt() > 5.0, "not a point mass: {v}");
}
