mod calibrate;
mod common;
mod hazard;
mod loss;
mod mcp;
mod report;
mod spread;
mod tiles;
mod validate;

use clap::{Parser, Subcommand};
use common::{annotate_from, CliError, InputArgs, LinkArgs};
use karhutla_events::track;
use karhutla_io::{write_catalog, Manifest};
use serde_json::json;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "karhutla",
    version,
    about = "Fire events from satellite hotspots"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Build a fire-event catalog from FIRMS VIIRS CSV files.
    Events {
        #[command(flatten)]
        input: InputArgs,
        #[command(flatten)]
        link: LinkArgs,
        /// Also write footprints.parquet (GeoParquet 1.1). Needs a build with
        /// `--features parquet`.
        #[arg(long)]
        parquet: bool,
        /// Also write footprints.fgb (FlatGeobuf, with a spatial index). Needs
        /// a build with `--features flatgeobuf`.
        #[arg(long)]
        flatgeobuf: bool,
    },
    /// Score linking radius and gap combinations against a reference.
    Calibrate {
        #[command(flatten)]
        input: InputArgs,
        /// CSV with columns lat,lon,date,event_id.
        #[arg(long)]
        reference: PathBuf,
    },
    /// Compare events and footprints with reference data.
    Validate {
        #[command(flatten)]
        input: InputArgs,
        #[command(flatten)]
        link: LinkArgs,
        #[command(flatten)]
        against: validate::Against,
    },
    /// Weekly probability of a hotspot in each 0.1 degree cell.
    Hazard {
        #[command(subcommand)]
        command: hazard::Command,
    },
    /// Where new hotspots appear near today's fires, a day ahead.
    Spread {
        #[command(subcommand)]
        command: spread::Command,
    },
    /// Event loss table, year loss table and exceedance curves.
    Loss {
        #[command(subcommand)]
        command: loss::Command,
    },
    /// Fire history and return periods of one area, as one JSON report.
    Report(report::Args),
    /// Serve the area report to an AI agent over MCP (stdin and stdout).
    Mcp(mcp::Args),
    /// Cut hotspot files into compressed one-degree tiles for the browser demo.
    Tiles(tiles::Args),
}

fn run_events(
    input: &InputArgs,
    link: &LinkArgs,
    parquet: bool,
    flatgeobuf: bool,
) -> Result<(), CliError> {
    if parquet && !cfg!(feature = "parquet") {
        return Err("this build has no Parquet output; install with `cargo install karhutla-cli --features parquet`".into());
    }
    if flatgeobuf && !cfg!(feature = "flatgeobuf") {
        return Err("this build has no FlatGeobuf output; install with `cargo install karhutla-cli --features flatgeobuf`".into());
    }
    let loaded = input.load()?;
    let linker = link.linker();
    let mut catalog = track(&loaded.detections, &linker);
    annotate_from(input, &mut catalog)?;
    let manifest = Manifest {
        library_version: env!("CARGO_PKG_VERSION").to_string(),
        config: json!({"filter": loaded.filter_config, "linker": linker}),
        inputs: loaded.inputs,
        filter: loaded.report,
    };
    write_catalog(&input.out, &catalog, &manifest)?;
    #[cfg(feature = "parquet")]
    if parquet {
        karhutla_io::write_footprints_parquet(&input.out.join("footprints.parquet"), &catalog)?;
    }
    #[cfg(feature = "flatgeobuf")]
    if flatgeobuf {
        karhutla_io::write_footprints_flatgeobuf(&input.out.join("footprints.fgb"), &catalog)?;
    }
    let out: &PathBuf = &input.out;
    println!(
        "{} detections kept of {}, {} events written to {}",
        manifest.filter.kept,
        manifest.filter.input,
        catalog.events.len(),
        out.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Events {
            input,
            link,
            parquet,
            flatgeobuf,
        } => input
            .init_threads()
            .and_then(|()| run_events(&input, &link, parquet, flatgeobuf)),
        Command::Calibrate { input, reference } => input
            .init_threads()
            .and_then(|()| calibrate::run(&input, &reference)),
        Command::Validate {
            input,
            link,
            against,
        } => input
            .init_threads()
            .and_then(|()| validate::run(&input, &link, &against)),
        Command::Hazard { command } => hazard::run(&command),
        Command::Spread { command } => spread::run(&command),
        Command::Loss { command } => loss::run_command(&command),
        Command::Report(args) => report::run(&args),
        Command::Mcp(args) => mcp::run(&args),
        Command::Tiles(args) => tiles::run(&args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
