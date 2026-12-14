//! `hazard backtest` and `hazard predict`.
use crate::common::{hash, CliError, InputArgs};
use clap::{Args, Subcommand};
use karhutla_core::{BBox, CellSampler, UtcMinutes};
use karhutla_hazard::{
    backtest, forecast, ClimConfig, Covariate, Panel, Report, Score, Splits, Week,
};
use karhutla_io::{InputHash, Raster};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::ops::RangeInclusive;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum Command {
    /// Choose settings on validation years and score later test years.
    Backtest(BacktestArgs),
    /// Probability per cell for the week that contains a date.
    Predict(PredictArgs),
}

#[derive(Args)]
pub struct BacktestArgs {
    #[command(flatten)]
    input: InputArgs,
    /// Years the model is fitted on, as first:last.
    #[arg(long, default_value = "2015:2018", value_parser = parse_years)]
    fit: RangeInclusive<i32>,
    /// Years used to choose the settings.
    #[arg(long, default_value = "2019:2021", value_parser = parse_years)]
    validation: RangeInclusive<i32>,
    /// Years scored once.
    #[arg(long, default_value = "2022:2025", value_parser = parse_years)]
    test: RangeInclusive<i32>,
    /// Seed of the bootstrap interval.
    #[arg(long, default_value_t = 1)]
    seed: u64,
}

#[derive(Args)]
pub struct PredictArgs {
    #[command(flatten)]
    input: InputArgs,
    /// report.json of a backtest, for its settings.
    #[arg(long)]
    report: PathBuf,
    /// A date in the week to forecast, YYYY-MM-DD.
    #[arg(long, value_parser = parse_date)]
    date: Week,
}

pub fn run(command: &Command) -> Result<(), CliError> {
    match command {
        Command::Backtest(args) => {
            args.input.init_threads()?;
            run_backtest(args)
        }
        Command::Predict(args) => {
            args.input.init_threads()?;
            run_predict(args)
        }
    }
}

struct Data {
    panel: Panel,
    covariates: Vec<Covariate>,
    inputs: Vec<InputHash>,
}

/// The domain is every cell with a hotspot from the first year to `domain_end`.
fn load(input: &InputArgs, domain_end: i32, last_year: Option<i32>) -> Result<Data, CliError> {
    let loaded = input.load()?;
    let years = loaded
        .detections
        .iter()
        .map(|d| Week::from_time(d.time).year());
    let (Some(first), Some(last)) = (years.clone().min(), years.max()) else {
        return Err("no detections left after filtering".into());
    };
    let panel = Panel::build(
        &loaded.detections,
        first..=domain_end,
        first,
        last_year.unwrap_or(last).max(last),
    );
    let mut covariates = Vec::new();
    if let Some(path) = &input.peat {
        covariates.push(peat_share(path, &panel)?);
    }
    Ok(Data {
        panel,
        covariates,
        inputs: loaded.inputs,
    })
}

/// Share of each cell that the peat raster marks, from a 5 by 5 sample.
fn peat_share(path: &std::path::Path, panel: &Panel) -> Result<Covariate, CliError> {
    let centres: Vec<(f64, f64)> = panel.cells().iter().map(|&c| panel.centre(c)).collect();
    let mut area = BBox {
        west: 180.0,
        south: 90.0,
        east: -180.0,
        north: -90.0,
    };
    for &(lat, lon) in &centres {
        area.west = area.west.min(lon - 0.1);
        area.south = area.south.min(lat - 0.1);
        area.east = area.east.max(lon + 0.1);
        area.north = area.north.max(lat + 0.1);
    }
    if centres.is_empty() {
        return Err("no cells".into());
    }
    let raster = Raster::read_window(path, area)?;
    let offsets = [-0.04, -0.02, 0.0, 0.02, 0.04];
    let share = centres
        .iter()
        .map(|&(lat, lon)| {
            let hits = offsets
                .iter()
                .flat_map(|dy| offsets.iter().map(move |dx| (lat + dy, lon + dx)))
                .filter(|&(y, x)| raster.sample(y, x) == Some(1))
                .count();
            hits as f32 / 25.0
        })
        .collect();
    Ok(Covariate::constant("peat_share", share))
}

fn run_backtest(args: &BacktestArgs) -> Result<(), CliError> {
    let data = load(&args.input, *args.fit.end(), None)?;
    let splits = Splits {
        fit: args.fit.clone(),
        validation: args.validation.clone(),
        test: args.test.clone(),
    };
    let report = backtest(&data.panel, &data.covariates, &splits, args.seed)?;
    let out = &args.input.out;
    std::fs::create_dir_all(out)?;
    let document = json!({
        "library_version": env!("CARGO_PKG_VERSION"),
        "seed": args.seed,
        "inputs": data.inputs,
        "result": report,
    });
    std::fs::write(
        out.join("report.json"),
        serde_json::to_string_pretty(&document)? + "\n",
    )?;
    std::fs::write(out.join("report.md"), markdown(&report))?;
    println!(
        "Brier skill against climatology {:.3} (95% {:.3} to {:.3}) over {} rows; written to {}",
        report.overall.skill,
        report.skill_interval.0,
        report.skill_interval.1,
        report.overall.rows,
        out.display()
    );
    Ok(())
}

fn markdown(r: &Report) -> String {
    let mut s = String::from("# Weekly hazard backtest\n\n");
    let _ = writeln!(
        s,
        "{} cells; climatology window ±{} weeks, strength {}; ridge {}.\n",
        r.cells, r.climatology.half_window, r.climatology.strength, r.ridge
    );
    s += "Lower Brier score is better. Skill is the share of the climatology's error removed.\n\n";
    s += "| Test | Rows | With fire | Brier climatology | Brier model | Skill |\n";
    s += "|---|---|---|---|---|---|\n";
    let row = |s: &mut String, v: &Score| {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {:.6} | {:.6} | {:.3} |",
            v.label, v.rows, v.events, v.brier_climatology, v.brier_model, v.skill
        );
    };
    r.years.iter().for_each(|v| row(&mut s, v));
    row(&mut s, &r.overall);
    let _ = writeln!(
        s,
        "\n95% interval of the overall skill (4-week blocks): {:.3} to {:.3}.\n",
        r.skill_interval.0, r.skill_interval.1
    );
    s +=
        "## Reliability\n\n| Forecast bin | Rows | Mean forecast | Observed |\n|---|---|---|---|\n";
    for b in &r.reliability {
        let _ = writeln!(
            s,
            "| {} to {} | {} | {:.4} | {:.4} |",
            b.from, b.to, b.rows, b.mean_forecast, b.observed
        );
    }
    s += "\n## Coefficients\n\n";
    for (name, value) in &r.coefficients {
        let _ = writeln!(s, "- {name}: {value:.4}");
    }
    s
}

fn run_predict(args: &PredictArgs) -> Result<(), CliError> {
    let text = std::fs::read_to_string(&args.report)
        .map_err(|e| format!("{}: {e}", args.report.display()))?;
    let report: Value = serde_json::from_str(&text)?;
    let result = &report["result"];
    let cfg: ClimConfig = serde_json::from_value(result["climatology"].clone())?;
    let number = |v: &Value| v.as_f64().ok_or("the report lacks a setting");
    let ridge = number(&result["ridge"])?;
    let fit_from = number(&result["splits"]["fit"]["start"])? as i32;
    let fit_end = number(&result["splits"]["fit"]["end"])? as i32;

    let data = load(&args.input, fit_end, Some(args.date.year()))?;
    let probabilities = forecast(
        &data.panel,
        &data.covariates,
        cfg,
        ridge,
        fit_from,
        args.date,
    )?;
    let start = week_start(args.date);
    let mut csv = String::from("lat,lon,week_start,probability\n");
    for (&cell, p) in data.panel.cells().iter().zip(&probabilities) {
        let (lat, lon) = data.panel.centre(cell);
        let _ = writeln!(csv, "{lat:.2},{lon:.2},{start},{p:.6}");
    }
    let out = &args.input.out;
    std::fs::create_dir_all(out)?;
    std::fs::write(out.join("hazard.csv"), csv)?;
    let manifest = json!({
        "library_version": env!("CARGO_PKG_VERSION"),
        "week_start": start,
        "report": hash(&args.report)?,
        "inputs": data.inputs,
    });
    std::fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    println!(
        "{} cells for the week of {start} written to {}",
        probabilities.len(),
        out.display()
    );
    Ok(())
}

fn week_start(week: Week) -> String {
    let first = UtcMinutes::parse(&format!("{:04}-01-01", week.year()), "0000").map_or(0, |t| t.0);
    let iso = UtcMinutes(first + i64::from(week.of_year()) * 7 * 1440).to_iso();
    iso[..10].to_string()
}

fn parse_years(s: &str) -> Result<RangeInclusive<i32>, String> {
    s.split_once(':')
        .and_then(|(a, b)| Some(a.parse().ok()?..=b.parse().ok()?))
        .filter(|r| !r.is_empty() && *r.start() >= 1900 && *r.end() <= 2200)
        .ok_or_else(|| "expected first:last years, such as 2015:2018".into())
}

fn parse_date(s: &str) -> Result<Week, String> {
    UtcMinutes::parse(s, "0000")
        .map(Week::from_time)
        .ok_or_else(|| "expected YYYY-MM-DD".into())
}
