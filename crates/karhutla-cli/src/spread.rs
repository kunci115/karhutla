//! `spread backtest` and `spread predict`.
use crate::common::{filters, hash, parse_years, CliError, InputArgs};
use clap::{Args, Subcommand};
use karhutla_core::{BBox, CellSampler, UtcMinutes};
use karhutla_io::{FloatRaster, InputHash, Raster};
use karhutla_spread::{backtest, forecast, local_day, Environment, Fires, Report, Splits};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum Command {
    /// Fit on past fire seasons and score later ones.
    Backtest(BacktestArgs),
    /// Probability of a new hotspot the day after a date.
    Predict(PredictArgs),
}

#[derive(Args)]
pub struct BacktestArgs {
    #[command(flatten)]
    input: InputArgs,
    /// Daily wind: u_YYYY.MM.DD.tif toward the east and v_... toward the north.
    #[arg(long)]
    wind: PathBuf,
    /// Years the model is fitted on, as first:last.
    #[arg(long, default_value = "2015:2018", value_parser = parse_years)]
    fit: RangeInclusive<i32>,
    /// Years used to choose the settings.
    #[arg(long, default_value = "2019:2021", value_parser = parse_years)]
    validation: RangeInclusive<i32>,
    /// Years scored once.
    #[arg(long, default_value = "2022:2025", value_parser = parse_years)]
    test: RangeInclusive<i32>,
    /// Seed of the sample of quiet cells and of the bootstrap interval.
    #[arg(long, default_value_t = 1)]
    seed: u64,
}

#[derive(Args)]
pub struct PredictArgs {
    #[command(flatten)]
    input: InputArgs,
    /// The same kind of directory as in the backtest.
    #[arg(long)]
    wind: PathBuf,
    /// report.json of a backtest, for its model.
    #[arg(long)]
    report: PathBuf,
    /// The day of the latest fires, YYYY-MM-DD; the forecast is for the next.
    #[arg(long, value_parser = parse_day)]
    date: i64,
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

struct Wind {
    days: BTreeMap<i64, (FloatRaster, FloatRaster)>,
    peat: Option<Raster>,
}

impl Environment for Wind {
    fn peat(&self, lat: f64, lon: f64) -> f64 {
        let marked = self.peat.as_ref().and_then(|p| p.sample(lat, lon)) == Some(1);
        f64::from(u8::from(marked))
    }

    fn wind(&self, day: i64, lat: f64, lon: f64) -> Option<(f64, f64)> {
        let (u, v) = self.days.get(&day)?;
        Some((
            f64::from(u.signed(lat, lon)?),
            f64::from(v.signed(lat, lon)?),
        ))
    }
}

struct Data {
    fires: Fires,
    env: Wind,
    inputs: Vec<InputHash>,
}

fn load(input: &InputArgs, wind: &Path, only: Option<i64>) -> Result<Data, CliError> {
    let loaded = input.load()?;
    loaded.require_snpp()?;
    if loaded.detections.is_empty() {
        return Err("no detections left after filtering".into());
    }
    let area = area(&loaded.detections);
    let mut fires = Fires::build(&loaded.detections);
    fires.set_observed(loaded.times.iter().map(|&t| local_day(t)));
    let mut inputs = loaded.inputs;
    let peat = match &input.peat {
        Some(path) => Some(Raster::read_window(path, area)?),
        None => None,
    };
    let (days, hashed) = read_wind(wind, area, only)?;
    inputs.push(hashed);
    Ok(Data {
        fires,
        env: Wind { days, peat },
        inputs,
    })
}

/// A box around every detection, with room for the cells next to them.
fn area(detections: &[karhutla_core::Detection]) -> BBox {
    let mut area = BBox {
        west: f64::MAX,
        south: f64::MAX,
        east: f64::MIN,
        north: f64::MIN,
    };
    for d in detections {
        area.west = area.west.min(d.lon - 0.1);
        area.south = area.south.min(d.lat - 0.1);
        area.east = area.east.max(d.lon + 0.1);
        area.north = area.north.max(d.lat + 0.1);
    }
    area
}

/// Day and component from a name such as `u_2019.09.15.tif`.
fn wind_of(name: &str) -> Option<(i64, bool)> {
    let stem = name.strip_suffix(".tif")?;
    let (part, date) = stem.split_once('_')?;
    let east = match part {
        "u" => true,
        "v" => false,
        _ => return None,
    };
    Some((
        UtcMinutes::parse(&date.replace('.', "-"), "0000")?.day(),
        east,
    ))
}

/// Every day that has both components, and one hash over all the files read.
type Days = BTreeMap<i64, (FloatRaster, FloatRaster)>;

fn read_wind(dir: &Path, area: BBox, only: Option<i64>) -> Result<(Days, InputHash), CliError> {
    let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
    let mut files: BTreeMap<i64, [Option<PathBuf>; 2]> = BTreeMap::new();
    for entry in std::fs::read_dir(dir).map_err(fail)? {
        let path = entry.map_err(fail)?.path();
        let found = path.file_name().and_then(|n| n.to_str()).and_then(wind_of);
        if let Some((day, east)) = found {
            if only.is_none_or(|d| d == day) {
                files.entry(day).or_default()[usize::from(!east)] = Some(path);
            }
        }
    }
    let mut days = Days::new();
    let mut all = Sha256::new();
    let mut count = 0;
    for (day, pair) in files {
        let [Some(u), Some(v)] = pair else { continue };
        for path in [&u, &v] {
            let h = hash(path)?;
            all.update(format!("{} {}\n", h.file_name, h.sha256));
            count += 1;
        }
        days.insert(
            day,
            (
                FloatRaster::read_window(&u, area)?,
                FloatRaster::read_window(&v, area)?,
            ),
        );
    }
    let hashed = InputHash {
        file_name: format!("wind ({count} files)"),
        sha256: all.finalize().iter().map(|b| format!("{b:02x}")).collect(),
    };
    Ok((days, hashed))
}

fn run_backtest(args: &BacktestArgs) -> Result<(), CliError> {
    let data = load(&args.input, &args.wind, None)?;
    let splits = Splits {
        fit: args.fit.clone(),
        validation: args.validation.clone(),
        test: args.test.clone(),
    };
    let report = backtest(&data.fires, &data.env, &splits, args.seed)?;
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
    if let Some(full) = report.levels.last() {
        println!(
            "Brier skill against distance alone {:.3} (95% {:.3} to {:.3}) over {} rows; written to {}",
            full.skill,
            full.interval.0,
            full.interval.1,
            report.rows,
            out.display()
        );
    }
    Ok(())
}

fn markdown(r: &Report) -> String {
    let mut s = String::from("# Next-day spread backtest\n\n");
    let _ = writeln!(
        s,
        "{} candidate cells in the test years, {} of them with a hotspot the next day. \
         {:.1}% of all new hotspots were within reach.\n",
        r.rows,
        r.events,
        100.0 * r.reach
    );
    s += "Skill is the share of the error of the distance-only model that is removed.\n\n";
    s += "| Inputs up to | Validation skill | Test skill | 95% interval | Captured in top 5% |\n";
    s += "|---|---|---|---|---|\n";
    for l in &r.levels {
        let _ = writeln!(
            s,
            "| {} | {:.4} | {:.4} | {:.4} to {:.4} | {:.3} |",
            l.name, l.validation_skill, l.skill, l.interval.0, l.interval.1, l.captured
        );
    }
    s += "\n## All inputs, by test year\n\n| Year | Days | Rows | With fire | Skill | Captured |\n|---|---|---|---|---|---|\n";
    for y in &r.years {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {:.4} | {:.3} |",
            y.year, y.days, y.rows, y.events, y.skill, y.captured
        );
    }
    s += "\n## Reliability, all inputs\n\n| Forecast bin | Rows | Mean forecast | Observed |\n|---|---|---|---|\n";
    for b in &r.reliability {
        let _ = writeln!(
            s,
            "| {} to {} | {} | {:.4} | {:.4} |",
            b.from, b.to, b.rows, b.mean_forecast, b.observed
        );
    }
    s += "\n## Coefficients, all inputs\n\n";
    for (name, value) in r.levels.last().iter().flat_map(|l| &l.coefficients) {
        let _ = writeln!(s, "- {name}: {value:.4}");
    }
    s
}

fn run_predict(args: &PredictArgs) -> Result<(), CliError> {
    let text = std::fs::read_to_string(&args.report)
        .map_err(|e| format!("{}: {e}", args.report.display()))?;
    let document: Value = serde_json::from_str(&text)?;
    if document["filter"] != filters(&args.input) {
        return Err(format!(
            "the backtest used other filters (--bbox and keeping low-confidence detections): {}",
            document["filter"]
        )
        .into());
    }
    let report: Report = serde_json::from_value(document["result"].clone())?;
    let data = load(&args.input, &args.wind, Some(args.date))?;
    check_peat(&document, &data.inputs)?;
    let probabilities = forecast(&data.fires, &data.env, &report, args.date)?;
    let next = &UtcMinutes((args.date + 1) * 1440).to_iso()[..10];
    let mut csv = String::from("lat,lon,date,probability\n");
    for (cell, p) in &probabilities {
        let (lat, lon) = cell.centre();
        let _ = writeln!(csv, "{lat:.3},{lon:.3},{next},{p:.6}");
    }
    let out = &args.input.out;
    std::fs::create_dir_all(out)?;
    std::fs::write(out.join("spread.csv"), csv)?;
    let manifest = json!({
        "library_version": env!("CARGO_PKG_VERSION"),
        "date": next,
        "report": hash(&args.report)?,
        "inputs": data.inputs,
    });
    std::fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    println!(
        "{} cells for {next} written to {}",
        probabilities.len(),
        out.display()
    );
    Ok(())
}

/// The peat raster must be the one of the backtest, or be absent in both.
fn check_peat(document: &Value, inputs: &[InputHash]) -> Result<(), CliError> {
    let rasters = |files: Vec<(&str, &str)>| {
        let mut v: Vec<String> = files
            .into_iter()
            .filter(|f| f.0.ends_with(".tif"))
            .map(|f| f.1.to_string())
            .collect();
        v.sort();
        v
    };
    let before = rasters(
        document["inputs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| Some((f["file_name"].as_str()?, f["sha256"].as_str()?)))
            .collect(),
    );
    let now = rasters(
        inputs
            .iter()
            .map(|f| (f.file_name.as_str(), f.sha256.as_str()))
            .collect(),
    );
    if before == now {
        Ok(())
    } else {
        Err("pass the same --peat raster as in the backtest".into())
    }
}

fn parse_day(s: &str) -> Result<i64, String> {
    UtcMinutes::parse(s, "0000")
        .map(UtcMinutes::day)
        .ok_or_else(|| "expected YYYY-MM-DD".into())
}
