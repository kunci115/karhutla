//! Choosing settings on validation years, testing on later years, forecasting.
use crate::features::{fill, season_anomaly};
use crate::{
    bootstrap_skill, brier, climatology, fit_logistic, log_loss, predict, reliability, skill,
    ClimConfig, Covariate, HazardError, Panel, ReliabilityBin, Week, FEATURES,
};
use karhutla_core::UtcMinutes;
use rayon::prelude::*;
use serde::Serialize;
use std::ops::RangeInclusive;

const HALF_WINDOWS: [i32; 7] = [0, 1, 2, 3, 4, 6, 8];
const STRENGTHS: [f64; 6] = [1.0, 3.0, 10.0, 30.0, 100.0, 300.0];
const RIDGES: [f64; 6] = [1e-4, 1e-2, 1.0, 100.0, 1000.0, 10000.0];
/// A longer hole than any satellite outage so far: files are missing or cut.
const MAX_GAP_DAYS: i64 = 20;

/// Year ranges, in order and without overlap.
#[derive(Debug, Clone, Serialize)]
pub struct Splits {
    pub fit: RangeInclusive<i32>,
    pub validation: RangeInclusive<i32>,
    pub test: RangeInclusive<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Score {
    pub label: String,
    pub rows: usize,
    pub events: usize,
    pub brier_climatology: f64,
    pub brier_model: f64,
    pub skill: f64,
    pub log_loss_climatology: f64,
    pub log_loss_model: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub cells: usize,
    pub outside_domain_detections: usize,
    pub unobserved_weeks: usize,
    /// Set when the last test year was scored only up to the last day of data
    /// (`backtest_until_data_end`): that day, `YYYY-MM-DD`.
    pub test_data_end: Option<String>,
    pub first_year: i32,
    pub splits: Splits,
    pub climatology: ClimConfig,
    pub ridge: f64,
    pub coefficients: Vec<(String, f64)>,
    pub validation: Score,
    pub years: Vec<Score>,
    pub overall: Score,
    /// 95% block-bootstrap interval of the overall skill.
    pub skill_interval: (f64, f64),
    pub reliability: Vec<ReliabilityBin>,
}

/// Feature rows, outcomes and climatology for every domain cell and week.
struct Rows {
    x: Vec<f64>,
    y: Vec<bool>,
    clim: Vec<f64>,
}

impl Rows {
    fn append(&mut self, other: &Self) {
        self.x.extend_from_slice(&other.x);
        self.y.extend_from_slice(&other.y);
        self.clim.extend_from_slice(&other.clim);
    }
}

fn week_rows(panel: &Panel, clim: &[f64], covariates: &[Covariate], week: Week, out: &mut Rows) {
    let anomaly = season_anomaly(panel, clim, week);
    for c in 0..panel.cells().len() {
        fill(&mut out.x, panel, clim, covariates, c, week, anomaly);
        out.y.push(panel.fired(c, week));
        out.clim.push(clim[c * 52 + week.of_year() as usize]);
    }
}

/// Rows for each year, built in parallel and kept in year order.
fn year_rows(
    panel: &Panel,
    covariates: &[Covariate],
    cfg: ClimConfig,
    years: RangeInclusive<i32>,
) -> Vec<Rows> {
    years
        .collect::<Vec<_>>()
        .into_par_iter()
        .map(|year| {
            let clim = climatology(panel, cfg, year);
            let mut rows = Rows {
                x: Vec::new(),
                y: Vec::new(),
                clim: Vec::new(),
            };
            for week in (0..52).map(|w| Week::new(year, w)) {
                if panel.observed(week) {
                    week_rows(panel, &clim, covariates, week, &mut rows);
                }
            }
            rows
        })
        .collect()
}

fn joined(years: &[Rows]) -> Rows {
    let mut all = Rows {
        x: Vec::new(),
        y: Vec::new(),
        clim: Vec::new(),
    };
    years.iter().for_each(|r| all.append(r));
    all
}

fn choose_climatology(panel: &Panel, years: RangeInclusive<i32>) -> ClimConfig {
    let grid: Vec<ClimConfig> = HALF_WINDOWS
        .iter()
        .flat_map(|&half_window| {
            STRENGTHS.iter().map(move |&strength| ClimConfig {
                half_window,
                strength,
            })
        })
        .collect();
    let scores: Vec<f64> = grid
        .par_iter()
        .map(|&cfg| {
            let mut sum = 0.0;
            for year in years.clone() {
                let clim = climatology(panel, cfg, year);
                for c in 0..panel.cells().len() {
                    for w in 0..52 {
                        if !panel.observed(Week::new(year, w)) {
                            continue;
                        }
                        let y = panel.fired(c, Week::new(year, w));
                        let d = clim[c * 52 + w as usize] - f64::from(u8::from(y));
                        sum += d * d;
                    }
                }
            }
            sum
        })
        .collect();
    // The first of equal scores wins, so the choice is stable.
    let mut best = 0;
    for i in 1..grid.len() {
        if scores[i] < scores[best] {
            best = i;
        }
    }
    grid[best]
}

fn score(label: &str, clim: &[f64], model: &[f64], y: &[bool]) -> Score {
    let (bc, bm) = (brier(clim, y), brier(model, y));
    Score {
        label: label.into(),
        rows: y.len(),
        events: y.iter().filter(|&&v| v).count(),
        brier_climatology: bc,
        brier_model: bm,
        skill: skill(bm, bc),
        log_loss_climatology: log_loss(clim, y),
        log_loss_model: log_loss(model, y),
    }
}

fn apply(beta: &[f64], rows: &Rows) -> Vec<f64> {
    rows.x
        .par_chunks(beta.len())
        .map(|row| predict(beta, row))
        .collect()
}

/// Choose the climatology and ridge on the validation years, refit on the fit
/// and validation years together, and score the test years once.
pub fn backtest(
    panel: &Panel,
    covariates: &[Covariate],
    splits: &Splits,
    seed: u64,
) -> Result<Report, HazardError> {
    run_backtest(panel, covariates, splits, seed, false)
}

/// Like [`backtest`], but the last test year may end early: when the data stop
/// inside it, the weeks after the last day are not scored (they count in
/// `unobserved_weeks`) and the report says where the data ended in
/// `test_data_end`. The data must still reach into the last test year and have
/// no long hole before their end. Use it for a year that is still running, and
/// say in the result that only part of the year was scored.
pub fn backtest_until_data_end(
    panel: &Panel,
    covariates: &[Covariate],
    splits: &Splits,
    seed: u64,
) -> Result<Report, HazardError> {
    run_backtest(panel, covariates, splits, seed, true)
}

fn run_backtest(
    panel: &Panel,
    covariates: &[Covariate],
    splits: &Splits,
    seed: u64,
    until_data_end: bool,
) -> Result<Report, HazardError> {
    if panel.cells().is_empty() {
        return Err(HazardError::Data(
            "no detections in the domain years".into(),
        ));
    }
    let ordered = splits.fit.end() < splits.validation.start()
        && splits.validation.end() < splits.test.start()
        && !splits.fit.is_empty()
        && !splits.validation.is_empty()
        && !splits.test.is_empty();
    if !ordered || panel.first_year() >= *splits.fit.start() {
        return Err(HazardError::Data(
            "years must run: history, fit, validation, test".into(),
        ));
    }
    let year_end = Week::new(*splits.test.end(), 51).days().end - 1;
    let mut test_data_end = None;
    let mut until = year_end;
    if until_data_end && panel.last_day() < year_end {
        if panel.last_day() < Week::new(*splits.test.end(), 0).days().start {
            return Err(HazardError::Data(
                "the data end before the last test year begins".into(),
            ));
        }
        until = panel.last_day();
        let (y, m, d, ..) = UtcMinutes(until * 1440).parts();
        test_data_end = Some(format!("{y:04}-{m:02}-{d:02}"));
    }
    let gap = panel.longest_gap(until);
    if gap > MAX_GAP_DAYS {
        return Err(HazardError::Data(format!(
            "{gap} days in a row without data: the input must cover every day up to the end \
             of the last test year (choose a region with a bounding box, not by cutting files)"
        )));
    }
    let k = FEATURES.len() + covariates.len();
    let cfg = choose_climatology(panel, splits.validation.clone());

    let fit = joined(&year_rows(panel, covariates, cfg, splits.fit.clone()));
    let validation = joined(&year_rows(
        panel,
        covariates,
        cfg,
        splits.validation.clone(),
    ));
    let mut best: Option<(f64, f64, Vec<f64>)> = None;
    for ridge in RIDGES {
        let beta = fit_logistic(&fit.x, &fit.y, k, ridge)?;
        let b = brier(&apply(&beta, &validation), &validation.y);
        if best.as_ref().is_none_or(|(s, _, _)| b < *s) {
            best = Some((b, ridge, beta));
        }
    }
    let (_, ridge, early) = best.ok_or_else(|| HazardError::Fit("no ridge value".into()))?;
    let validation_score = score(
        "validation",
        &validation.clim,
        &apply(&early, &validation),
        &validation.y,
    );

    let mut both = fit;
    both.append(&validation);
    let beta = fit_logistic(&both.x, &both.y, k, ridge)?;
    drop(both);

    let test = year_rows(panel, covariates, cfg, splits.test.clone());
    let cells = panel.cells().len();
    let mut years = Vec::new();
    let (mut all_model, mut all_clim, mut all_y) = (Vec::new(), Vec::new(), Vec::new());
    let mut weeks = Vec::new();
    for (year, rows) in splits.test.clone().zip(&test) {
        let model = apply(&beta, rows);
        years.push(score(&year.to_string(), &rows.clim, &model, &rows.y));
        for ((m, c), y) in model
            .chunks(cells)
            .zip(rows.clim.chunks(cells))
            .zip(rows.y.chunks(cells))
        {
            let n = y.len() as f64;
            weeks.push((brier(m, y) * n, brier(c, y) * n));
        }
        all_model.extend(model);
        all_clim.extend_from_slice(&rows.clim);
        all_y.extend_from_slice(&rows.y);
    }
    let names = FEATURES
        .iter()
        .map(|s| s.to_string())
        .chain(covariates.iter().map(|c| c.name.clone()));
    Ok(Report {
        cells,
        outside_domain_detections: panel.outside_domain(),
        unobserved_weeks: [&splits.fit, &splits.validation, &splits.test]
            .into_iter()
            .flat_map(|years| years.clone())
            .flat_map(|year| (0..52).map(move |w| Week::new(year, w)))
            .filter(|&week| !panel.observed(week))
            .count(),
        test_data_end,
        first_year: panel.first_year(),
        splits: splits.clone(),
        climatology: cfg,
        ridge,
        coefficients: names.zip(beta).collect(),
        validation: validation_score,
        overall: score("all test years", &all_clim, &all_model, &all_y),
        years,
        skill_interval: bootstrap_skill(&weeks, 4, 2000, seed),
        reliability: reliability(&all_model, &all_y),
    })
}

/// Probability per cell for `week`, from a model fitted on `fit_from` up to the
/// year before `week`. The data must run to the end of the week before.
pub fn forecast(
    panel: &Panel,
    covariates: &[Covariate],
    cfg: ClimConfig,
    ridge: f64,
    fit_from: i32,
    week: Week,
) -> Result<Vec<f64>, HazardError> {
    let previous = Week(week.0 - 1);
    if !panel.observed(previous) || panel.last_day() < week.days().start - 2 {
        return Err(HazardError::Data(
            "the data must cover the whole week before the forecast week".into(),
        ));
    }
    let earliest = fit_from.max(panel.domain_end()) + 1;
    if week.year() < earliest {
        return Err(HazardError::Data(format!("forecasts start in {earliest}")));
    }
    if panel.first_year() >= fit_from {
        return Err(HazardError::Data(format!(
            "the history must start before {fit_from}"
        )));
    }
    let fit = joined(&year_rows(
        panel,
        covariates,
        cfg,
        fit_from..=week.year() - 1,
    ));
    let k = FEATURES.len() + covariates.len();
    let beta = fit_logistic(&fit.x, &fit.y, k, ridge)?;
    let clim = climatology(panel, cfg, week.year());
    let mut rows = Rows {
        x: Vec::new(),
        y: Vec::new(),
        clim: Vec::new(),
    };
    week_rows(panel, &clim, covariates, week, &mut rows);
    Ok(apply(&beta, &rows))
}
