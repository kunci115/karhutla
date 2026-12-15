//! 95% percentile bootstrap intervals over the historical seasons.
use crate::curves::{at_period, sorted_descending};
use crate::{curves, dist, simulate_parametric, Elt, Parametric};
use rayon::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    pub oep_lo: f64,
    pub oep_hi: f64,
    pub aep_lo: f64,
    pub aep_hi: f64,
}

/// Value at fraction `p` of an ascending list, by linear interpolation.
fn percentile(ascending: &[f64], p: f64) -> f64 {
    let n = ascending.len();
    if n == 0 {
        return 0.0;
    }
    let pos = p * (n - 1) as f64;
    let (lo, hi) = (libm::floor(pos) as usize, libm::ceil(pos) as usize);
    ascending[lo] + (pos - libm::floor(pos)) * (ascending[hi] - ascending[lo])
}

/// Both ends, from `values` of one measure over all replicates.
fn ends(mut values: Vec<f64>) -> (f64, f64) {
    values.sort_by(f64::total_cmp);
    (percentile(&values, 0.025), percentile(&values, 0.975))
}

fn interval(oep: Vec<f64>, aep: Vec<f64>) -> Interval {
    let (oep_lo, oep_hi) = ends(oep);
    let (aep_lo, aep_hi) = ends(aep);
    Interval {
        oep_lo,
        oep_hi,
        aep_lo,
        aep_hi,
    }
}

fn draw_seasons(rng: &mut karhutla_hazard::SplitMix64, seasons: usize) -> Vec<usize> {
    (0..seasons)
        .map(|_| ((rng.next_f64() * seasons as f64) as usize).min(seasons - 1))
        .collect()
}

/// Method 1: resample the season totals (expected losses, without the
/// uncertainty of each event). A period longer than the record has no
/// interval.
pub fn season_interval(
    elt: &Elt,
    periods: &[f64],
    reps: usize,
    seed: u64,
) -> Vec<Option<Interval>> {
    let s = elt.seasons.len();
    let mut total: Vec<f64> = elt.small.iter().map(|x| x.0).collect();
    let mut biggest = vec![0.0f64; s];
    for &i in &elt.large {
        let r = &elt.rows[i];
        let k = elt.season_index(r.year);
        total[k] += r.mean;
        biggest[k] = biggest[k].max(r.mean);
    }
    let samples: Vec<(Vec<f64>, Vec<f64>)> = (0..reps)
        .into_par_iter()
        .map(|rep| {
            let mut rng = dist::stream(seed, rep as u64);
            let drawn = draw_seasons(&mut rng, s);
            let t = sorted_descending(drawn.iter().map(|&k| total[k]));
            let b = sorted_descending(drawn.iter().map(|&k| biggest[k]));
            let at = |v: &[f64]| -> Vec<f64> { periods.iter().map(|&p| at_period(v, p)).collect() };
            (at(&b), at(&t))
        })
        .collect();
    periods
        .iter()
        .enumerate()
        .map(|(j, &period)| {
            (period <= s as f64).then(|| {
                interval(
                    samples.iter().map(|x| x.0[j]).collect(),
                    samples.iter().map(|x| x.1[j]).collect(),
                )
            })
        })
        .collect()
}

/// Method 2: resample the seasons, refit the model on each sample and read the
/// curves from `years_b` simulated years.
pub fn parametric_interval(
    elt: &Elt,
    periods: &[f64],
    reps: usize,
    years_b: usize,
    seed: u64,
) -> Vec<Interval> {
    let s = elt.seasons.len();
    let samples: Vec<Vec<(f64, f64)>> = (0..reps)
        .into_par_iter()
        .map(|rep| {
            let mut rng = dist::stream(seed, rep as u64);
            let drawn = draw_seasons(&mut rng, s);
            let model = Parametric::fit_seasons(elt, &drawn);
            let ylt = simulate_parametric(&model, years_b, rng.next_u64());
            curves(&ylt, periods, s)
                .into_iter()
                .map(|c| (c.oep, c.aep))
                .collect()
        })
        .collect();
    (0..periods.len())
        .map(|j| {
            interval(
                samples.iter().map(|x| x[j].0).collect(),
                samples.iter().map(|x| x[j].1).collect(),
            )
        })
        .collect()
}
