# The area report

`karhutla report --input <FIRMS csv>... --area area.geojson --out out/` writes
`report.json` and `report.md` for one area. The library entry point is
`karhutla_report::area_report`, which has no file I/O and no threads.

The area is a GeoJSON Polygon or MultiPolygon (a Feature or FeatureCollection
also works; holes are respected). Positions are `[longitude, latitude]`. The
bounding box may hold at most 2,000,000 cells of 375 m (about 28 million
hectares). Only S-NPP detections are accepted.

## Fields of `report.json`

The `schema` field is `karhutla.area-report/1`. It changes when a field is
removed or changes meaning; new fields may be added without a change.

| Field | Meaning |
|---|---|
| `area.name` | `name` property of the first feature that has one, or null |
| `area.cells`, `area.area_ha` | 375 m cells whose centre is in the area, and their area |
| `area.bbox` | west, south, east, north in degrees |
| `record` | first and last year the input files cover, and the number of seasons |
| `years[]` | one row per year of the record, also for years without fire |
| `years[].detections` | detections whose centre is in the area |
| `years[].events` | events that started that year (UTC) and touch the area |
| `years[].footprint_ha` | area inside the polygon covered by those events |
| `years[].share_of_area` | `footprint_ha` divided by `area.area_ha` |
| `years[].largest_event_ha` | the part inside the area of the largest of those events |
| `months` | detections in the area by month, January first |
| `summary` | years with fire, mean annual footprint, worst year |
| `return_periods[]` | footprint in a year and largest event reached once in `period` years |
| `return_periods[].beyond_record` | the period is longer than the record; the value is the worst season |
| `largest_events[]` | up to 10 events by area inside the polygon |
| `caveats` | sentences an interface should show next to the numbers |
| `run` | library version, input file hashes, filter and linking settings (CLI only) |

Return periods are read from the seasons directly: the values are sorted from
the worst down and the value at rank `(S+1)/period` is interpolated. Nothing is
simulated, so the same input gives the same report.

## Limits

- The footprint is the area covered by hotspot detections. It is not burned area.
- A year without detections is not proof of no fire: clouds, smoke and
  smouldering peat fires can hide one.
- With few seasons the return periods are a staircase, and nothing is known
  beyond the record.
- The size of a small area is off by up to a row of cells.
