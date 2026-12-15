//! Method 2: a frequency and severity model fitted to the large events.
use crate::simulate::{by_chunks, small_part};
use crate::{dist, Elt, YearRow, Ylt};

/// Events per season: negative binomial with this mean and dispersion `k`
/// (variance `mean + mean² / k`); infinite `k` is a Poisson.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frequency {
    pub mean: f64,
    pub dispersion: f64,
}

/// Generalised Pareto tail of the event losses above `threshold`, which
/// `exceed_prob` of the events pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tail {
    pub threshold: f64,
    pub shape: f64,
    pub scale: f64,
    pub exceed_prob: f64,
}

/// Fitted by the method of moments. Counts with no excess spread, or a single
/// season, give a Poisson.
pub fn fit_frequency(counts: &[usize]) -> Frequency {
    let n = counts.len();
    if n == 0 {
        return Frequency {
            mean: 0.0,
            dispersion: f64::INFINITY,
        };
    }
    let mean = counts.iter().sum::<usize>() as f64 / n as f64;
    let variance = if n > 1 {
        counts
            .iter()
            .map(|&c| (c as f64 - mean) * (c as f64 - mean))
            .sum::<f64>()
            / (n - 1) as f64
    } else {
        0.0
    };
    let dispersion = if variance > mean {
        mean * mean / (variance - mean)
    } else {
        f64::INFINITY
    };
    Frequency { mean, dispersion }
}

/// Fits the excesses over the 75th percentile with probability-weighted
/// moments, which have a closed form. `None` with fewer than 30 excesses, or
/// when the moments give no valid tail.
pub fn fit_tail(losses: &[f64]) -> Option<Tail> {
    const MIN_EXCESSES: usize = 30;
    let mut sorted: Vec<f64> = losses.iter().copied().filter(|l| l.is_finite()).collect();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    if n == 0 {
        return None;
    }
    let first_above = ((n as f64) * 0.75) as usize;
    let threshold = sorted[first_above.min(n - 1)];
    let excess: Vec<f64> = sorted
        .iter()
        .filter(|&&l| l > threshold)
        .map(|l| l - threshold)
        .collect();
    let m = excess.len();
    if m < MIN_EXCESSES {
        return None;
    }
    let a0 = excess.iter().sum::<f64>() / m as f64;
    // E[X (1 - F)], with the rank of each excess for F.
    let a1 = excess
        .iter()
        .enumerate()
        .map(|(i, y)| y * (m - 1 - i) as f64 / (m - 1) as f64)
        .sum::<f64>()
        / m as f64;
    let d = a0 - 2.0 * a1;
    if d == 0.0 || !d.is_finite() {
        return None;
    }
    let shape = (2.0 - a0 / d).min(0.9);
    let scale = 2.0 * a0 * a1 / d;
    if scale <= 0.0 || !scale.is_finite() {
        return None;
    }
    Some(Tail {
        threshold,
        shape,
        scale,
        exceed_prob: m as f64 / n as f64,
    })
}

/// The fitted model. `body` holds `(mean, sd, max)` of the events below the
/// tail threshold, drawn uniformly; `small` is the condensed loss per season.
#[derive(Debug, Clone)]
pub struct Parametric {
    pub frequency: Frequency,
    pub body: Vec<(f64, f64, f64)>,
    pub tail: Option<Tail>,
    pub small: Vec<(f64, f64)>,
}

impl Parametric {
    pub fn fit(elt: &Elt) -> Self {
        let all: Vec<usize> = (0..elt.seasons.len()).collect();
        Self::fit_seasons(elt, &all)
    }

    /// Fitted to the listed seasons, which may repeat (a bootstrap sample).
    pub fn fit_seasons(elt: &Elt, seasons: &[usize]) -> Self {
        let mut by_season: Vec<Vec<usize>> = vec![Vec::new(); elt.seasons.len()];
        for &i in &elt.large {
            by_season[elt.season_index(elt.rows[i].year)].push(i);
        }
        let counts: Vec<usize> = seasons.iter().map(|&s| by_season[s].len()).collect();
        let events: Vec<&crate::EltRow> = seasons
            .iter()
            .flat_map(|&s| by_season[s].iter().map(|&i| &elt.rows[i]))
            .collect();
        let means: Vec<f64> = events.iter().map(|r| r.mean).collect();
        let tail = fit_tail(&means);
        let body = events
            .iter()
            .filter(|r| tail.is_none_or(|t| r.mean <= t.threshold))
            .map(|r| (r.mean, r.sd, r.max))
            .collect();
        Self {
            frequency: fit_frequency(&counts),
            body,
            tail,
            small: seasons.iter().map(|&s| elt.small[s]).collect(),
        }
    }
}

/// Simulated years from the fitted model. A year has a negative binomial
/// number of large events, each from the body or, with the tail probability,
/// from the Pareto tail; the condensed small loss of a season drawn uniformly
/// comes on top.
pub fn simulate_parametric(p: &Parametric, years: usize, seed: u64) -> Ylt {
    let seasons = p.small.len().max(1);
    by_chunks(years, seed, |_, rng| {
        let count = dist::neg_binomial(rng, p.frequency.mean, p.frequency.dispersion);
        let (mut max_event, mut total) = (0.0f64, 0.0);
        for _ in 0..count {
            let from_tail = p.tail.filter(|t| rng.next_f64() < t.exceed_prob);
            let loss = match from_tail {
                Some(t) => t.threshold + dist::gpd_quantile(rng.next_f64(), t.shape, t.scale),
                None if p.body.is_empty() => 0.0,
                None => {
                    let k = ((rng.next_f64() * p.body.len() as f64) as usize).min(p.body.len() - 1);
                    let (mean, sd, max) = p.body[k];
                    dist::beta_mean_sd(rng, mean, sd, max)
                }
            };
            max_event = max_event.max(loss);
            total += loss;
        }
        let s = ((rng.next_f64() * seasons as f64) as usize).min(seasons - 1);
        total += p.small.get(s).map_or(0.0, |&small| small_part(rng, small));
        YearRow {
            n_large: count as u32,
            max_event,
            total,
        }
    })
}
