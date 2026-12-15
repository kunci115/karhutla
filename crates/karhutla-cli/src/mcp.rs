//! `karhutla mcp`: a Model Context Protocol server on stdin and stdout, so an
//! agent can ask for the fire history of an area. Messages are JSON-RPC 2.0, one
//! per line. The hotspot files are read on the first request and kept in
//! memory (about 1.2 GB for Indonesia 2012–2025), and nothing is written.
use crate::common::{hash, input_files, CliError};
use karhutla_core::{Catalog, Satellite};
use karhutla_events::{filter, track, FilterConfig, SpaceTimeLinker};
use karhutla_io::{read_firms, InputHash};
use karhutla_report::{area_report, data_gaps, Area, DataGap};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;

const PROTOCOL: &str = "2025-03-26";

#[derive(clap::Args)]
pub struct Args {
    /// FIRMS VIIRS CSV files of one satellite (S-NPP, NOAA-20 or NOAA-21), or a
    /// directory of them. The record is the years these files cover.
    #[arg(long, required = true, num_args = 1..)]
    input: Vec<PathBuf>,
}

struct Data {
    catalog: Catalog,
    satellite: Satellite,
    record: std::ops::RangeInclusive<i32>,
    gaps: Vec<DataGap>,
    inputs: Vec<InputHash>,
    linker: SpaceTimeLinker,
}

fn load(files: &[PathBuf]) -> Result<Data, CliError> {
    let mut all = Vec::new();
    let mut inputs = Vec::new();
    for path in files {
        all.extend(read_firms(path)?);
        inputs.push(hash(path)?);
    }
    inputs.sort_by(|a, b| (&a.sha256, &a.file_name).cmp(&(&b.sha256, &b.file_name)));
    // One satellite per server: two of them see different hotspots, and their
    // counts cannot be added.
    let satellites: std::collections::BTreeSet<Satellite> =
        all.iter().map(|d| d.satellite).collect();
    if satellites.len() > 1 {
        return Err(format!(
            "the input has more than one satellite ({}); a server uses one satellite at a time",
            satellites
                .iter()
                .map(|s| s.code())
                .collect::<Vec<_>>()
                .join(", ")
        )
        .into());
    }
    let satellite = satellites.into_iter().next().unwrap_or(Satellite::SNpp);
    let (Some(first), Some(last)) = (
        all.iter().map(|d| d.time).min(),
        all.iter().map(|d| d.time).max(),
    ) else {
        return Err("the input has no detections".into());
    };
    let record = first.parts().0 as i32..=last.parts().0 as i32;
    let days = all.iter().map(|d| d.time.day()).collect();
    let gaps = data_gaps(&days, record.clone());
    let (kept, _) = filter(all, &FilterConfig::default());
    let linker = SpaceTimeLinker {
        radius_m: 1000.0,
        max_gap_minutes: 5 * 1440,
    };
    Ok(Data {
        catalog: track(&kept, &linker),
        satellite,
        record,
        gaps,
        inputs,
        linker,
    })
}

fn tools() -> Value {
    json!([
        {
            "name": "data_info",
            "description": "What the hotspot data behind this server covers: the first and last year of the record, the days on which the files have no row anywhere (satellite outages, so a year with such days reads low), and the input files with their hashes. Call it before area_report to know the record.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "area_report",
            "description": "The hotspot history of one area from NASA FIRMS VIIRS 375 m data: for each year the number of hotspots, hotspot groups and the hectares under hotspots, the share of the area, the days without satellite data, the worst years ranked, and caveats to show next to the numbers. Hectares under hotspots are NOT burned area (2 to 3 times larger in Indonesia, about half in a Brazil check), a group of hotspots is not a count of fires, and a return period longer than the record is the worst year seen, not a forecast.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "area": {
                        "description": "GeoJSON Polygon, MultiPolygon, Feature or FeatureCollection as an object or as text. Positions are [longitude, latitude] in degrees. At most 2,000,000 cells of 375 m in the bounding box; smaller than one cell is refused.",
                        "oneOf": [{ "type": "object" }, { "type": "string" }]
                    },
                    "periods": {
                        "description": "Return periods in years, each at least 1. Default [2, 5, 10, 20, 50].",
                        "type": "array",
                        "items": { "type": "number", "minimum": 1 }
                    }
                },
                "required": ["area"],
                "additionalProperties": false
            }
        }
    ])
}

fn text_result(body: Result<Value, String>) -> Value {
    let (text, is_error) = match body {
        Ok(v) => (serde_json::to_string(&v).unwrap_or_default(), false),
        Err(e) => (e, true),
    };
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

struct Server {
    files: Vec<PathBuf>,
    data: Option<Result<Data, String>>,
}

impl Server {
    fn data(&mut self) -> Result<&Data, String> {
        if self.data.is_none() {
            self.data =
                Some(load(&self.files).map_err(|e| format!("could not read the data: {e}")));
        }
        match self.data.as_ref() {
            Some(Ok(d)) => Ok(d),
            Some(Err(e)) => Err(e.clone()),
            None => Err("no data".into()),
        }
    }

    fn data_info(&mut self) -> Result<Value, String> {
        let d = self.data()?;
        Ok(json!({
            "satellite": d.satellite.name(),
            "record": { "first_year": d.record.start(), "last_year": d.record.end() },
            "data_gaps": d.gaps,
            "inputs": d.inputs,
            "linker": d.linker,
            "filter": { "keep_low_confidence": false },
        }))
    }

    fn area_report(&mut self, args: &Value) -> Result<Value, String> {
        let area = match &args["area"] {
            Value::Null => return Err("the argument `area` is required (a GeoJSON polygon)".into()),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let periods: Vec<f64> = match &args["periods"] {
            Value::Null => vec![2.0, 5.0, 10.0, 20.0, 50.0],
            Value::Array(list) => list
                .iter()
                .map(|v| {
                    v.as_f64()
                        .ok_or_else(|| "periods must be numbers".to_string())
                })
                .collect::<Result<_, _>>()?,
            _ => return Err("periods must be a list of numbers".into()),
        };
        let area = Area::from_geojson(&area).map_err(|e| e.to_string())?;
        let d = self.data()?;
        let mut report = area_report(&area, &d.catalog, d.record.clone(), &periods)
            .map_err(|e| e.to_string())?;
        report
            .set_data_gaps(d.gaps.clone())
            .map_err(|e| e.to_string())?;
        report.set_satellite(d.satellite.name());
        let mut value = serde_json::to_value(&report).map_err(|e| e.to_string())?;
        value["run"] = json!({
            "library_version": env!("CARGO_PKG_VERSION"),
            "inputs": d.inputs,
            "linker": d.linker,
        });
        Ok(value)
    }

    /// The answer to one message, or `None` for a notification.
    fn handle(&mut self, message: &Value) -> Option<Value> {
        let id = message.get("id").cloned();
        let reply = |body: Value| {
            let mut v = json!({ "jsonrpc": "2.0", "id": id });
            if let (Some(obj), Some(extra)) = (v.as_object_mut(), body.as_object()) {
                obj.extend(extra.clone());
            }
            v
        };
        let method = message["method"].as_str().unwrap_or("");
        // A message without an id is a notification and gets no answer.
        id.as_ref()?;
        Some(match method {
            "initialize" => reply(json!({ "result": {
                "protocolVersion": message["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "karhutla", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Fire history of an area from satellite hotspots. Call data_info for the record, then area_report with a GeoJSON polygon. Hectares under hotspots are not burned area."
            }})),
            "ping" => reply(json!({ "result": {} })),
            "tools/list" => reply(json!({ "result": { "tools": tools() } })),
            "tools/call" => {
                let name = message["params"]["name"].as_str().unwrap_or("");
                let args = &message["params"]["arguments"];
                match name {
                    "data_info" => reply(json!({ "result": text_result(self.data_info()) })),
                    "area_report" => {
                        reply(json!({ "result": text_result(self.area_report(args)) }))
                    }
                    other => reply(json!({ "error": {
                        "code": -32602, "message": format!("unknown tool `{other}`")
                    }})),
                }
            }
            other => reply(json!({ "error": {
                "code": -32601, "message": format!("method `{other}` is not supported")
            }})),
        })
    }
}

pub fn run(args: &Args) -> Result<(), CliError> {
    let files = input_files(&args.input)?;
    for f in &files {
        if !f.is_file() {
            return Err(format!("{}: no such file", f.display()).into());
        }
    }
    let mut server = Server { files, data: None };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(message) => server.handle(&message),
            Err(e) => Some(json!({
                "jsonrpc": "2.0", "id": null,
                "error": { "code": -32700, "message": format!("not JSON: {e}") }
            })),
        };
        if let Some(answer) = answer {
            writeln!(out, "{answer}")?;
            out.flush()?;
        }
    }
    Ok(())
}
