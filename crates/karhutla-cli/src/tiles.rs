//! `karhutla tiles`: hotspot files cut into one-degree squares, so a page can
//! fetch only the squares around an area.
use crate::common::{hash, CliError};
use flate2::{write::GzEncoder, Compression};
use karhutla_core::{canonical_cmp, Confidence, DayNight, Detection, Satellite};
use karhutla_io::read_firms;
use serde_json::json;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;

const HEADER: &str =
    "latitude,longitude,scan,track,acq_date,acq_time,satellite,confidence,frp,daynight,type\n";

#[derive(clap::Args)]
pub struct Args {
    /// FIRMS VIIRS CSV files (S-NPP), or a directory of them.
    #[arg(long, required = true, num_args = 1..)]
    input: Vec<PathBuf>,
    /// More S-NPP files, such as a recent period from the FIRMS area API whose
    /// box also holds neighbouring countries. Only rows in a 0.1° cell that
    /// has a hotspot in the `--input` files are kept; the number dropped is in
    /// `index.json` as `extra_rows_dropped`.
    #[arg(long, num_args = 1..)]
    extra_input: Vec<PathBuf>,
    /// Output directory: index.json and tiles/<name>.csv.gz.
    #[arg(long)]
    out: PathBuf,
}

/// The south-west corner of the square, such as `S03_E113`.
pub fn tile_name(lat: f64, lon: f64) -> String {
    let (y, x) = (lat.floor() as i32, lon.floor() as i32);
    format!(
        "{}{:02}_{}{:03}",
        if y < 0 { 'S' } else { 'N' },
        y.abs(),
        if x < 0 { 'W' } else { 'E' },
        x.abs()
    )
}

fn line(d: &Detection, out: &mut String) {
    let (y, m, day, hh, mm) = d.time.parts();
    let _ = writeln!(
        out,
        "{},{},{},{},{y:04}-{m:02}-{day:02},{hh:02}{mm:02},{},{},{},{},{}",
        d.lat,
        d.lon,
        d.scan_km,
        d.track_km,
        d.satellite.code(),
        match d.confidence {
            Confidence::Low => 'l',
            Confidence::Nominal => 'n',
            Confidence::High => 'h',
        },
        d.frp_mw,
        match d.day_night {
            DayNight::Day => 'D',
            DayNight::Night => 'N',
        },
        d.kind.map(|k| k.to_string()).unwrap_or_default()
    );
}

pub fn run(args: &Args) -> Result<(), CliError> {
    let mut rows = Vec::new();
    let mut inputs = Vec::new();
    for path in &crate::common::input_files(&args.input)? {
        rows.extend(read_firms(path)?);
        inputs.push(hash(path)?);
    }
    let known: std::collections::HashSet<(i32, i32)> = rows
        .iter()
        .map(|d| ((d.lat * 10.0).floor() as i32, (d.lon * 10.0).floor() as i32))
        .collect();
    let mut dropped = 0;
    for path in &crate::common::input_files(&args.extra_input)? {
        let extra = read_firms(path)?;
        if let Some(d) = extra.iter().find(|d| d.satellite != Satellite::SNpp) {
            return Err(format!(
                "tiles are S-NPP only, and {} also has satellite {}",
                path.display(),
                d.satellite.code()
            )
            .into());
        }
        let before = rows.len();
        let offered = extra.len();
        rows.extend(extra.into_iter().filter(|d| {
            known.contains(&((d.lat * 10.0).floor() as i32, (d.lon * 10.0).floor() as i32))
        }));
        dropped += offered - (rows.len() - before);
        inputs.push(hash(path)?);
    }
    inputs.sort_by(|a, b| (&a.sha256, &a.file_name).cmp(&(&b.sha256, &b.file_name)));
    if let Some(d) = rows.iter().find(|d| d.satellite != Satellite::SNpp) {
        return Err(format!(
            "tiles are S-NPP only, and the input also has satellite {}",
            d.satellite.code()
        )
        .into());
    }
    let (Some(first), Some(last)) = (
        rows.iter().map(|d| d.time).min(),
        rows.iter().map(|d| d.time).max(),
    ) else {
        return Err("the input has no detections".into());
    };
    rows.sort_by(canonical_cmp);
    let days = rows.iter().map(|d| d.time.day()).collect();
    let record = first.parts().0 as i32..=last.parts().0 as i32;
    let gaps = karhutla_report::data_gaps(&days, record);

    let mut tiles: BTreeMap<String, String> = BTreeMap::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for d in &rows {
        let name = tile_name(d.lat, d.lon);
        line(
            d,
            tiles
                .entry(name.clone())
                .or_insert_with(|| HEADER.to_string()),
        );
        *counts.entry(name).or_default() += 1;
    }

    let dir = args.out.join("tiles");
    std::fs::create_dir_all(&dir)?;
    let mut listed = serde_json::Map::new();
    let mut total_bytes = 0;
    for (name, text) in &tiles {
        // The gzip header carries no time or file name, so bytes repeat.
        let mut gz = GzEncoder::new(Vec::new(), Compression::best());
        gz.write_all(text.as_bytes())?;
        let bytes = gz.finish()?;
        total_bytes += bytes.len();
        listed.insert(
            name.clone(),
            json!({ "rows": counts[name], "bytes": bytes.len() }),
        );
        std::fs::write(dir.join(format!("{name}.csv.gz")), bytes)?;
    }
    let index = json!({
        "schema": "karhutla.tiles/1",
        "source": "NASA FIRMS VIIRS 375 m active fire, S-NPP",
        "first_year": first.parts().0,
        "last_year": last.parts().0,
        "rows": rows.len(),
        "tile_deg": 1,
        "last_day": last.to_iso()[..10],
        "extra_rows_dropped": dropped,
        "data_gaps": gaps,
        "tiles": listed,
        "inputs": inputs,
    });
    std::fs::write(
        args.out.join("index.json"),
        serde_json::to_string_pretty(&index)? + "\n",
    )?;
    println!(
        "{} rows in {} tiles, {:.1} MB, written to {}",
        rows.len(),
        tiles.len(),
        total_bytes as f64 / 1e6,
        args.out.display()
    );
    Ok(())
}
