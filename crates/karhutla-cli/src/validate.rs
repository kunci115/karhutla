use crate::common::{hash, CliError, InputArgs, LinkArgs};
use clap::Args;
use karhutla_core::{BBox, CellSampler};
use karhutla_events::track;
use karhutla_io::Raster;
use karhutla_validate::{build_report, burned_fraction, read_points, read_reference, ReportInput};
use serde_json::json;
use std::path::PathBuf;

#[derive(Args)]
pub struct Against {
    /// Burned-area GeoTIFF; any pixel above 0 counts as burned.
    #[arg(long)]
    pub burned: PathBuf,
    /// Reference events: CSV with columns lat,lon,date,event_id.
    #[arg(long)]
    pub reference: Option<PathBuf>,
    /// Labelled points: CSV with columns lat,lon,burned.
    #[arg(long)]
    pub points: Option<PathBuf>,
}

pub fn run(input: &InputArgs, link: &LinkArgs, against: &Against) -> Result<(), CliError> {
    let bbox = input.bbox.ok_or("validate needs --bbox")?;
    let loaded = input.load()?;
    let linker = link.linker();
    let catalog = track(&loaded.detections, &linker);

    let mut files = loaded.inputs;
    for path in [
        Some(&against.burned),
        against.reference.as_ref(),
        against.points.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        files.push(hash(path)?);
    }
    files.sort_by(|a, b| (&a.sha256, &a.file_name).cmp(&(&b.sha256, &b.file_name)));

    let reference = against
        .reference
        .as_deref()
        .map(read_reference)
        .transpose()?;
    // Only reference pixels inside the study box take part.
    let reference = reference.map(|r| {
        r.into_iter()
            .filter(|p| bbox.contains(p.lat, p.lon))
            .collect::<Vec<_>>()
    });
    let points = against.points.as_deref().map(read_points).transpose()?;
    let burned = burned_fraction(&against.burned, bbox)?;
    // Peat is read over the whole study box, not just around the detections:
    // missed burned area can be anywhere in it. The margin covers the cells
    // that reach past the box edge.
    const MARGIN: f64 = 0.01;
    let peat_window = BBox {
        west: bbox.west - MARGIN,
        south: bbox.south - MARGIN,
        east: bbox.east + MARGIN,
        north: bbox.north + MARGIN,
    };
    let peat = input
        .peat
        .as_deref()
        .map(|path| Raster::read_window(path, peat_window))
        .transpose()?;

    let report = build_report(ReportInput {
        catalog: &catalog,
        linker,
        bbox,
        burned: &burned,
        reference: reference.as_deref(),
        peat: peat.as_ref().map(|r| r as &dyn CellSampler),
        points: points.as_deref(),
        config: json!({
            "version": env!("CARGO_PKG_VERSION"),
            "filter": loaded.filter_config,
            "linker": linker,
            "inputs": files,
        }),
    });
    std::fs::create_dir_all(&input.out)?;
    std::fs::write(
        input.out.join("report.json"),
        serde_json::to_string_pretty(&report)? + "\n",
    )?;
    std::fs::write(input.out.join("report.md"), report.to_markdown())?;
    println!("report written to {}", input.out.display());
    Ok(())
}
