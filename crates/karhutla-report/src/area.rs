//! An area of interest read from GeoJSON.
use crate::ReportError;
use karhutla_core::geo::{cell_center, cell_x, cell_y, Cell};
use karhutla_core::BBox;
use serde_json::Value;
use std::collections::BTreeSet;

/// More cells than this in the bounding box is refused: about 28 million
/// hectares, larger than any province.
const MAX_BOX_CELLS: i64 = 2_000_000;

/// A ring of `(lon, lat)` positions; the last repeats the first.
type Ring = Vec<(f64, f64)>;

/// One or more polygons, each an outer ring and its holes.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub name: Option<String>,
    polygons: Vec<Vec<Ring>>,
}

fn fail<T>(message: impl Into<String>) -> Result<T, ReportError> {
    Err(ReportError::Data(message.into()))
}

fn ring(v: &Value) -> Result<Ring, ReportError> {
    let Some(positions) = v.as_array() else {
        return fail("a polygon ring must be a list of positions");
    };
    let mut out = Vec::with_capacity(positions.len());
    for p in positions {
        let pair = p.as_array().map(Vec::as_slice).unwrap_or_default();
        let (Some(lon), Some(lat)) = (
            pair.first().and_then(Value::as_f64),
            pair.get(1).and_then(Value::as_f64),
        ) else {
            return fail("a position must be [longitude, latitude]");
        };
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return fail(format!(
                "position [{lon}, {lat}] is not on the globe; GeoJSON order is longitude, latitude"
            ));
        }
        out.push((lon, lat));
    }
    if out.len() < 4 {
        return fail("a polygon ring needs at least 4 positions");
    }
    if out.first() != out.last() {
        return fail("a polygon ring must be closed: the last position repeats the first");
    }
    Ok(out)
}

fn polygon(v: &Value) -> Result<Vec<Ring>, ReportError> {
    let Some(rings) = v.as_array().filter(|r| !r.is_empty()) else {
        return fail("a Polygon needs at least one ring");
    };
    rings.iter().map(ring).collect()
}

fn collect(
    v: &Value,
    polygons: &mut Vec<Vec<Ring>>,
    name: &mut Option<String>,
) -> Result<(), ReportError> {
    match v["type"].as_str() {
        Some("FeatureCollection") => {
            for f in v["features"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
            {
                collect(f, polygons, name)?;
            }
        }
        Some("Feature") => {
            if name.is_none() {
                *name = v["properties"]["name"].as_str().map(str::to_string);
            }
            collect(&v["geometry"], polygons, name)?;
        }
        Some("Polygon") => polygons.push(polygon(&v["coordinates"])?),
        Some("MultiPolygon") => {
            for p in v["coordinates"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
            {
                polygons.push(polygon(p)?);
            }
        }
        Some(other) => {
            return fail(format!(
                "the area must be a Polygon or MultiPolygon, not a {other}"
            ))
        }
        None => return fail("this is not GeoJSON: no `type`"),
    }
    Ok(())
}

/// Even-odd rule in the longitude-latitude plane.
fn inside(ring: &Ring, lat: f64, lon: f64) -> bool {
    let mut odd = false;
    for w in ring.windows(2) {
        let ((x1, y1), (x2, y2)) = (w[0], w[1]);
        if (y1 > lat) != (y2 > lat) && lon < x1 + (lat - y1) / (y2 - y1) * (x2 - x1) {
            odd = !odd;
        }
    }
    odd
}

impl Area {
    /// A GeoJSON Polygon, MultiPolygon, Feature or FeatureCollection. The name
    /// is the `name` property of the first feature that has one. Edges are
    /// straight lines in longitude and latitude; an area across the 180th
    /// meridian is not supported.
    pub fn from_geojson(text: &str) -> Result<Self, ReportError> {
        let v: Value = serde_json::from_str(text)
            .map_err(|e| ReportError::Data(format!("the area is not valid GeoJSON: {e}")))?;
        let (mut polygons, mut name) = (Vec::new(), None);
        collect(&v, &mut polygons, &mut name)?;
        if polygons.is_empty() {
            return fail("the area has no polygon");
        }
        Ok(Self { name, polygons })
    }

    /// Each feature of a FeatureCollection as its own area, in file order,
    /// with its own `name`. Anything else is one area, as in `from_geojson`.
    pub fn features(text: &str) -> Result<Vec<Self>, ReportError> {
        let v: Value = serde_json::from_str(text)
            .map_err(|e| ReportError::Data(format!("the area is not valid GeoJSON: {e}")))?;
        if v["type"].as_str() != Some("FeatureCollection") {
            return Ok(vec![Self::from_geojson(text)?]);
        }
        let list = v["features"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if list.is_empty() {
            return fail("the area has no polygon");
        }
        list.iter()
            .enumerate()
            .map(|(i, f)| {
                let (mut polygons, mut name) = (Vec::new(), None);
                collect(f, &mut polygons, &mut name)
                    .map_err(|e| ReportError::Data(format!("feature {i}: {e}")))?;
                if polygons.is_empty() {
                    return fail(format!("feature {i}: the area has no polygon"));
                }
                Ok(Self { name, polygons })
            })
            .collect()
    }

    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        self.polygons.iter().any(|rings| {
            inside(&rings[0], lat, lon) && !rings[1..].iter().any(|h| inside(h, lat, lon))
        })
    }

    pub fn bbox(&self) -> BBox {
        let mut b = BBox {
            west: f64::MAX,
            south: f64::MAX,
            east: f64::MIN,
            north: f64::MIN,
        };
        for &(lon, lat) in self.polygons.iter().flat_map(|rings| &rings[0]) {
            b.west = b.west.min(lon);
            b.east = b.east.max(lon);
            b.south = b.south.min(lat);
            b.north = b.north.max(lat);
        }
        b
    }

    /// The 375 m cells whose centre lies in the area.
    pub fn cells(&self) -> Result<BTreeSet<Cell>, ReportError> {
        let b = self.bbox();
        let (x0, x1) = (cell_x(b.west), cell_x(b.east));
        let (y0, y1) = (cell_y(b.south), cell_y(b.north));
        let count = (i64::from(x1) - i64::from(x0) + 1) * (i64::from(y1) - i64::from(y0) + 1);
        if count > MAX_BOX_CELLS {
            return fail(format!(
                "the area is too large for one report: its bounding box holds {count} cells of 375 m, and the limit is {MAX_BOX_CELLS}"
            ));
        }
        let mut cells = BTreeSet::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                let cell = Cell { y, x };
                let (lat, lon) = cell_center(cell);
                if self.contains(lat, lon) {
                    cells.insert(cell);
                }
            }
        }
        Ok(cells)
    }
}
