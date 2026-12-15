//! Arguments and loading shared by all commands.
use clap::Args;
use karhutla_core::{BBox, Catalog, CellSampler, Detection, FilterReport, Satellite, UtcMinutes};
use karhutla_events::{annotate, filter, FilterConfig, SpaceTimeLinker};
use karhutla_io::{read_firms, InputHash, Raster};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub type CliError = Box<dyn std::error::Error>;

#[derive(Args)]
pub struct InputArgs {
    /// FIRMS VIIRS CSV files, or a directory of them (every `.csv` inside).
    /// Several may follow one `--input`, and the flag may repeat.
    #[arg(long, required = true, num_args = 1..)]
    pub input: Vec<PathBuf>,
    /// Output directory.
    #[arg(long)]
    pub out: PathBuf,
    /// Keep only detections inside west,south,east,north (degrees).
    #[arg(long, value_parser = parse_bbox, allow_hyphen_values = true)]
    pub bbox: Option<BBox>,
    /// GeoTIFF where 1 marks peat.
    #[arg(long)]
    pub peat: Option<PathBuf>,
    /// GeoTIFF of land-cover class codes.
    #[arg(long)]
    pub landcover: Option<PathBuf>,
    /// Keep low-confidence detections.
    #[arg(long)]
    pub keep_low_confidence: bool,
    /// Number of threads; the result does not depend on it.
    #[arg(long)]
    pub threads: Option<usize>,
}

#[derive(Args)]
pub struct LinkArgs {
    /// Linking distance in metres.
    #[arg(long, default_value_t = 1000.0, value_parser = parse_radius)]
    pub radius_m: f64,
    /// Longest time between linked detections, in days.
    #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(i64).range(0..=365))]
    pub gap_days: i64,
}

impl LinkArgs {
    pub fn linker(&self) -> SpaceTimeLinker {
        SpaceTimeLinker {
            radius_m: self.radius_m,
            max_gap_minutes: self.gap_days * 1440,
        }
    }
}

/// Fill peat and land-cover shares from the rasters named on the command line.
pub fn annotate_from(input: &InputArgs, catalog: &mut Catalog) -> Result<(), CliError> {
    let peat = raster_for(input.peat.as_deref(), catalog)?;
    let landcover = raster_for(input.landcover.as_deref(), catalog)?;
    annotate(
        catalog,
        peat.as_ref().map(|r| r as &dyn CellSampler),
        landcover.as_ref().map(|r| r as &dyn CellSampler),
    );
    Ok(())
}

/// A box around every detection, with room for the cells next to them.
pub fn area(detections: &[Detection]) -> BBox {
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

/// The files named by `--input`: a directory stands for the `.csv` files in
/// it, by name.
pub fn input_files(given: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
    let mut files = Vec::new();
    for path in given {
        if !path.is_dir() {
            files.push(path.clone());
            continue;
        }
        let mut inside: Vec<PathBuf> = std::fs::read_dir(path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("csv")))
            .collect();
        if inside.is_empty() {
            return Err(format!("{}: no .csv file in this directory", path.display()).into());
        }
        inside.sort();
        files.extend(inside);
    }
    Ok(files)
}

pub struct Loaded {
    pub detections: Vec<Detection>,
    pub report: FilterReport,
    pub filter_config: FilterConfig,
    pub inputs: Vec<InputHash>,
    /// Times with any detection in the files, before filtering.
    pub times: BTreeSet<UtcMinutes>,
    /// Satellites in the files, before filtering.
    pub satellites: BTreeSet<Satellite>,
}

impl Loaded {
    /// A report covers one satellite: two of them see different hotspots, and
    /// their counts cannot be added. Returns the one satellite in the files.
    pub fn one_satellite(&self) -> Result<Satellite, CliError> {
        let mut all = self.satellites.iter().copied();
        match (all.next(), all.next()) {
            (Some(first), None) => Ok(first),
            (Some(_), Some(_)) => Err(format!(
                "the input has more than one satellite ({}); a report uses one satellite at a time, so run it once per satellite",
                self.satellites.iter().map(|s| s.code()).collect::<Vec<_>>().join(", ")
            )
            .into()),
            (None, _) => Err("the input has no detections".into()),
        }
    }

    /// The hazard and spread models were fitted on one sensor. Another one adds
    /// detections and would read as more fire.
    pub fn require_snpp(&self) -> Result<(), CliError> {
        match self.satellites.iter().find(|&&s| s != Satellite::SNpp) {
            Some(s) => Err(format!(
                "this model uses S-NPP only, and the input also has satellite {}",
                s.code()
            )
            .into()),
            None => Ok(()),
        }
    }
}

impl InputArgs {
    pub fn init_threads(&self) -> Result<(), CliError> {
        if let Some(n) = self.threads {
            rayon::ThreadPoolBuilder::new()
                .num_threads(n)
                .build_global()?;
        }
        Ok(())
    }

    pub fn load(&self) -> Result<Loaded, CliError> {
        let mut all = Vec::new();
        let mut inputs = Vec::new();
        for path in &input_files(&self.input)? {
            all.extend(read_firms(path)?);
            inputs.push(hash(path)?);
        }
        for path in self.peat.iter().chain(&self.landcover) {
            inputs.push(hash(path)?);
        }
        inputs.sort_by(|a, b| (&a.sha256, &a.file_name).cmp(&(&b.sha256, &b.file_name)));
        let filter_config = FilterConfig {
            drop_low_confidence: !self.keep_low_confidence,
            bbox: self.bbox,
            ..Default::default()
        };
        let times = all.iter().map(|d| d.time).collect();
        let satellites = all.iter().map(|d| d.satellite).collect();
        let (detections, report) = filter(all, &filter_config);
        Ok(Loaded {
            detections,
            report,
            filter_config,
            inputs,
            times,
            satellites,
        })
    }
}

/// The filters that decide which detections a report was made from.
pub fn filters(input: &InputArgs) -> serde_json::Value {
    serde_json::json!({
        "keep_low_confidence": input.keep_low_confidence,
        "bbox": input.bbox.map(|b| [b.west, b.south, b.east, b.north]),
    })
}

/// Year ranges written as first:last.
pub fn parse_years(s: &str) -> Result<std::ops::RangeInclusive<i32>, String> {
    s.split_once(':')
        .and_then(|(a, b)| Some(a.parse().ok()?..=b.parse().ok()?))
        .filter(|r| !r.is_empty() && *r.start() >= 1900 && *r.end() <= 2200)
        .ok_or_else(|| "expected first:last years, such as 2015:2018".into())
}

/// Hash in blocks: rasters can be large.
pub fn hash(path: &Path) -> Result<InputHash, CliError> {
    let mut hasher = Sha256::new();
    let mut file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    std::io::copy(&mut file, &mut hasher)?;
    Ok(InputHash {
        file_name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        sha256: hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    })
}

/// Load the window of `path` that covers every footprint in the catalog.
pub fn raster_for(path: Option<&Path>, catalog: &Catalog) -> Result<Option<Raster>, CliError> {
    let Some(path) = path else { return Ok(None) };
    let mut boxes = catalog.events.iter().map(|e| e.bbox);
    let Some(first) = boxes.next() else {
        return Ok(None);
    };
    let mut all = boxes.fold(first, |a, b| BBox {
        west: a.west.min(b.west),
        south: a.south.min(b.south),
        east: a.east.max(b.east),
        north: a.north.max(b.north),
    });
    // Footprints reach a few kilometres beyond the detection centres.
    const MARGIN: f64 = 0.1;
    all.west -= MARGIN;
    all.south -= MARGIN;
    all.east += MARGIN;
    all.north += MARGIN;
    Ok(Some(Raster::read_window(path, all)?))
}

pub fn parse_bbox(s: &str) -> Result<BBox, String> {
    let v: Vec<f64> = s
        .split(',')
        .map(|p| {
            p.trim()
                .parse::<f64>()
                .map_err(|_| format!("`{p}` is not a number"))
        })
        .collect::<Result<_, _>>()?;
    match v[..] {
        [west, south, east, north]
            if west < east
                && south < north
                && (-180.0..=180.0).contains(&west)
                && (-180.0..=180.0).contains(&east)
                && (-90.0..=90.0).contains(&south)
                && (-90.0..=90.0).contains(&north) =>
        {
            Ok(BBox {
                west,
                south,
                east,
                north,
            })
        }
        _ => Err("expected west,south,east,north in degrees".into()),
    }
}

fn parse_radius(s: &str) -> Result<f64, String> {
    s.parse::<f64>()
        .ok()
        .filter(|r| r.is_finite() && *r > 0.0 && *r <= 100_000.0)
        .ok_or_else(|| "expected metres between 0 and 100000".into())
}
