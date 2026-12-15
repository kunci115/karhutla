//! `loss run` and `loss demo-exposure`.
use crate::common::{area, filters, hash, CliError, InputArgs, LinkArgs};
use clap::{Args, Subcommand, ValueEnum};
use karhutla_core::geo::{cell_center, Cell, CELL_HA};
use karhutla_core::CellSampler;
use karhutla_events::track;
use karhutla_io::Raster;
use karhutla_loss::{
    event_loss, run, Curve, Elt, Exposure, ExposureRow, Model, Settings, Vulnerability,
};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum Command {
    /// Event losses, simulated years and exceedance curves.
    Run(RunArgs),
    /// An example exposure file from a peat map, with invented values.
    DemoExposure(DemoArgs),
}

#[derive(Clone, Copy, ValueEnum)]
enum ModelArg {
    Resample,
    Parametric,
}

#[derive(Args)]
pub struct RunArgs {
    #[command(flatten)]
    input: InputArgs,
    #[command(flatten)]
    link: LinkArgs,
    /// CSV with columns lat,lon,class,value.
    #[arg(long)]
    exposure: PathBuf,
    /// CSV with columns class,intensity,mean_ratio,cv.
    #[arg(long)]
    vulnerability: PathBuf,
    /// Simulated years.
    #[arg(long, default_value_t = 100_000)]
    years: usize,
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// `resample` replays the historical seasons; `parametric` fits a model
    /// and can pass the record.
    #[arg(long, value_enum, default_value = "resample")]
    model: ModelArg,
    /// 0 for independent damage in a footprint, 1 for damage that moves together.
    #[arg(long, default_value_t = 1.0)]
    damage_correlation: f64,
    /// Average number of events per season simulated one by one.
    #[arg(long, default_value_t = 200)]
    large_per_season: usize,
    /// Bootstrap replicates; 1000 for resample and 200 for parametric when not given.
    #[arg(long)]
    bootstrap: Option<usize>,
    /// Return periods in years.
    #[arg(long, value_delimiter = ',', default_values_t = [2.0, 5.0, 10.0, 14.0, 20.0, 50.0, 100.0, 200.0, 250.0])]
    periods: Vec<f64>,
}

#[derive(Args)]
pub struct DemoArgs {
    #[command(flatten)]
    input: InputArgs,
    #[command(flatten)]
    link: LinkArgs,
    /// Invented value per hectare of peat.
    #[arg(long)]
    value_peat: f64,
    /// Invented value per hectare elsewhere.
    #[arg(long)]
    value_other: f64,
}

pub fn run_command(command: &Command) -> Result<(), CliError> {
    match command {
        Command::Run(args) => {
            args.input.init_threads()?;
            run_loss(args)
        }
        Command::DemoExposure(args) => {
            args.input.init_threads()?;
            demo_exposure(args)
        }
    }
}

#[derive(Deserialize)]
struct CurveRow {
    class: String,
    intensity: f64,
    mean_ratio: f64,
    cv: f64,
}

#[derive(Deserialize)]
struct ExposureCsv {
    lat: f64,
    lon: f64,
    class: String,
    value: f64,
}

fn read_vulnerability(path: &Path) -> Result<Vulnerability, CliError> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let mut reader = csv::Reader::from_path(path).map_err(|e| fail(&e))?;
    let mut curves: Vec<Curve> = Vec::new();
    for (i, row) in reader.deserialize::<CurveRow>().enumerate() {
        let row = row.map_err(|e| fail(&format!("row {}: {e}", i + 1)))?;
        let point = (row.intensity, row.mean_ratio, row.cv);
        match curves.iter_mut().find(|c| c.class == row.class) {
            Some(c) => c.points.push(point),
            None => curves.push(Curve {
                class: row.class,
                points: vec![point],
            }),
        }
    }
    for c in &mut curves {
        c.points.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    Ok(Vulnerability::new(curves)?)
}

fn read_exposure(
    path: &Path,
    keep: &BTreeSet<Cell>,
    v: &Vulnerability,
) -> Result<Exposure, CliError> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let mut reader = csv::Reader::from_path(path).map_err(|e| fail(&e))?;
    let mut broken = None;
    let rows = reader
        .deserialize::<ExposureCsv>()
        .enumerate()
        .map_while(|(i, r)| match r {
            Ok(r) => Some(ExposureRow {
                lat: r.lat,
                lon: r.lon,
                class: r.class,
                value: r.value,
            }),
            Err(e) => {
                broken = Some(format!("row {}: {e}", i + 1));
                None
            }
        });
    let exposure = Exposure::collect(rows, keep, v).map_err(|e| fail(&e))?;
    match broken {
        Some(message) => Err(fail(&message).into()),
        None => Ok(exposure),
    }
}

fn event_year(first: karhutla_core::UtcMinutes) -> i32 {
    first.parts().0 as i32
}

fn run_loss(args: &RunArgs) -> Result<(), CliError> {
    if !(0.0..=1.0).contains(&args.damage_correlation) {
        return Err("--damage-correlation must be between 0 and 1".into());
    }
    if args.periods.iter().any(|p| !p.is_finite() || *p < 1.0) {
        return Err("every return period must be at least 1 year".into());
    }
    if args.years < 1000 {
        return Err("--years must be at least 1000, or the curves are not meaningful".into());
    }
    if args.large_per_season == 0 {
        return Err("--large-per-season must be at least 1".into());
    }
    let loaded = args.input.load()?;
    loaded.require_snpp()?;
    if loaded.detections.is_empty() {
        return Err("no detections left after filtering".into());
    }
    let linker = args.link.linker();
    let catalog = track(&loaded.detections, &linker);
    let footprint_cells: BTreeSet<Cell> = catalog
        .events
        .iter()
        .flat_map(|e| e.footprint.iter().copied())
        .collect();
    let vulnerability = read_vulnerability(&args.vulnerability)?;
    let exposure = read_exposure(&args.exposure, &footprint_cells, &vulnerability)?;
    drop(footprint_cells);
    let coverage = exposure.stats();
    if coverage.rows_in_footprints == 0 {
        eprintln!(
            "warning: no exposure row meets an event footprint ({} rows read), so every loss is zero",
            coverage.rows
        );
    }

    let rho = args.damage_correlation;
    let events: Vec<_> = catalog
        .events
        .par_iter()
        .map(|e| {
            let footprint: Vec<(Cell, f64)> = e.footprint.iter().map(|&c| (c, 1.0)).collect();
            (
                e.id.clone(),
                event_year(e.first),
                event_loss(&footprint, &exposure, &vulnerability, rho),
            )
        })
        .collect();
    // The record is the period the files cover, not the years that had a fire:
    // a quiet year at either end is a season too. Give whole years of data.
    let first = loaded.times.first().map_or(0, |t| event_year(*t));
    let last = loaded.times.last().map_or(0, |t| event_year(*t));
    let with_loss = events.iter().filter(|e| e.2.mean > 0.0).count();
    let elt = Elt::build(events, first..=last, args.large_per_season)?;

    let model = match args.model {
        ModelArg::Resample => Model::Resample,
        ModelArg::Parametric => Model::Parametric,
    };
    let settings = Settings {
        years: args.years,
        seed: args.seed,
        model,
        periods: args.periods.clone(),
        reps: args.bootstrap.unwrap_or(match model {
            Model::Resample => 1000,
            Model::Parametric => 200,
        }),
        years_b: 5000,
    };
    let seasons = elt.seasons.len();
    let event_count = elt.rows.len();
    let outcome = run(elt, &settings);

    let out = &args.input.out;
    std::fs::create_dir_all(out)?;
    let mut elt_csv = String::from("event_id,year,rate,mean_loss,sd,max_loss\n");
    for r in outcome.elt.rows.iter().filter(|r| r.mean > 0.0) {
        let _ = writeln!(
            elt_csv,
            "{},{},{},{},{},{}",
            r.id, r.year, r.rate, r.mean, r.sd, r.max
        );
    }
    std::fs::write(out.join("elt.csv"), elt_csv)?;
    let mut ylt_csv = String::from("year_index,n_large_events,max_event_loss,total_loss\n");
    for (i, y) in outcome.ylt.years.iter().enumerate() {
        let _ = writeln!(ylt_csv, "{i},{},{},{}", y.n_large, y.max_event, y.total);
    }
    std::fs::write(out.join("ylt.csv"), ylt_csv)?;
    let mut curves_csv = String::from("period,oep,aep,beyond_record,oep_lo,oep_hi,aep_lo,aep_hi\n");
    for (c, i) in outcome.curves.iter().zip(&outcome.intervals) {
        let ends = match i {
            Some(i) => format!("{},{},{},{}", i.oep_lo, i.oep_hi, i.aep_lo, i.aep_hi),
            None => ",,,".to_string(),
        };
        let _ = writeln!(
            curves_csv,
            "{},{},{},{},{ends}",
            c.period, c.oep, c.aep, c.beyond_record
        );
    }
    std::fs::write(out.join("curves.csv"), curves_csv)?;

    let mut inputs = loaded.inputs;
    inputs.push(hash(&args.exposure)?);
    inputs.push(hash(&args.vulnerability)?);
    let curves: Vec<_> = outcome
        .curves
        .iter()
        .zip(&outcome.intervals)
        .map(|(c, i)| {
            json!({
                "period": c.period, "oep": c.oep, "aep": c.aep,
                "beyond_record": c.beyond_record,
                "interval": i.map(|i| json!({
                    "oep": [i.oep_lo, i.oep_hi], "aep": [i.aep_lo, i.aep_hi]
                })),
            })
        })
        .collect();
    let document = json!({
        "library_version": env!("CARGO_PKG_VERSION"),
        "seed": args.seed,
        "filter": filters(&args.input),
        "linker": linker,
        "inputs": inputs,
        "settings": {
            "model": match model { Model::Resample => "resample", Model::Parametric => "parametric" },
            "years": args.years,
            "damage_correlation": rho,
            "large_per_season": args.large_per_season,
            "bootstrap": settings.reps,
        },
        "exposure": {
            "rows": coverage.rows,
            "rows_in_footprints": coverage.rows_in_footprints,
            "value_in_footprints": coverage.value_in_footprints,
        },
        "parametric": outcome.fit.as_ref().map(|m| json!({
            "frequency": { "mean": m.frequency.mean, "dispersion": m.frequency.dispersion },
            "tail": m.tail.map(|t| json!({
                "threshold": t.threshold, "shape": t.shape, "scale": t.scale,
                "exceed_prob": t.exceed_prob,
            })),
            "body_events": m.body.len(),
        })),
        "result": {
            "first_year": first, "last_year": last, "seasons": seasons,
            "events": event_count, "events_with_loss": with_loss,
            "large_events": outcome.elt.large.len(), "tau": outcome.tau,
            "tail_fitted": outcome.tail_fitted,
            "years_simulated": outcome.ylt.years.len(),
            "aal": outcome.aal, "aal_exact": outcome.aal_exact, "curves": curves,
        },
    });
    std::fs::write(
        out.join("report.json"),
        serde_json::to_string_pretty(&document)? + "\n",
    )?;
    std::fs::write(
        out.join("report.md"),
        markdown(
            &outcome,
            first,
            last,
            with_loss,
            event_count,
            args.large_per_season,
        ),
    )?;
    println!(
        "{event_count} events in {seasons} seasons, {with_loss} with a loss; average annual loss {}; written to {}",
        outcome.aal,
        out.display()
    );
    Ok(())
}

/// Six significant digits at most, without a tail of digits that mean nothing.
fn fmt(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return format!("{x}");
    }
    // Digits before the point, by comparison (no log needed).
    let mut digits = 1_i32;
    let mut limit = 10.0;
    while x.abs() >= limit && digits < 300 {
        digits += 1;
        limit *= 10.0;
    }
    let decimals = (6 - digits).max(0) as usize;
    format!("{x:.decimals$}")
}

fn markdown(
    o: &karhutla_loss::Outcome,
    first: i32,
    last: i32,
    with_loss: usize,
    events: usize,
    large_per_season: usize,
) -> String {
    let mut s = String::from("# Loss curves\n\n");
    let _ = writeln!(
        s,
        "{events} events from {first} to {last}, {with_loss} with a loss. Losses are in the unit \
         of the exposure file. Average annual loss: {} from {} simulated years (the mean of the \
         event table is {}).\n",
        fmt(o.aal),
        o.ylt.years.len(),
        fmt(o.aal_exact)
    );
    let _ = writeln!(
        s,
        "Events with a mean loss below {} are condensed per season; at most {large_per_season} \
         events per season on average are simulated one by one.\n",
        fmt(o.tau)
    );
    s += "| Return period (years) | OEP | AEP | Beyond the record | OEP interval | AEP interval |\n|---|---|---|---|---|---|\n";
    for (c, i) in o.curves.iter().zip(&o.intervals) {
        let (oep, aep) = match i {
            Some(i) => (
                format!("{} to {}", fmt(i.oep_lo), fmt(i.oep_hi)),
                format!("{} to {}", fmt(i.aep_lo), fmt(i.aep_hi)),
            ),
            None => ("none".to_string(), "none".to_string()),
        };
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {oep} | {aep} |",
            c.period,
            fmt(c.oep),
            fmt(c.aep),
            if c.beyond_record { "yes" } else { "no" }
        );
    }
    s += "\nA period beyond the record is not backed by data. With a few seasons the curve is a \
          staircase with one step per season, and a return period near the record length reads \
          the largest seasons.\n\n\
          The intervals are 2.5% to 97.5% percentiles of a bootstrap over the seasons. They do \
          not include the uncertainty of each event's damage, of the exposure or of the damage \
          curves, and for the resample model their upper end cannot exceed the worst season, so \
          near the record length they understate the upper uncertainty.\n";
    if let Some(m) = &o.fit {
        let _ = writeln!(
            s,
            "\nThe parametric model is fitted to the large events (above the condensing \
             threshold), so its tail and its counts depend on `--large-per-season` (here \
             {large_per_season}); the small events are condensed and drawn independently of \
             the number of large events. Frequency: {:.1} large events a season, dispersion {:.2}.",
            m.frequency.mean, m.frequency.dispersion
        );
        match m.tail {
            Some(t) if t.shape >= 0.5 => {
                let _ = writeln!(
                    s,
                    "The fitted tail has shape {:.2}: the variance of one event loss is \
                     infinite, and the curves beyond the record are very uncertain.",
                    t.shape
                );
            }
            Some(_) => {}
            None => s += "No tail could be fitted (fewer than 30 events above the threshold).\n",
        }
    }
    s
}

fn demo_exposure(args: &DemoArgs) -> Result<(), CliError> {
    let Some(peat_path) = &args.input.peat else {
        return Err("--peat is required".into());
    };
    if !(args.value_peat.is_finite()
        && args.value_peat >= 0.0
        && args.value_other.is_finite()
        && args.value_other >= 0.0)
    {
        return Err("the values must be numbers of at least zero".into());
    }
    let loaded = args.input.load()?;
    loaded.require_snpp()?;
    if loaded.detections.is_empty() {
        return Err("no detections left after filtering".into());
    }
    let catalog = track(&loaded.detections, &args.link.linker());
    let cells: BTreeSet<Cell> = catalog
        .events
        .iter()
        .flat_map(|e| e.footprint.iter().copied())
        .collect();
    let peat = Raster::read_window(peat_path, area(&loaded.detections))?;
    let mut csv = String::from("lat,lon,class,value\n");
    for cell in cells {
        let (lat, lon) = cell_center(cell);
        let (class, per_ha) = if peat.sample(lat, lon) == Some(1) {
            ("peat", args.value_peat)
        } else {
            ("other", args.value_other)
        };
        let _ = writeln!(csv, "{lat:.6},{lon:.6},{class},{}", per_ha * CELL_HA);
    }
    std::fs::create_dir_all(&args.input.out)?;
    std::fs::write(args.input.out.join("exposure.csv"), csv)?;
    println!(
        "example exposure (invented values) written to {}",
        args.input.out.join("exposure.csv").display()
    );
    Ok(())
}
