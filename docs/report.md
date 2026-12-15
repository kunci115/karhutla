# The area report

`karhutla report --input <FIRMS csv or directory>... --area area.geojson --out out/`
writes `report.json`, `report.md` and `cells.csv` for one area. `cells.csv`
(`lat,lon,years`) has one point per 375 m cell that was under a footprint, with
the number of years, for a map in QGIS or a web page.

With `--per-feature` every feature of a FeatureCollection gets its own report:
`reports.jsonl` (one line per feature: `feature`, `name`, `report`, `error`),
`summary.csv` and `run.json`. Events are linked once for the whole run, so a
portfolio of concessions costs about one run. A feature that cannot be reported
(smaller than a cell) has an `error` and does not stop the others. The library entry point is
`karhutla_report::area_report`, which has no file I/O and no threads.

The area is a GeoJSON Polygon or MultiPolygon (a Feature or FeatureCollection
also works; holes are respected). Positions are `[longitude, latitude]`. The
bounding box may hold at most 2,000,000 cells of 375 m (about 28 million
hectares). One satellite at a time: S-NPP, NOAA-20 or NOAA-21 files, never
mixed in one run, because their counts cannot be added. The report names it
(`satellite`, and `run.satellite` in the CLI output). S-NPP has the longest
record (2012 on); NOAA-20 starts in 2018 and keeps delivering after S-NPP's feed
ended on 2 November 2026.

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
| `years[].days_without_data` | days of that year on which the input files have no row anywhere, or null when not known |
| `data_gaps[]` | those days as runs: `first`, `last` (`YYYY-MM-DD`), `days`; null when not known |
| `satellite` | `S-NPP`, `NOAA-20` or `NOAA-21` when the caller names it, else null |
| `peat` | with `--peat`: `area_share` (cells of the area that are peat), `footprint_share` (cell-years under hotspots that were on peat) and `coverage` (cells the map covers); null without a map |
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

## Days without data

A day on which whole-country files have no row at all is a day the satellite
data is missing (S-NPP was down from 27 July to 10 August 2022, and its record
starts on 20 January 2012). Fire on those days is not in the report, so the
year reads lower than it was. The CLI finds these days in the input files.
`karhutla tiles` writes them into `index.json` as `data_gaps`, and the browser
build takes them as the `data_gaps` option, because rows cut around one area
cannot show an outage. Files of a small region have quiet days that are not
outages; read the field with that in mind.

## Limits

- An area smaller than one 375 m cell is refused. Below 20 cells the report
  says so in `caveats`: one hotspot covers two or more cells.
- Events are groups of hotspots close in space and time, not a count of fires.
- Where to get a burned-area map and how to check or convert one: `docs/burned-maps.md`.
- With `--burned YEAR=PATH` (repeat the flag), the report gets `burned_ha` for
  each year that had a map and a `burned` block (`years_with_map`,
  `footprint_to_burned`: footprint divided by burned area over those years).
  A map is a GeoTIFF in degrees where 1 marks burned; several maps of one year
  (the 12 months of INPE) are united, each pixel once. A pixel counts when its
  centre is inside the polygon (a centre exactly on the border may go either
  way) and its area is taken at its latitude. With `--per-feature`, `summary.csv`
  gets `burned_ha_total` and `footprint_to_burned`. Years without a map have no
  `burned_ha`, not zero.
- With `--per-feature --since 2021`, `summary.csv` gets two more columns,
  `years_with_fire_since_2021` and `footprint_ha_since_2021` (the year is
  inclusive), for screening against a cut-off year.
- Against mapped burned area in Indonesia the footprint was 2 to 3 times larger
  and still missed about a quarter of what burned (`docs/validation-v0.1.md`).
  In central Brazil it was about half of it (`docs/brazil-test.md`): the ratio
  depends on the place.

- The footprint is the area covered by hotspot detections. It is not burned area.
- A year without detections is not proof of no fire: clouds, smoke and
  smouldering peat fires can hide one.
- With few seasons the return periods are a staircase, and nothing is known
  beyond the record.
- The size of a small area is off by up to a row of cells.
