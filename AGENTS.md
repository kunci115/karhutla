# Using karhutla (notes for people and AI agents)

Pure-Rust workspace for wildfire hazard and catastrophe loss modelling from
NASA FIRMS VIIRS 375 m hotspot CSV files. License MIT.

## Pick the entry point

| You want | Use |
|---|---|
| Fire events from hotspots | `karhutla events` (`--parquet` adds GeoParquet footprints, feature `parquet`; `--flatgeobuf` adds FlatGeobuf, feature `flatgeobuf`), or crate `karhutla-events` |
| Weekly probability of a hotspot per 0.1° cell | `karhutla hazard`, crate `karhutla-hazard` |
| Next-day hotspot spread | `karhutla spread`, crate `karhutla-spread` |
| Loss curves (ELT, YLT, OEP/AEP, AAL) | `karhutla loss run`, crate `karhutla-loss` |
| Fire history of one polygon, as JSON for an interface | `karhutla report --area` (add `--peat peat.tif` for the peat shares, `--burned 2019=burned.tif` for burned hectares next to the footprint), crate `karhutla-report` |
| The same for every polygon of a collection (portfolio screening) | `karhutla report --area fc.geojson --per-feature` |
| The same for an AI agent over MCP | `karhutla mcp --input firms/` (tools `data_info`, `area_report`; `docs/mcp.md`) |
| The same in a browser or Node, nothing uploaded | crate `karhutla-wasm` (`AreaReportBuilder`: `addCsv`, `finish`, `cells` for a map), demo in `web/` |

Install the CLI: `cargo install karhutla-cli` (crates.io, version 0.8.0), or
`cargo install --git https://github.com/kunci115/karhutla karhutla-cli` for the
newest code. Prebuilt binaries for macOS, Linux and Windows come with each
tagged release. The library crates (`karhutla-report`, `karhutla-loss`, ...) are
on crates.io too.

## Online data

`karhutla tiles` cuts FIRMS files into gzip CSV squares of one degree plus an
`index.json` (schema `karhutla.tiles/1`, one satellite, named in `satellite`: years covered, `last_day`, `data_gaps`, rows and bytes per
square). The demo fetches `data/tiles/<S03_E113>.csv.gz` for the squares around
an area and passes `record: [first_year, last_year]` and `data_gaps` from the index, because
the rows near an area do not show quiet years.

## Inputs

- Hotspots: FIRMS VIIRS CSV. Only S-NPP rows are accepted by hazard, spread and
  loss; other satellites are refused, not mixed in. `report` takes one satellite
  per run (S-NPP, NOAA-20 or NOAA-21) and names it in the output.
- Exposure CSV: `lat,lon,class,value` (positions in degrees; a swapped
  latitude and longitude is refused).
- Vulnerability CSV: `class,intensity,mean_ratio,cv`. Fire intensity is binary
  (1 inside a hotspot footprint).
- Details and download steps: `docs/data.md`.

## Loss library in short

`Elt::build(events, first_year..=last_year, large_per_season)` builds the event
loss table from `(id, year, EventLoss{mean, sd, max})`; `run(elt, &Settings)`
returns an `Outcome` with `curves`, `intervals`, `aal`, `aal_exact`. A runnable
example is the doctest in `crates/karhutla-loss/src/lib.rs`.

## Things to get right

- `--input` takes files or a directory of `.csv` files; a directory must hold
  one satellite only.
- `years[].days_without_data` marks satellite outages. A year with such days
  reads lower than it was; do not report it as a quiet year.
- Footprint hectares are not burned area: 2 to 3 times larger in Indonesia, about half in central Brazil, about the same in Canada and southern Africa (`docs/brazil-test.md`, `docs/canada-test.md`, `docs/africa-test.md`).
  Events are hotspot groups, not a count of fires.

- The record length is the number of seasons the input files cover. With S
  seasons there are S distinct annual outcomes; `beyond_record` marks return
  periods longer than that. `resample` has no interval beyond the record;
  `parametric` does, and depends on `--large-per-season`.
- Results are deterministic: same inputs, seed and settings give identical bytes
  at any thread count. Do not add `std` `exp`, `ln` or `powf` (use `libm`).
- Demo loss values are invented, not real losses.
- `tiles --extra-input` adds files whose box holds neighbouring countries: only rows in 0.1° cells that have a hotspot in `--input` are kept.
- `hazard backtest --until-data-end` scores a year that is still running up to
  the last day of data. `scripts/fetch_firms_api.sh` fetches a period that has no
  yearly file yet (needs a free FIRMS MAP_KEY in `~/.firms_map_key`).

## Develop

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --release
```
