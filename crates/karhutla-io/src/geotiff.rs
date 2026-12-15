//! Single-band GeoTIFF in EPSG:4326 (8-bit or 32-bit float), read chunk by chunk.
use crate::{file_name, IoError};
use karhutla_core::{BBox, CellSampler};
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek};
use std::ops::Range;
use std::path::Path;
use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;
use tiff::ColorType;

/// A sample type the reader can decode.
trait Pixel: Copy + Default {
    const COLOR: ColorType;
    fn take(result: DecodingResult) -> Option<Vec<Self>>;
}

impl Pixel for u8 {
    const COLOR: ColorType = ColorType::Gray(8);
    fn take(result: DecodingResult) -> Option<Vec<Self>> {
        match result {
            DecodingResult::U8(v) => Some(v),
            _ => None,
        }
    }
}

impl Pixel for f32 {
    const COLOR: ColorType = ColorType::Gray(32);
    fn take(result: DecodingResult) -> Option<Vec<Self>> {
        match result {
            DecodingResult::F32(v) => Some(v),
            _ => None,
        }
    }
}

struct Image<R: Read + Seek> {
    decoder: Decoder<R>,
    width: u32,
    height: u32,
    /// Longitude of the left edge and latitude of the top edge.
    origin: (f64, f64),
    /// Degrees per pixel, both positive.
    scale: (f64, f64),
    nodata: Option<f64>,
    name: String,
}

impl Image<BufReader<File>> {
    fn open(path: &Path, expected: ColorType) -> Result<Self, IoError> {
        let name = file_name(path);
        let file = File::open(path).map_err(|e| IoError::Io {
            path: name.clone(),
            message: e.to_string(),
        })?;
        Self::from_reader(BufReader::new(file), name, expected)
    }
}

impl<R: Read + Seek> Image<R> {
    fn from_reader(reader: R, name: String, expected: ColorType) -> Result<Self, IoError> {
        let fail = |message: String| IoError::Raster {
            path: name.clone(),
            message,
        };
        // The tile offset table of a national 20 m raster exceeds the default limit.
        let mut decoder = Decoder::new(reader)
            .map_err(|e| fail(format!("this is not a readable GeoTIFF ({e})")))?
            .with_limits(Limits::unlimited());
        let (width, height) = decoder.dimensions().map_err(|e| fail(e.to_string()))?;
        // Tag 262 value 3 is a colour palette, which the decoder cannot read.
        if decoder.get_tag_u32(Tag::PhotometricInterpretation).ok() == Some(3) {
            return Err(fail(
                "colour palette rasters are not supported; remove the palette first: \
                 gdal_calc.py -A in.tif --calc=A --type=Byte --outfile=out.tif \
                 (or gdal_translate through a VRT without its ColorTable)"
                    .into(),
            ));
        }
        let color = decoder.colortype().map_err(|e| fail(e.to_string()))?;
        if color != expected {
            return Err(fail(format!(
                "expected one band of {expected:?}, found {color:?}"
            )));
        }
        let scale = decoder
            .get_tag_f64_vec(Tag::ModelPixelScaleTag)
            .map_err(|_| fail("no pixel scale; rotated rasters are not supported".into()))?;
        let tie = decoder
            .get_tag_f64_vec(Tag::ModelTiepointTag)
            .map_err(|_| fail("no tie point".into()))?;
        let keys = decoder
            .get_tag_u16_vec(Tag::GeoKeyDirectoryTag)
            .map_err(|_| fail("no GeoKey directory".into()))?;
        let epsg = keys
            .as_chunks::<4>()
            .0
            .iter()
            .skip(1)
            .find(|k| k[0] == 2048)
            .map(|k| k[3]);
        if epsg != Some(4326) {
            return Err(fail(format!(
                "expected EPSG:4326 (latitude and longitude in degrees), found {epsg:?}; \
                 reproject it first: gdalwarp -t_srs EPSG:4326 in.tif out.tif"
            )));
        }
        if scale.len() < 2 || tie.len() < 6 || !(scale[0] > 0.0 && scale[1] > 0.0) {
            return Err(fail("invalid georeference".into()));
        }
        let origin = (tie[3] - tie[0] * scale[0], tie[4] + tie[1] * scale[1]);
        let nodata = decoder
            .get_tag_ascii_string(Tag::GdalNodata)
            .ok()
            .and_then(|s| s.trim_end_matches('\0').trim().parse().ok());
        Ok(Self {
            decoder,
            width,
            height,
            origin,
            scale: (scale[0], scale[1]),
            nodata,
            name,
        })
    }

    /// Columns and rows whose pixel centres lie inside `bbox`.
    fn window(&self, bbox: BBox) -> (Range<u32>, Range<u32>) {
        let span = |from: f64, to: f64, size: u32| {
            let start = (from - 0.5).ceil().clamp(0.0, f64::from(size)) as u32;
            let end = ((to - 0.5).floor() + 1.0).clamp(0.0, f64::from(size)) as u32;
            start..end.max(start)
        };
        let cols = span(
            (bbox.west - self.origin.0) / self.scale.0,
            (bbox.east - self.origin.0) / self.scale.0,
            self.width,
        );
        let rows = span(
            (self.origin.1 - bbox.north) / self.scale.1,
            (self.origin.1 - bbox.south) / self.scale.1,
            self.height,
        );
        (cols, rows)
    }

    /// Call `f(row, first_col, values)` for every row piece inside the window,
    /// decoding only the chunks that intersect it.
    fn pieces<T: Pixel>(
        &mut self,
        cols: &Range<u32>,
        rows: &Range<u32>,
        mut f: impl FnMut(u32, u32, &[T]),
    ) -> Result<(), IoError> {
        if cols.is_empty() || rows.is_empty() {
            return Ok(());
        }
        let (cw, ch) = self.decoder.chunk_dimensions();
        let across = self.width.div_ceil(cw);
        for cy in rows.start / ch..=(rows.end - 1) / ch {
            for cx in cols.start / cw..=(cols.end - 1) / cw {
                let index = cy * across + cx;
                let (dw, dh) = self.decoder.chunk_data_dimensions(index);
                let data = self
                    .decoder
                    .read_chunk(index)
                    .map_err(|e| IoError::Raster {
                        path: self.name.clone(),
                        message: e.to_string(),
                    })?;
                let data = T::take(data)
                    .filter(|v| v.len() >= dw as usize * dh as usize)
                    .ok_or_else(|| IoError::Raster {
                        path: self.name.clone(),
                        message: "unexpected chunk".into(),
                    })?;
                let (x0, y0) = (cx * cw, cy * ch);
                let (from, to) = (cols.start.max(x0), cols.end.min(x0 + dw));
                for row in rows.start.max(y0)..rows.end.min(y0 + dh) {
                    let at = ((row - y0) * dw + (from - x0)) as usize;
                    f(row, from, &data[at..at + (to - from) as usize]);
                }
            }
        }
        Ok(())
    }
}

/// Call `f(lat, lon, value)` for each pixel centre inside `bbox`.
/// Pixels are visited chunk by chunk, so the order follows the file layout.
pub fn visit_window(
    path: &Path,
    bbox: BBox,
    f: &mut dyn FnMut(f64, f64, u8),
) -> Result<(), IoError> {
    let mut image = Image::open(path, u8::COLOR)?;
    let (cols, rows) = image.window(bbox);
    let (origin, scale) = (image.origin, image.scale);
    image.pieces(&cols, &rows, |row, first, values: &[u8]| {
        let lat = origin.1 - (f64::from(row) + 0.5) * scale.1;
        for (col, &v) in (first..).zip(values) {
            f(lat, origin.0 + (f64::from(col) + 0.5) * scale.0, v);
        }
    })
}

/// A window of a raster held in memory.
struct Window<T> {
    origin: (f64, f64),
    scale: (f64, f64),
    cols: Range<u32>,
    rows: Range<u32>,
    data: Vec<T>,
    nodata: Option<f64>,
}

impl<T: Pixel> Window<T> {
    fn read(path: &Path, bbox: BBox) -> Result<Self, IoError> {
        Self::from_image(Image::open(path, T::COLOR)?, bbox)
    }

    fn from_image<R: Read + Seek>(mut image: Image<R>, bbox: BBox) -> Result<Self, IoError> {
        // One pixel of margin so points on the window edge still sample.
        let (mx, my) = image.scale;
        let (cols, rows) = image.window(BBox {
            west: bbox.west - mx,
            south: bbox.south - my,
            east: bbox.east + mx,
            north: bbox.north + my,
        });
        let width = cols.len();
        let mut data = vec![T::default(); width * rows.len()];
        image.pieces(&cols, &rows, |row, first, values: &[T]| {
            let at = (row - rows.start) as usize * width + (first - cols.start) as usize;
            data[at..at + values.len()].copy_from_slice(values);
        })?;
        Ok(Self {
            origin: image.origin,
            scale: image.scale,
            cols,
            rows,
            data,
            nodata: image.nodata,
        })
    }

    fn at(&self, lat: f64, lon: f64) -> Option<T> {
        let col = ((lon - self.origin.0) / self.scale.0).floor();
        let row = ((self.origin.1 - lat) / self.scale.1).floor();
        let inside = |v: f64, r: &Range<u32>| v >= f64::from(r.start) && v < f64::from(r.end);
        if !inside(col, &self.cols) || !inside(row, &self.rows) {
            return None;
        }
        let at = (row as u32 - self.rows.start) as usize * self.cols.len()
            + (col as u32 - self.cols.start) as usize;
        Some(self.data[at])
    }
}

/// A window of a categorical raster held in memory.
pub struct Raster(Window<u8>);

impl Raster {
    pub fn read_window(path: &Path, bbox: BBox) -> Result<Self, IoError> {
        Window::read(path, bbox).map(Self)
    }
}

impl Raster {
    /// The same as [`Raster::read_window`], from the bytes of a file already in
    /// memory (a file picked in a browser). `name` is only used in errors.
    pub fn read_window_bytes(name: &str, bytes: &[u8], bbox: BBox) -> Result<Self, IoError> {
        let image = Image::from_reader(Cursor::new(bytes), name.to_string(), u8::COLOR)?;
        Window::from_image(image, bbox).map(Self)
    }

    /// Calls `f(lat, lon, value)` for each pixel whose centre is in `bbox` and
    /// in the window, skipping pixels with the no-data value.
    pub fn for_each_in(&self, bbox: BBox, f: &mut dyn FnMut(f64, f64, u8)) {
        let w = &self.0;
        let first = |v: f64, r: &Range<u32>| (v.floor().max(f64::from(r.start))) as u32;
        let last = |v: f64, r: &Range<u32>| (v.floor().min(f64::from(r.end) - 1.0)).max(-1.0);
        let c0 = first((bbox.west - w.origin.0) / w.scale.0, &w.cols);
        let c1 = last((bbox.east - w.origin.0) / w.scale.0, &w.cols);
        let r0 = first((w.origin.1 - bbox.north) / w.scale.1, &w.rows);
        let r1 = last((w.origin.1 - bbox.south) / w.scale.1, &w.rows);
        if c1 < 0.0 || r1 < 0.0 {
            return;
        }
        for row in r0..=(r1 as u32) {
            let lat = w.origin.1 - (f64::from(row) + 0.5) * w.scale.1;
            for col in c0..=(c1 as u32) {
                let at =
                    (row - w.rows.start) as usize * w.cols.len() + (col - w.cols.start) as usize;
                let v = w.data[at];
                if w.nodata == Some(f64::from(v)) {
                    continue;
                }
                f(lat, w.origin.0 + (f64::from(col) + 0.5) * w.scale.0, v);
            }
        }
    }

    /// Counts the pixels whose centre is in `bbox` and for which `inside` is
    /// true: `(all, with value 1, with another value than 0 and 1)`.
    pub fn count_in(&self, bbox: BBox, inside: &dyn Fn(f64, f64) -> bool) -> (usize, usize, usize) {
        let (mut all, mut ones, mut other) = (0, 0, 0);
        self.for_each_in(bbox, &mut |lat, lon, v| {
            if inside(lat, lon) {
                all += 1;
                ones += usize::from(v == 1);
                other += usize::from(v > 1);
            }
        });
        (all, ones, other)
    }

    /// Area in hectares of one pixel whose centre is at latitude `lat`, for a
    /// raster in degrees.
    pub fn pixel_ha(&self, lat: f64) -> f64 {
        let metres_per_degree = karhutla_core::geo::EARTH_RADIUS_M * std::f64::consts::PI / 180.0;
        let dy = self.0.scale.1 * metres_per_degree;
        let dx = self.0.scale.0 * metres_per_degree * libm::cos(lat.to_radians());
        dx * dy / 10_000.0
    }
}

impl CellSampler for Raster {
    fn sample(&self, lat: f64, lon: f64) -> Option<u8> {
        self.0
            .at(lat, lon)
            .filter(|&v| self.0.nodata != Some(f64::from(v)))
    }
}

/// Hectares burned inside a shape in one year: the pixels with value 1 of all
/// the year's maps whose centre satisfies `inside`, each pixel once however many
/// maps mark it (the months of one year), at its own latitude's area.
pub fn burned_hectares(maps: &[Raster], bbox: BBox, inside: &dyn Fn(f64, f64) -> bool) -> f64 {
    let mut seen = std::collections::HashSet::new();
    let mut ha = 0.0;
    for map in maps {
        map.for_each_in(bbox, &mut |lat, lon, v| {
            if v == 1 && inside(lat, lon) {
                let key = ((lat * 1e6).round() as i64, (lon * 1e6).round() as i64);
                if seen.insert(key) {
                    ha += map.pixel_ha(lat);
                }
            }
        });
    }
    ha
}

/// A window of a 32-bit float raster of amounts, such as rainfall.
pub struct FloatRaster(Window<f32>);

impl FloatRaster {
    pub fn read_window(path: &Path, bbox: BBox) -> Result<Self, IoError> {
        Window::read(path, bbox).map(Self)
    }

    /// A quantity that can be negative, such as a wind component. The file's
    /// "no data" value and non-finite values mark missing data.
    pub fn signed(&self, lat: f64, lon: f64) -> Option<f32> {
        let nodata = self.0.nodata.map(|v| v as f32);
        self.0
            .at(lat, lon)
            .filter(|&v| v.is_finite() && nodata != Some(v))
    }

    /// The file's "no data" value, negative and non-finite values mark missing data.
    pub fn sample(&self, lat: f64, lon: f64) -> Option<f32> {
        let nodata = self.0.nodata.map(|v| v as f32);
        self.0
            .at(lat, lon)
            .filter(|&v| v.is_finite() && v >= 0.0 && nodata != Some(v))
    }
}
