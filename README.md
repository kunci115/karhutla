# karhutla

Fire events from satellite hotspots, in pure Rust. *Karhutla* is the Indonesian
term for forest and land fires.

Given FIRMS VIIRS 375 m CSV files, it filters detections, groups them into fire
events and compares the result with reference data. The same input and
configuration give the same bytes at any thread count and row order.

## Install

```sh
cargo install --path crates/karhutla-cli
```

## Use

```sh
# Event catalog: events.csv, detections.csv, events.geojson, manifest.json
karhutla events --input firms.csv --out out/ \
  [--bbox west,south,east,north] [--radius-m 1000] [--gap-days 5] \
  [--peat peat.tif] [--landcover cover.tif]

# Score radius and gap combinations against reference events (sweep.csv)
karhutla calibrate --input firms.csv --reference reference.csv --out out/

# Compare with a burned-area map (report.json, report.md)
karhutla validate --input firms.csv --burned burned.tif \
  --bbox 110.7,-3.6,115.9,0.8 --out out/ \
  [--reference reference.csv] [--points points.csv] [--peat peat.tif]
```

Reference events are `lat,lon,date,event_id`, one row per burned pixel.
Points are `lat,lon,burned` (0 or 1). Rasters are single-band 8-bit GeoTIFF in
EPSG:4326. See [docs/data.md](docs/data.md) for where the data comes from.

## Limits

- **Event grouping depends on what you compare it with.** Against MCD64A1 events
  (firedpy, 5 pixels / 11 days), 2 km / 10 days agrees far better than the
  1 km / 5 day default; against tighter reference settings the default does
  better. Event counts and sizes change a lot with these values. See
  [docs/validation-v0.1.md](docs/validation-v0.1.md).
- The footprint is the area covered by hotspot detections. **It is not burned
  area.** Swath orientation is ignored.
- Clouds, smoke and smouldering peat fires can be missed by the satellite.
- Grouping is space-time connectivity, so in severe haze seasons a chain of
  detections can merge separate fires. Check the largest event.
- MODIS files are not supported yet.

## Crates

`karhutla-core` (types, geometry) · `karhutla-io` · `karhutla-events` ·
`karhutla-validate` · `karhutla-cli`

## License

MIT or Apache-2.0, at your option.
