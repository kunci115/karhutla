//! Simulated years.
use crate::{dist, Elt};

/// What one simulated year keeps: the number of large events, the largest of
/// them and the total, small events included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YearRow {
    pub n_large: u32,
    pub max_event: f64,
    pub total: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ylt {
    pub years: Vec<YearRow>,
}

/// Years per random stream. Fixed, so that results do not depend on the
/// number of threads.
pub const CHUNK: usize = 1024;

/// The condensed loss of the small events of a season: a Normal draw with the
/// season's summed mean and variance, never below zero.
pub(crate) fn small_part(rng: &mut karhutla_hazard::SplitMix64, season: (f64, f64)) -> f64 {
    if season.0 <= 0.0 {
        return 0.0;
    }
    let z = dist::normal(rng);
    (season.0 + z * libm::sqrt(season.1)).max(0.0)
}

/// Runs `year(index, rng)` for each simulated year in chunks, each with its own
/// stream.
pub(crate) fn by_chunks(
    years: usize,
    seed: u64,
    year: impl Fn(usize, &mut karhutla_hazard::SplitMix64) -> YearRow + Sync,
) -> Ylt {
    use rayon::prelude::*;
    let chunks = years.div_ceil(CHUNK);
    let parts: Vec<Vec<YearRow>> = (0..chunks)
        .into_par_iter()
        .map(|c| {
            let mut rng = dist::stream(seed, c as u64);
            let length = CHUNK.min(years - c * CHUNK);
            (0..length).map(|j| year(c * CHUNK + j, &mut rng)).collect()
        })
        .collect();
    Ylt {
        years: parts.into_iter().flatten().collect(),
    }
}

/// Each simulated year is a historical season: its large events keep company,
/// as in the record, and each loss is drawn around its mean. Every season is
/// replayed the same number of times, so the number of years is rounded up to a
/// multiple of the number of seasons. That keeps the curves from jumping with
/// the seed where a return period falls on the edge of a step.
pub fn simulate_resample(elt: &Elt, years: usize, seed: u64) -> Ylt {
    let mut by_season: Vec<Vec<usize>> = vec![Vec::new(); elt.seasons.len()];
    for &i in &elt.large {
        by_season[elt.season_index(elt.rows[i].year)].push(i);
    }
    let seasons = elt.seasons.len();
    let years = years.div_ceil(seasons) * seasons;
    by_chunks(years, seed, |index, rng| {
        let s = index % seasons;
        let (mut max_event, mut total) = (0.0f64, 0.0);
        for &i in &by_season[s] {
            let r = &elt.rows[i];
            let loss = dist::beta_mean_sd(rng, r.mean, r.sd, r.max);
            max_event = max_event.max(loss);
            total += loss;
        }
        total += small_part(rng, elt.small[s]);
        YearRow {
            n_large: by_season[s].len() as u32,
            max_event,
            total,
        }
    })
}
