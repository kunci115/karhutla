//! Fitting on past seasons, scoring later ones, and forecasting one day.
//!
//! The models form a ladder: each adds inputs to the one before. The first
//! knows only the distance to the fire, which is the reference the others must
//! beat.
use crate::fires::year_of;
use crate::{Candidate, Environment, Fires, Row, SpreadError, FEATURES};
use karhutla_core::UtcMinutes;
use karhutla_hazard::{bootstrap_skill, fit_logistic, predict, skill, ReliabilityBin, SplitMix64};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// Name of each level and how many of the features it uses.
const LEVELS: [(&str, usize); 5] = [
    ("distance", 2),
    ("nearby", 5),
    ("history", 7),
    ("peat", 8),
    ("wind", FEATURES.len()),
];
const RIDGES: [f64; 4] = [1e-4, 1.0, 100.0, 10000.0];
/// Share of the cells that did not burn that is kept for fitting.
const SAMPLE: f64 = 0.1;
/// Share of each day's candidates counted by the "captured" score.
const TOP: f64 = 0.05;
/// Days in a block of the bootstrap.
const BLOCK_DAYS: usize = 28;
/// A longer hole than any satellite outage so far: files are missing or cut.
const MAX_GAP_DAYS: i64 = 20;
const EDGES: [f64; 11] = [0.0, 0.01, 0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 0.9, 1.0];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Splits {
    pub fit: RangeInclusive<i32>,
    pub validation: RangeInclusive<i32>,
    pub test: RangeInclusive<i32>,
}

/// One model of the ladder. Skills are against the first level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Level {
    pub name: String,
    pub ridge: f64,
    pub coefficients: Vec<(String, f64)>,
    pub validation_skill: f64,
    pub brier: f64,
    pub log_loss: f64,
    pub skill: f64,
    /// 95% block-bootstrap interval of the skill.
    pub interval: (f64, f64),
    /// Share of the new hotspots in reach that fall in the 5% of each day's
    /// candidates given the highest probability.
    pub captured: f64,
}

/// The last level in one test year.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearScore {
    pub year: i32,
    pub days: usize,
    pub rows: usize,
    pub events: usize,
    pub skill: f64,
    pub captured: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub splits: Splits,
    pub first_year: i32,
    /// Hotspot cell-days of each year the model learned from, to tell whether a
    /// forecast is given the same history.
    pub history: Vec<(i32, u64)>,
    /// Candidate cells and those that burned, in the test years.
    pub rows: usize,
    pub events: usize,
    /// Share of all new hotspots that were within reach of the day before.
    pub reach: f64,
    pub levels: Vec<Level>,
    pub years: Vec<YearScore>,
    /// Of the last level over the test rows: mean probability and share burned.
    pub mean_forecast_and_rate: (f64, f64),
    pub reliability: Vec<ReliabilityBin>,
}

/// Rows kept for fitting: every one that burned and a seeded sample of the rest.
#[derive(Default)]
struct Sample {
    x: Vec<f64>,
    y: Vec<bool>,
}

impl Sample {
    fn append(&mut self, other: Self) {
        self.x.extend(other.x);
        self.y.extend(other.y);
    }

    /// Coefficients for the first `k` features, with the intercept corrected
    /// for the sampling.
    fn fit(&self, k: usize, ridge: f64) -> Result<Vec<f64>, SpreadError> {
        let x: Vec<f64> = self
            .x
            .as_chunks::<{ FEATURES.len() }>()
            .0
            .iter()
            .flat_map(|row| &row[..k])
            .copied()
            .collect();
        let mut beta =
            fit_logistic(&x, &self.y, k, ridge).map_err(|e| SpreadError::Fit(e.to_string()))?;
        beta[0] += libm::log(SAMPLE);
        Ok(beta)
    }
}

/// Whether a cell that did not burn is kept; depends on nothing but its place,
/// day and the seed.
fn kept(seed: u64, day: i64, c: &Candidate) -> bool {
    let mut mix = SplitMix64(seed ^ day as u64);
    let mut mix = SplitMix64(mix.next_u64() ^ c.y as u64);
    let mut mix = SplitMix64(mix.next_u64() ^ c.x as u64);
    mix.next_f64() < SAMPLE
}

/// The days of the fire season of `year` whose outcome can be judged.
fn season(fires: &Fires, year: i32) -> Vec<i64> {
    let day = |date: &str| {
        UtcMinutes::parse(&format!("{year:04}-{date}"), "0000").map_or(0, UtcMinutes::day)
    };
    (day("07-01")..day("11-30"))
        .filter(|&d| fires.usable(d))
        .collect()
}

fn sample(
    fires: &Fires,
    env: &dyn Environment,
    years: &RangeInclusive<i32>,
    seed: u64,
) -> Result<Sample, SpreadError> {
    let days: Vec<i64> = years.clone().flat_map(|y| season(fires, y)).collect();
    let parts: Result<Vec<Sample>, SpreadError> = days
        .par_iter()
        .map(|&d| {
            let mut s = Sample::default();
            for row in fires.rows(d, env)? {
                if row.burned || kept(seed, d, &row.candidate) {
                    s.x.extend(row.x);
                    s.y.push(row.burned);
                }
            }
            Ok(s)
        })
        .collect();
    let mut all = Sample::default();
    parts?.into_iter().for_each(|p| all.append(p));
    Ok(all)
}

/// Sums of one model over one day.
#[derive(Clone, Copy, Default)]
struct Sums {
    squared: f64,
    log: f64,
    captured: f64,
}

struct Day {
    year: i32,
    rows: usize,
    events: usize,
    /// New hotspots on the next day, in reach or not.
    fresh: usize,
    models: Vec<Sums>,
    /// Rows, summed probability and burned rows per reliability bin, and the
    /// summed probability, of the last model.
    bins: [(usize, f64, usize); 10],
    forecast: f64,
}

/// Burned rows among the `top` most probable ones. Rows tied with the last
/// place share the places left, so the order of the rows does not matter.
fn captured(p: &[f64], burned: &[bool], top: usize) -> f64 {
    let top = top.min(p.len());
    if top == 0 {
        return 0.0;
    }
    let mut sorted = p.to_vec();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let cut = sorted[top - 1];
    let (mut above, mut hits, mut tied, mut tied_hits) = (0, 0, 0, 0);
    for (&p, &b) in p.iter().zip(burned) {
        if p > cut {
            above += 1;
            hits += usize::from(b);
        } else if p == cut {
            tied += 1;
            tied_hits += usize::from(b);
        }
    }
    hits as f64 + tied_hits as f64 * (top - above) as f64 / tied as f64
}

fn score_day(fires: &Fires, d: i64, rows: &[Row], models: &[Vec<f64>]) -> Day {
    let events = rows.iter().filter(|r| r.burned).count();
    let fresh = fires
        .cells_on(d + 1)
        .filter(|&c| !fires.burned_lately(c, d))
        .count();
    let top = (rows.len() as f64 * TOP).ceil() as usize;
    let mut bins = [(0, 0.0, 0); 10];
    let mut forecast = 0.0;
    let models = models
        .iter()
        .enumerate()
        .map(|(m, beta)| {
            let p: Vec<f64> = rows
                .iter()
                .map(|r| predict(beta, &r.x[..beta.len()]))
                .collect();
            let mut sums = Sums::default();
            for (&p, row) in p.iter().zip(rows) {
                let target = f64::from(u8::from(row.burned));
                sums.squared += (p - target) * (p - target);
                let clamped = p.clamp(1e-12, 1.0 - 1e-12);
                sums.log -= libm::log(if row.burned { clamped } else { 1.0 - clamped });
            }
            let burned: Vec<bool> = rows.iter().map(|r| r.burned).collect();
            sums.captured = captured(&p, &burned, top);
            if m + 1 == LEVELS.len() {
                for (&p, row) in p.iter().zip(rows) {
                    let i = EDGES[1..10].iter().take_while(|&&e| p >= e).count();
                    bins[i].0 += 1;
                    bins[i].1 += p;
                    bins[i].2 += usize::from(row.burned);
                    forecast += p;
                }
            }
            sums
        })
        .collect();
    Day {
        year: year_of(d),
        rows: rows.len(),
        events,
        fresh,
        models,
        bins,
        forecast,
    }
}

/// Score every candidate of every day of `years`, in day order.
fn score(
    fires: &Fires,
    env: &dyn Environment,
    years: &RangeInclusive<i32>,
    models: &[Vec<f64>],
) -> Result<Vec<Day>, SpreadError> {
    let days: Vec<i64> = years.clone().flat_map(|y| season(fires, y)).collect();
    days.par_iter()
        .map(|&d| Ok(score_day(fires, d, &fires.rows(d, env)?, models)))
        .collect()
}

fn total(days: &[Day], model: usize) -> Sums {
    days.iter().fold(Sums::default(), |a, d| Sums {
        squared: a.squared + d.models[model].squared,
        log: a.log + d.models[model].log,
        captured: a.captured + d.models[model].captured,
    })
}

fn share(part: usize, whole: usize) -> f64 {
    part as f64 / whole.max(1) as f64
}

/// Squared error of a model and of the reference, per block of days.
fn blocks(days: &[Day], model: usize) -> Vec<(f64, f64)> {
    days.chunk_by(|a, b| a.year == b.year)
        .flat_map(|year| year.chunks(BLOCK_DAYS))
        .map(|block| {
            block.iter().fold((0.0, 0.0), |a, d| {
                (a.0 + d.models[model].squared, a.1 + d.models[0].squared)
            })
        })
        .collect()
}

/// Fit on the fit years, choose each level's ridge on the validation years,
/// refit on both, and score the test years once.
pub fn backtest(
    fires: &Fires,
    env: &dyn Environment,
    splits: &Splits,
    seed: u64,
) -> Result<Report, SpreadError> {
    let ordered = splits.fit.end() < splits.validation.start()
        && splits.validation.end() < splits.test.start()
        && !splits.fit.is_empty()
        && !splits.validation.is_empty()
        && !splits.test.is_empty();
    if !ordered || fires.first_year() >= *splits.fit.start() {
        return Err(SpreadError::Data(
            "years must run: history, fit, validation, test".into(),
        ));
    }
    let end = UtcMinutes::parse(&format!("{:04}-11-30", splits.test.end()), "0000")
        .map_or(0, UtcMinutes::day);
    let gap = fires.longest_gap(end);
    if gap > MAX_GAP_DAYS {
        return Err(SpreadError::Data(format!(
            "{gap} days in a row without data: the input must cover every day up to the end of \
             the last test season (choose a region with a bounding box, not by cutting files)"
        )));
    }

    let fit = sample(fires, env, &splits.fit, seed)?;
    let mut trials = Vec::new();
    for (_, k) in LEVELS {
        for ridge in RIDGES {
            trials.push(fit.fit(k, ridge)?);
        }
    }
    let judged = score(fires, env, &splits.validation, &trials)?;
    let mut chosen = Vec::new();
    for level in 0..LEVELS.len() {
        let first = level * RIDGES.len();
        let mut best = first;
        for i in first + 1..first + RIDGES.len() {
            if total(&judged, i).squared < total(&judged, best).squared {
                best = i;
            }
        }
        chosen.push(best);
    }
    let reference = total(&judged, chosen[0]).squared;
    let validation: Vec<f64> = chosen
        .iter()
        .map(|&i| skill(total(&judged, i).squared, reference))
        .collect();

    let mut both = fit;
    both.append(sample(fires, env, &splits.validation, seed)?);
    let mut models = Vec::new();
    for ((_, k), &i) in LEVELS.into_iter().zip(&chosen) {
        models.push(both.fit(k, RIDGES[i % RIDGES.len()])?);
    }
    drop(both);

    let days = score(fires, env, &splits.test, &models)?;
    let rows: usize = days.iter().map(|d| d.rows).sum();
    let events: usize = days.iter().map(|d| d.events).sum();
    if rows == 0 {
        return Err(SpreadError::Data(
            "no candidate cells in the test years".into(),
        ));
    }
    let fresh: usize = days.iter().map(|d| d.fresh).sum();
    let reference = total(&days, 0).squared;
    let levels = models
        .iter()
        .enumerate()
        .map(|(m, beta)| {
            let sums = total(&days, m);
            Level {
                name: LEVELS[m].0.into(),
                ridge: RIDGES[chosen[m] % RIDGES.len()],
                coefficients: FEATURES
                    .iter()
                    .map(|s| s.to_string())
                    .zip(beta.iter().copied())
                    .collect(),
                validation_skill: validation[m],
                brier: sums.squared / rows as f64,
                log_loss: sums.log / rows as f64,
                skill: skill(sums.squared, reference),
                interval: bootstrap_skill(&blocks(&days, m), 1, 2000, seed),
                captured: sums.captured / events.max(1) as f64,
            }
        })
        .collect();
    let last = LEVELS.len() - 1;
    let years = days
        .chunk_by(|a, b| a.year == b.year)
        .map(|year| {
            let events = year.iter().map(|d| d.events).sum();
            YearScore {
                year: year[0].year,
                days: year.len(),
                rows: year.iter().map(|d| d.rows).sum(),
                events,
                skill: skill(total(year, last).squared, total(year, 0).squared),
                captured: total(year, last).captured / events.max(1) as f64,
            }
        })
        .collect();
    let reliability = (0..10)
        .filter_map(|i| {
            let (n, sum, burned) = days.iter().fold((0, 0.0, 0), |a, d| {
                (a.0 + d.bins[i].0, a.1 + d.bins[i].1, a.2 + d.bins[i].2)
            });
            (n > 0).then(|| ReliabilityBin {
                from: EDGES[i],
                to: EDGES[i + 1],
                rows: n,
                mean_forecast: sum / n as f64,
                observed: share(burned, n),
            })
        })
        .collect();
    Ok(Report {
        splits: splits.clone(),
        first_year: fires.first_year(),
        history: fires.cell_days_by_year(*splits.validation.end()),
        rows,
        events,
        reach: share(events, fresh),
        levels,
        years,
        mean_forecast_and_rate: (
            days.iter().map(|d| d.forecast).sum::<f64>() / rows as f64,
            share(events, rows),
        ),
        reliability,
    })
}

/// Probability for each candidate of day `d`, from the coefficients the
/// backtest scored.
pub fn forecast(
    fires: &Fires,
    env: &dyn Environment,
    report: &Report,
    d: i64,
) -> Result<Vec<(Candidate, f64)>, SpreadError> {
    if year_of(d) <= *report.splits.validation.end() {
        return Err(SpreadError::Data(format!(
            "the model learned from years up to {}; forecasts start in {}",
            report.splits.validation.end(),
            report.splits.validation.end() + 1
        )));
    }
    if fires.first_year() != report.first_year {
        return Err(SpreadError::Data(format!(
            "the backtest had history from {}, this run from {}",
            report.first_year,
            fires.first_year()
        )));
    }
    // The last passes of day d are late in the evening, so only data from the
    // next day shows that day d is complete.
    if fires.last_minute() < (d + 1) * 1440 {
        return Err(SpreadError::Data(
            "the data must reach past midnight (western Indonesia) at the end of the forecast day"
                .into(),
        ));
    }
    if !(d - crate::fires::MEMORY_DAYS + 1..=d).all(|day| fires.observed(day)) {
        return Err(SpreadError::Data(
            "the data must cover the five days up to the forecast day".into(),
        ));
    }
    let history = fires.cell_days_by_year(*report.splits.validation.end());
    if let Some((now, then)) = history.iter().zip(&report.history).find(|(a, b)| a != b) {
        return Err(SpreadError::Data(format!(
            "the history of {} differs from the backtest: {} hotspot cell-days, then {}",
            then.0, now.1, then.1
        )));
    }
    let gap = fires.longest_gap(d);
    if gap > MAX_GAP_DAYS {
        return Err(SpreadError::Data(format!(
            "{gap} days in a row without data before the forecast day: the history is incomplete"
        )));
    }
    let beta: Vec<f64> = report
        .levels
        .last()
        .filter(|l| l.coefficients.iter().map(|c| c.0.as_str()).eq(FEATURES))
        .ok_or_else(|| SpreadError::Data("the report has other features".into()))?
        .coefficients
        .iter()
        .map(|c| c.1)
        .collect();
    Ok(fires
        .rows(d, env)?
        .into_iter()
        .map(|r| {
            let p = predict(&beta, &r.x);
            (r.candidate, p)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::captured;

    #[test]
    fn cells_tied_at_the_cut_count_by_their_share_of_the_places() {
        let p = [0.5, 0.5, 0.5, 0.5];
        for burned in [[true, false, false, false], [false, false, false, true]] {
            assert_eq!(captured(&p, &burned, 1), 0.25);
        }
        assert_eq!(captured(&[0.9, 0.2, 0.2], &[true, true, false], 2), 1.5);
    }
}
