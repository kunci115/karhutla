//! `karhutla report`: the fire history of one area.
use crate::common::{filters, CliError, InputArgs, LinkArgs};
use karhutla_events::track;
use karhutla_report::{area_report, Area};
use serde_json::json;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    #[command(flatten)]
    input: InputArgs,
    #[command(flatten)]
    link: LinkArgs,
    /// GeoJSON Polygon or MultiPolygon of the area (a Feature or a
    /// FeatureCollection also works).
    #[arg(long)]
    area: PathBuf,
    /// Return periods in years.
    #[arg(long, value_delimiter = ',', default_values_t = [2.0, 5.0, 10.0, 20.0, 50.0])]
    periods: Vec<f64>,
}

pub fn run(args: &Args) -> Result<(), CliError> {
    args.input.init_threads()?;
    let named = |e: &dyn std::fmt::Display| format!("{}: {e}", args.area.display());
    let text = std::fs::read_to_string(&args.area).map_err(|e| named(&e))?;
    let area = Area::from_geojson(&text).map_err(|e| named(&e))?;

    let loaded = args.input.load()?;
    loaded.require_snpp()?;
    // The record is the period the files cover, not the years that had a fire.
    let (Some(first), Some(last)) = (loaded.times.first(), loaded.times.last()) else {
        return Err("the input has no detections".into());
    };
    let record = first.parts().0 as i32..=last.parts().0 as i32;
    let linker = args.link.linker();
    let catalog = track(&loaded.detections, &linker);
    let report = area_report(&area, &catalog, record, &args.periods).map_err(|e| named(&e))?;

    let mut inputs = loaded.inputs;
    inputs.push(crate::common::hash(&args.area)?);
    inputs.sort_by(|a, b| (&a.sha256, &a.file_name).cmp(&(&b.sha256, &b.file_name)));
    let mut value = serde_json::to_value(&report)?;
    value["run"] = json!({
        "library_version": env!("CARGO_PKG_VERSION"),
        "inputs": inputs,
        "filter": filters(&args.input),
        "linker": linker,
    });
    let out = &args.input.out;
    std::fs::create_dir_all(out)?;
    std::fs::write(
        out.join("report.json"),
        serde_json::to_string_pretty(&value)? + "\n",
    )?;
    std::fs::write(out.join("report.md"), report.to_markdown())?;
    println!(
        "{}: fire detected in {} of {} years, mean footprint {:.1} ha a year; report written to {}",
        report.area.name.as_deref().unwrap_or("area"),
        report.summary.years_with_fire,
        report.record.seasons,
        report.summary.mean_annual_footprint_ha,
        out.display()
    );
    Ok(())
}
