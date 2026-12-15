//! `hazard backtest` and `hazard predict`.
use crate::common::{filters, hash, parse_years, CliError, InputArgs};
use clap::{Args, Subcommand};
use karhutla_core::{BBox, CellSampler, UtcMinutes};
use karhutla_hazard::{
    backtest, backtest_until_data_end, forecast, rain_covariates, weather_covariates, ClimConfig,
    Covariate, Monthly, Panel, Report, Score, Splits, Week, FEATURES,
};
use karhutla_io::{FloatRaster, InputHash, Raster};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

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
    /// Let the last test year end where the data end (a year still running):
    /// later weeks are not scored, and the report says where the data ended.
    #[arg(long)]
    until_data_end: bool,
    #[command(flatten)]
    monthly: MonthlyArgs,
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
    /// The same directories as in the backtest.
    #[command(flatten)]
    monthly: MonthlyArgs,
    /// A date in the week to forecast, YYYY-MM-DD.
    #[arg(long, value_parser = parse_date)]
    date: Week,
}

/// Directories of monthly GeoTIFF files named *YYYY.MM.tif, one band of floats.
#[derive(Args)]
pub struct MonthlyArgs {
    /// Monthly rainfall in millimetres.
    #[arg(long)]
    rain: Option<PathBuf>,
    /// Monthly mean vapour pressure deficit.
    #[arg(long)]
    vpd: Option<PathBuf>,
    /// Monthly mean wind speed.
    #[arg(long)]
    wind: Option<PathBuf>,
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
/// `forecast_week` extends the panel and the rainfall to that week.
fn load(
    input: &InputArgs,
    monthly: &MonthlyArgs,
    domain_end: i32,
    forecast_week: Option<Week>,
) -> Result<Data, CliError> {
    let loaded = input.load()?;
    loaded.require_snpp()?;
    let years = loaded
        .detections
        .iter()
        .map(|d| Week::from_time(d.time).year());
    let (Some(first), Some(last)) = (years.clone().min(), years.max()) else {
        return Err("no detections left after filtering".into());
    };
    let mut panel = Panel::build(
        &loaded.detections,
        first..=domain_end,
        first,
        forecast_week.map_or(last, |w| w.year()).max(last),
    );
    panel.set_observed(loaded.times.iter().map(|t| t.day()));
    let mut covariates = Vec::new();
    if let Some(path) = &input.peat {
        covariates.push(peat_share(path, &panel)?);
    }
    let mut inputs = loaded.inputs;
    // Monthly data reaches the forecast week, or the end of the last data year.
    let until = forecast_week.unwrap_or(Week::new(last, 51));
    let cells = panel.cells().len();
    if let Some(dir) = &monthly.rain {
        let months = read_monthly(dir, &panel, &mut inputs)?;
        covariates.extend(rain_covariates(&months, cells, first, until)?);
    }
    for (name, dir) in [("vpd", &monthly.vpd), ("wind", &monthly.wind)] {
        if let Some(dir) = dir {
            let months = read_monthly(dir, &panel, &mut inputs)?;
            covariates.extend(weather_covariates(name, &months, cells, first, until)?);
        }
    }
    Ok(Data {
        panel,
        covariates,
        inputs,
    })
}

/// Year and month from a name ending in `YYYY.MM.tif`.
fn month_of(name: &str) -> Option<(i32, u32)> {
    let stem = name.strip_suffix(".tif")?;
    let stamp = stem.get(stem.len().checked_sub(7)?..)?;
    let (year, month) = stamp.split_once('.')?;
    let month = month.parse().ok().filter(|m| (1..=12).contains(m))?;
    Some((year.parse().ok()?, month))
}

/// Each cell's value is the mean of four samples inside it.
fn read_monthly(
    dir: &Path,
    panel: &Panel,
    inputs: &mut Vec<InputHash>,
) -> Result<Vec<Monthly>, CliError> {
    let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(fail)? {
        let path = entry.map_err(fail)?.path();
        let month = path.file_name().and_then(|n| n.to_str()).and_then(month_of);
        if let Some(month) = month {
            files.push((month, path));
        }
    }
    if files.is_empty() {
        return Err(format!("{}: no *YYYY.MM.tif files", dir.display()).into());
    }
    files.sort();
    let area = area(panel)?;
    let mut months = Vec::new();
    for ((year, month), path) in files {
        let raster = FloatRaster::read_window(&path, area)?;
        let values = panel
            .cells()
            .iter()
            .map(|&cell| {
                let (lat, lon) = panel.centre(cell);
                let (mut sum, mut n) = (0.0f32, 0u8);
                for (dy, dx) in [
                    (-0.025, -0.025),
                    (-0.025, 0.025),
                    (0.025, -0.025),
                    (0.025, 0.025),
                ] {
                    if let Some(v) = raster.sample(lat + dy, lon + dx) {
                        sum += v;
                        n += 1;
                    }
                }
                if n == 0 {
                    f32::NAN
                } else {
                    sum / f32::from(n)
                }
            })
            .collect();
        inputs.push(hash(&path)?);
        months.push(Monthly {
            year,
            month,
            values,
        });
    }
    Ok(months)
}

/// A box around every cell of the panel.
fn area(panel: &Panel) -> Result<BBox, CliError> {
    let mut centres = panel.cells().iter().map(|&c| panel.centre(c));
    let Some((lat, lon)) = centres.next() else {
        return Err("no cells".into());
    };
    let mut area = BBox {
        west: lon,
        south: lat,
        east: lon,
        north: lat,
    };
    for (lat, lon) in centres {
        area.west = area.west.min(lon);
        area.south = area.south.min(lat);
        area.east = area.east.max(lon);
        area.north = area.north.max(lat);
    }
    area.west -= 0.1;
    area.south -= 0.1;
    area.east += 0.1;
    area.north += 0.1;
    Ok(area)
}

/// Share of each cell that the peat raster marks, from a 5 by 5 sample.
fn peat_share(path: &Path, panel: &Panel) -> Result<Covariate, CliError> {
    let centres: Vec<(f64, f64)> = panel.cells().iter().map(|&c| panel.centre(c)).collect();
    let area = area(panel)?;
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
    let data = load(&args.input, &args.monthly, *args.fit.end(), None)?;
    let splits = Splits {
        fit: args.fit.clone(),
        validation: args.validation.clone(),
        test: args.test.clone(),
    };
    let report = if args.until_data_end {
        backtest_until_data_end(&data.panel, &data.covariates, &splits, args.seed)?
    } else {
        backtest(&data.panel, &data.covariates, &splits, args.seed)?
    };
    let out = &args.input.out;
    std::fs::create_dir_all(out)?;
    let document = json!({
        "library_version": env!("CARGO_PKG_VERSION"),
        "seed": args.seed,
        "filter": filters(&args.input),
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
    if let Some(end) = &r.test_data_end {
        let _ = writeln!(
            s,
            "**The last test year was scored only up to {end}, where the data end.**\n"
        );
    }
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

    let data = load(&args.input, &args.monthly, fit_end, Some(args.date))?;
    check_features(result, &data.covariates)?;
    check_same_setup(&report, &args.input, &data)?;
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

/// The run must supply the same features the backtest was made with.
fn check_features(result: &Value, covariates: &[Covariate]) -> Result<(), CliError> {
    let used: Vec<&str> = result["coefficients"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v[0].as_str()).collect())
        .unwrap_or_default();
    let given: Vec<&str> = FEATURES
        .iter()
        .copied()
        .chain(covariates.iter().map(|c| c.name.as_str()))
        .collect();
    if used == given {
        Ok(())
    } else {
        Err(format!(
            "the report was made with features {used:?} but this run has {given:?}; \
             pass the same --peat, --rain, --vpd and --wind options"
        )
        .into())
    }
}

/// The settings in a report only hold for the same filters, cells, history and
/// monthly sources.
fn check_same_setup(report: &Value, input: &InputArgs, data: &Data) -> Result<(), CliError> {
    if report["filter"] != filters(input) {
        return Err(format!(
            "the backtest used other filters (--bbox and keeping low-confidence \
             detections): {}",
            report["filter"]
        )
        .into());
    }
    let result = &report["result"];
    let (cells, first) = (data.panel.cells().len(), data.panel.first_year());
    if result["cells"] != json!(cells) || result["first_year"] != json!(first) {
        return Err(format!(
            "the backtest had {} cells and history from {}, this run has {cells} and {first}; \
             pass the same years of detections",
            result["cells"], result["first_year"]
        )
        .into());
    }
    let before = report["inputs"].as_array().map_or(&[][..], Vec::as_slice);
    for file in data.inputs.iter().filter(|f| f.file_name.ends_with(".tif")) {
        let changed = before
            .iter()
            .any(|b| b["file_name"] == json!(file.file_name))
            && !before.iter().any(|b| {
                b["file_name"] == json!(file.file_name) && b["sha256"] == json!(file.sha256)
            });
        if changed {
            return Err(format!("{} is not the file the backtest used", file.file_name).into());
        }
    }
    Ok(())
}

fn week_start(week: Week) -> String {
    let first = UtcMinutes::parse(&format!("{:04}-01-01", week.year()), "0000").map_or(0, |t| t.0);
    let iso = UtcMinutes(first + i64::from(week.of_year()) * 7 * 1440).to_iso();
    iso[..10].to_string()
}

fn parse_date(s: &str) -> Result<Week, String> {
    UtcMinutes::parse(s, "0000")
        .map(Week::from_time)
        .ok_or_else(|| "expected YYYY-MM-DD".into())
}
