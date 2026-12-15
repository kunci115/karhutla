//! `karhutla report`: the fire history of one area, or of every feature of a
//! collection.
use crate::common::{filters, CliError, InputArgs, LinkArgs};
use karhutla_core::BBox;
use karhutla_events::track;
use karhutla_io::Raster;
use karhutla_report::{area_report, burn_years, data_gaps, peat_info, Area, AreaReport, DataGap};
use serde_json::json;
use std::fmt::Write as _;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    #[command(flatten)]
    input: InputArgs,
    #[command(flatten)]
    link: LinkArgs,
    /// GeoJSON Polygon or MultiPolygon of the area (a Feature or a
    /// FeatureCollection also works; its features are reported as one area).
    #[arg(long)]
    area: PathBuf,
    /// One report for each feature of a FeatureCollection instead of one for
    /// all of them: writes reports.jsonl and summary.csv. Events are linked
    /// once for the whole run.
    #[arg(long)]
    per_feature: bool,
    /// A burned-area map of one year, as `YEAR=PATH`: a GeoTIFF where 1 marks
    /// burned. Repeat the flag for more years; several maps of one year (the
    /// months of INPE, say) are united. The report gets `burned_ha` for those
    /// years and the ratio of the hotspot footprint to it.
    #[arg(long, value_name = "YEAR=PATH", value_parser = parse_burned)]
    burned: Vec<(i32, PathBuf)>,
    /// With `--per-feature`: add the years with a hotspot from this year on
    /// (inclusive) and the hectares under hotspots in those years to
    /// `summary.csv`, for example 2021 for a screening against the cut-off year
    /// of a supply-chain rule.
    #[arg(long)]
    since: Option<i32>,
    /// Return periods in years.
    #[arg(long, value_delimiter = ',', default_values_t = [2.0, 5.0, 10.0, 20.0, 50.0])]
    periods: Vec<f64>,
}

fn parse_burned(text: &str) -> Result<(i32, PathBuf), String> {
    let bad = || format!("`{text}` is not YEAR=PATH, for example 2019=burned_2019.tif");
    let (year, path) = text.split_once('=').ok_or_else(bad)?;
    Ok((year.trim().parse().map_err(|_| bad())?, PathBuf::from(path)))
}

/// A share for a CSV cell, empty when it is not known.
fn share(x: Option<f64>) -> String {
    x.map(|v| v.to_string()).unwrap_or_default()
}

/// One field of a CSV line, quoted when it has to be.
fn csv(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

pub fn run(args: &Args) -> Result<(), CliError> {
    args.input.init_threads()?;
    if args.input.landcover.is_some() {
        return Err("--landcover is not used by `karhutla report`; leave it out".into());
    }
    let named = |e: &dyn std::fmt::Display| format!("{}: {e}", args.area.display());
    let text = std::fs::read_to_string(&args.area).map_err(|e| named(&e))?;
    let areas = if args.per_feature {
        Area::features(&text).map_err(|e| named(&e))?
    } else {
        vec![Area::from_geojson(&text).map_err(|e| named(&e))?]
    };

    let loaded = args.input.load()?;
    let satellite = loaded.one_satellite()?;
    // The record is the period the files cover, not the years that had a fire.
    let (Some(first), Some(last)) = (loaded.times.first(), loaded.times.last()) else {
        return Err("the input has no detections".into());
    };
    let record = first.parts().0 as i32..=last.parts().0 as i32;
    let days = loaded.times.iter().map(|t| t.day()).collect();
    let gaps: Vec<DataGap> = data_gaps(&days, record.clone());
    // The maps are read once, over the box of every area.
    let union_box = || -> Result<BBox, CliError> {
        let mut all = areas.iter().map(Area::bbox);
        let first = all.next().ok_or("the area file has no feature")?;
        Ok(all.fold(first, |a, b| BBox {
            west: a.west.min(b.west),
            south: a.south.min(b.south),
            east: a.east.max(b.east),
            north: a.north.max(b.north),
        }))
    };
    let peat = match &args.input.peat {
        Some(path) => Some(Raster::read_window(path, union_box()?)?),
        None => None,
    };
    let mut burned_maps: std::collections::BTreeMap<i32, Vec<Raster>> = Default::default();
    let mut burned_inputs = Vec::new();
    if !args.burned.is_empty() {
        let bbox = union_box()?;
        for (year, path) in &args.burned {
            burned_maps
                .entry(*year)
                .or_default()
                .push(Raster::read_window(path, bbox)?);
            burned_inputs.push(crate::common::hash(path)?);
        }
    }
    // Hectares burned in `area` in one year: the pixels of the year's maps
    // whose centre is inside it, each counted once.
    let burned_ha = |area: &Area, maps: &[Raster]| -> f64 {
        let bbox = area.bbox();
        let mut seen = std::collections::HashSet::new();
        let mut ha = 0.0;
        for map in maps {
            map.for_each_in(bbox, &mut |lat, lon, v| {
                if v == 1 && area.contains(lat, lon) {
                    let key = ((lat * 1e6).round() as i64, (lon * 1e6).round() as i64);
                    if seen.insert(key) {
                        ha += map.pixel_ha(lat);
                    }
                }
            });
        }
        ha
    };
    let linker = args.link.linker();
    let catalog = track(&loaded.detections, &linker);
    let report_of = |area: &Area| -> Result<AreaReport, String> {
        let mut report = area_report(area, &catalog, record.clone(), &args.periods)
            .map_err(|e| e.to_string())?;
        report
            .set_data_gaps(gaps.clone())
            .map_err(|e| e.to_string())?;
        report.set_satellite(satellite.name());
        if let Some(raster) = &peat {
            let info =
                peat_info(area, &catalog, record.clone(), raster).map_err(|e| e.to_string())?;
            report.set_peat(info);
        }
        if !burned_maps.is_empty() {
            let by_year: Vec<(i32, f64)> = burned_maps
                .iter()
                .map(|(year, maps)| (*year, burned_ha(area, maps)))
                .collect();
            report.set_burned(&by_year);
        }
        Ok(report)
    };

    let mut inputs = loaded.inputs;
    inputs.extend(burned_inputs);
    inputs.push(crate::common::hash(&args.area)?);
    inputs.sort_by(|a, b| (&a.sha256, &a.file_name).cmp(&(&b.sha256, &b.file_name)));
    let run = json!({
        "library_version": env!("CARGO_PKG_VERSION"),
        "inputs": inputs,
        "filter": filters(&args.input),
        "linker": linker,
        "satellite": satellite.name(),
    });
    let out = &args.input.out;
    std::fs::create_dir_all(out)?;

    if args.per_feature {
        let mut lines = String::new();
        let mut summary = String::from(
            "feature,name,area_ha,seasons,years_with_fire,mean_annual_footprint_ha,worst_year,worst_year_footprint_ha,error,peat_area_share,peat_footprint_share",
        );
        if let Some(y) = args.since {
            summary += &format!(",years_with_fire_since_{y},footprint_ha_since_{y}");
        }
        if !args.burned.is_empty() {
            summary += ",burned_ha_total,footprint_to_burned";
        }
        summary.push('\n');
        let mut failed = 0;
        for (i, area) in areas.iter().enumerate() {
            let name = area.name.as_deref().unwrap_or_default();
            match report_of(area) {
                Ok(r) => {
                    let _ = writeln!(
                        lines,
                        "{}",
                        json!({ "feature": i, "name": area.name, "report": r, "error": null })
                    );
                    let _ = writeln!(
                        summary,
                        "{i},{},{},{},{},{},{},{},,{},{}{}{}",
                        csv(name),
                        r.area.area_ha,
                        r.record.seasons,
                        r.summary.years_with_fire,
                        r.summary.mean_annual_footprint_ha,
                        r.summary
                            .worst_year
                            .map(|y| y.to_string())
                            .unwrap_or_default(),
                        r.summary.worst_year_footprint_ha,
                        share(r.peat.and_then(|p| p.area_share)),
                        share(r.peat.and_then(|p| p.footprint_share)),
                        args.since.map_or(String::new(), |since| {
                            let from: Vec<_> = r
                                .years
                                .iter()
                                .filter(|y| y.year >= since && y.footprint_ha > 0.0)
                                .collect();
                            format!(
                                ",{},{}",
                                from.len(),
                                from.iter().map(|y| y.footprint_ha).sum::<f64>()
                            )
                        }),
                        if args.burned.is_empty() {
                            String::new()
                        } else {
                            format!(
                                ",{},{}",
                                r.years.iter().filter_map(|y| y.burned_ha).sum::<f64>(),
                                share(r.burned.as_ref().and_then(|b| b.footprint_to_burned))
                            )
                        },
                    );
                }
                Err(e) => {
                    failed += 1;
                    let _ = writeln!(
                        lines,
                        "{}",
                        json!({ "feature": i, "name": area.name, "report": null, "error": e })
                    );
                    let _ = writeln!(
                        summary,
                        "{i},{},,,,,,,{},,{}{}",
                        csv(name),
                        csv(&e),
                        if args.since.is_some() { ",," } else { "" },
                        if args.burned.is_empty() { "" } else { ",," }
                    );
                }
            }
        }
        std::fs::write(out.join("reports.jsonl"), lines)?;
        std::fs::write(out.join("summary.csv"), summary)?;
        std::fs::write(
            out.join("run.json"),
            serde_json::to_string_pretty(&run)? + "\n",
        )?;
        println!(
            "{} features reported, {failed} could not be; reports.jsonl and summary.csv written to {}",
            areas.len() - failed,
            out.display()
        );
        return Ok(());
    }

    let area = &areas[0];
    let report = report_of(area).map_err(|e| named(&e))?;
    let mut value = serde_json::to_value(&report)?;
    value["run"] = run;
    std::fs::write(
        out.join("report.json"),
        serde_json::to_string_pretty(&value)? + "\n",
    )?;
    std::fs::write(out.join("report.md"), report.to_markdown())?;
    // For a map: one point per cell that was under a footprint.
    let mut cells = String::from("lat,lon,years\n");
    for c in burn_years(area, &catalog, record).map_err(|e| named(&e))? {
        let _ = writeln!(cells, "{:.5},{:.5},{}", c.lat, c.lon, c.years);
    }
    std::fs::write(out.join("cells.csv"), cells)?;
    println!(
        "{}: hotspots detected in {} of {} years, mean footprint {:.1} ha a year; report written to {}",
        report.area.name.as_deref().unwrap_or("area"),
        report.summary.years_with_fire,
        report.record.seasons,
        report.summary.mean_annual_footprint_ha,
        out.display()
    );
    Ok(())
}
