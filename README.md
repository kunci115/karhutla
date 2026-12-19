<p align="center">
  <img src="docs/assets/logo.svg" alt="karhutla: fire events from satellite hotspots, in pure Rust" width="720">
</p>

<p align="center">
  <a href="https://github.com/kunci115/karhutla/actions/workflows/ci.yml"><img src="https://github.com/kunci115/karhutla/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <img src="https://img.shields.io/badge/rust-stable-orange" alt="Rust stable">
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT">
  <img src="https://img.shields.io/badge/status-v0.8-yellow" alt="v0.8">
</p>

*Karhutla* (**ke**ba**kar**an **hut**an dan **la**han) is the Indonesian term for
forest and land fires. This library turns satellite fire detections into fire
events, checks them against reference data, estimates the weekly probability of
fire, and predicts where new hotspots appear near today's fires, and turns the events into
catastrophe-model loss curves (event loss table, OEP/AEP, return periods,
average annual loss).

**Use it when** you need wildfire hazard or loss modelling from NASA FIRMS
VIIRS hotspots, in Rust, with results that are identical on every machine and
every thread count. **Do not use it** for burned-area mapping, fire-front
physics or operational warnings; see [Limits](#limits).

```mermaid
flowchart LR
    A["FIRMS VIIRS 375 m<br/>hotspot CSV"] --> B["filter"]
    B --> C["group in<br/>space and time"]
    C --> D["events.csv<br/>events.geojson"]
    D --> E["validate and<br/>calibrate"]
    R["burned-area map,<br/>reference events"] --> E
    B --> H["hazard:<br/>weekly probability"]
    B --> S["spread:<br/>next-day hotspots"]
    D --> L["loss:<br/>ELT, YLT, OEP/AEP"]
    X["exposure,<br/>damage curves"] --> L
```

## Features

- **Event catalog** from hotspots, with optional peat and land-cover attributes.
- **Calibration** of the linking radius and time gap against reference events.
- **Validation** against a burned-area map and labelled points.
- **Weekly fire probability** per 0.1° cell, backtested against a seasonal
  climatology, with optional rain and weather inputs.
- **Next-day spread:** the probability that a 1 km cell near a
  fire has a hotspot the next day, learned from past seasons with peat and wind.
- **Loss curves:** an event loss table, a year loss table, OEP/AEP curves and the
  average annual loss from fire events, asset values and damage curves, with
  periods beyond the record flagged.
- **Area report:** give a GeoJSON polygon (or a whole collection of them), get a
  JSON report with the hotspot history, the share of the area under hotspots
  each year, the days the satellite data is missing, and ranked worst years.
  Also in the browser, on a map, in English and Indonesian.
- **Screening many plots:** `--per-feature` gives one report for each polygon of
  a collection and a `summary.csv` with the peat shares (`--peat`) and the years
  with fire since a cut-off year (`--since 2021`); 100 plots take seconds.
- **Several satellites, one at a time:** S-NPP, NOAA-20 and NOAA-21 files each
  make their own record, in the report, the MCP server, the tiles and the demo.
  S-NPP's feed ended on 2 November 2026; NOAA-20 continues.
- **Output for big data tools:** footprints as GeoJSON, or as GeoParquet with
  `events --parquet` (7.6 MB against 102 MB for Indonesia 2019).
- **An MCP server** so an AI agent can ask for the fire history of a polygon.
- **Deterministic:** the same input and configuration give the same bytes at any
  thread count and row order.
- **Pure Rust** library and CLI, with no system GIS libraries to install.

## Install

```sh
cargo install karhutla-cli        # from crates.io, version 0.8.0
cargo install --git https://github.com/kunci115/karhutla karhutla-cli   # the newest code
```

Or download a prebuilt binary for macOS, Linux or Windows from the
[releases page](https://github.com/kunci115/karhutla/releases) (each file has a
`.sha256` next to it).

## Use

Download VIIRS 375 m detections as CSV from
[NASA FIRMS](https://firms.modaps.eosdis.nasa.gov/download/), then:

```sh
# Event catalog: events.csv, detections.csv, events.geojson (a point per event),
# footprints.geojson (the outline of each footprint), manifest.json.
# With --parquet (needs `cargo install karhutla-cli --features parquet`; the prebuilt
# binaries have it) it also writes footprints.parquet, GeoParquet 1.1: Indonesia
# 2019 is 7.6 MB against 102 MB of GeoJSON, and opens in QGIS, GeoPandas and DuckDB.
# With --flatgeobuf (a build with `--features flatgeobuf`) it writes footprints.fgb, a
# FlatGeobuf file with a spatial index for web maps: a test box in Kalimantan was
# 0.9 MB against 2.7 MB of GeoJSON.
karhutla events --input firms.csv --out out/ \
  [--bbox west,south,east,north] [--radius-m 1000] [--gap-days 5] \
  [--peat peat.tif] [--landcover cover.tif]

# Score radius and gap combinations against reference events (sweep.csv)
karhutla calibrate --input firms.csv --reference reference.csv --out out/

# Compare with a burned-area map (report.json, report.md)
karhutla validate --input firms.csv --burned burned.tif \
  --bbox 110.7,-3.6,115.9,0.8 --out out/ \
  [--reference reference.csv] [--points points.csv] [--peat peat.tif]

# Weekly fire probability: backtest, then forecast one week
karhutla hazard backtest --input 2012.csv --input 2013.csv ... --out out/ \
  [--peat peat.tif] [--rain dir/] [--vpd dir/] [--wind dir/] \
  [--fit 2015:2018] [--validation 2019:2021] [--test 2022:2025]
karhutla hazard predict --input ... --report out/report.json \
  --date 2025-09-15 --out forecast/

# Next-day spread: backtest, then forecast the day after a date
karhutla spread backtest --input 2012.csv --input 2013.csv ... --wind wind/ \
  --out out/ [--peat peat.tif] [--bbox west,south,east,north]
karhutla spread predict --input ... --wind wind/ --report out/report.json \
  --date 2025-09-15 --out forecast/

# Loss curves: exposure.csv (lat,lon,class,value) and
# vulnerability.csv (class,intensity,mean_ratio,cv)
karhutla loss run --input 2012.csv --input 2013.csv ... \
  --exposure exposure.csv --vulnerability vulnerability.csv --out out/ \
  [--model resample|parametric] [--years 100000] [--damage-correlation 1]
# Fire history of one area: report.json (schema karhutla.area-report/1), report.md
karhutla report --input firms/ --area area.geojson --out out/
karhutla report --input firms/ --area concessions.geojson --per-feature --out out/
karhutla report --input firms/ --area plots.geojson --per-feature --since 2021 --out out/   # years with fire since 2021
# Add --peat peat.tif to either: the share of the area and of the footprint on peat.
# Add --burned 2019=burned_2019.tif (once per year, or per month of a year) for
# burned hectares from a map where 1 is burned, next to the footprint.
# An example exposure with invented values, only where events burned
karhutla loss demo-exposure --input ... --peat peat.tif \
  --value-peat 100 --value-other 10 --out out/
```

`hazard predict` needs the same kinds of input as the backtest it takes its settings
from. The rain, VPD and wind directories hold one GeoTIFF per month, with names
ending in `YYYY.MM.tif`. The wind directory of `spread` holds one file per day
and component, `u_YYYY.MM.DD.tif` and `v_YYYY.MM.DD.tif`.

`hazard` and `spread` use S-NPP files only and refuse other satellites.
`spread predict` needs data that reach into the day after `--date`.

Pass whole yearly FIRMS files, including low-confidence rows, and narrow the
region with `--bbox`: days without any detection in the files are read as
satellite outages, and long ones stop the run.

Reference events are `lat,lon,date,event_id`, one row per burned pixel.
Points are `lat,lon,burned` (0 or 1). Rasters are single-band 8-bit GeoTIFF in
EPSG:4326 (monthly grids may be 32-bit float). See
[docs/data.md](docs/data.md) for where the data comes from.

## Tested on Indonesian fires

Event grouping was compared with MCD64A1 events (firedpy, 5 pixels / 11 days).
Parameters were chosen on 2019 and tested on 2023. Scores are pairwise F1,
where 1 means identical grouping.

| 2023 test | 2 km / 10 days | 1 km / 5 days (default) |
|---|---|---|
| Central Kalimantan | **0.84** | 0.61 |
| South Sumatra | **0.70** | 0.57 |

This is agreement between two algorithms, not field truth, and the ranking
changes with the reference settings. Details are in
[docs/validation-v0.1.md](docs/validation-v0.1.md).

### Weekly fire probability

Fitted on 2015–2018, settings chosen on 2019–2021, scored on 2022–2025. Skill
is the improvement in Brier score over a seasonal climatology (0 means none).

| Inputs | Skill 2022–2025 (95% interval) |
|---|---|
| hotspots + peat | 0.095 (0.066 to 0.129) |
| + rain + weather | 0.096 (0.066 to 0.131) |

A modest gain: skill ranges from 0.05 to 0.20 by year, and monthly rain and
weather add almost nothing. Details are in
[docs/validation-v0.2.md](docs/validation-v0.2.md).

### Next-day spread

Fitted on 2015–2018, settings chosen on 2019–2021, scored on 2022–2025 over
cells within 3 km of a fire.

| Model | Skill over distance alone | New hotspots near fires found in the top 5% of cells |
|---|---|---|
| distance to the fire | 0 (benchmark) | 9.7% |
| all inputs | 0.014 (95% 0.011 to 0.017) | 21.2% |

A small gain, present in all four years. Peat and wind add almost nothing.
**Only 16% of new hotspots appeared within 3 km of the day before's fires**; the
model says nothing about the rest, and its top 5% holds only about 3% of all new
hotspots. Details are in
[docs/validation-v0.3.md](docs/validation-v0.3.md).

### Loss curves

A run on all 2012–2025 events with **invented** asset values (not real losses)
takes about 5 seconds and 1.2 GB. The two models agree on the average annual
loss (32.1 and 32.0 million units) and differ in the tail: 14 seasons give only
14 distinct years, so periods longer than the record are flagged and only the
fitted model can pass it, with wide intervals. Details are in
[docs/validation-v0.4.md](docs/validation-v0.4.md).

### Area report

For a 0.5° block of peat in Central Kalimantan (308,025 ha), `karhutla report`
takes about 4 seconds on the 2012–2025 files: hotspots in 14 of 14 years, a mean
hotspot footprint of 18,852 ha a year, and 96,314 ha (31% of the block) in 2015.

```sh
karhutla report --input firms/ --area block.geojson --out out/          # one area
karhutla report --input firms/ --area concessions.geojson --per-feature --out out/
```

`--input` takes files or a directory. The first writes `report.json`,
`report.md` and `cells.csv` (one row per 375 m cell with the number of years it
was under hotspots, for QGIS). The second reports every feature of a collection
from one linking pass: 200 polygons took 9 seconds on the same files.

Three things the report does so a number is not misread. It lists the days on
which the input has no row anywhere (the satellite was down for 15 days in
July and August 2022), so a year with such days is marked as reading low. It
refuses an area smaller than one cell and warns below 20 cells. And it says
next to every hectare figure that the footprint was 2 to 3 times larger than
mapped burned area in Indonesia (about half in a Brazil check). The fields are described in
[docs/report.md](docs/report.md).

### For an AI agent

`karhutla mcp --input firms/` serves the area report over the Model Context
Protocol, so an agent can ask for the history of a polygon. See
[docs/mcp.md](docs/mcp.md) for the setup and the two tools.

### In Node, or in your own web page

`scripts/build_npm.sh` builds the npm package `karhutla-wasm` (a browser build
and a Node build in one package, tested from the packed tarball). It is not on
npm yet; until then install the tarball from `npm pack`. Use
`new AreaReportBuilder(areaJson, optionsJson)`, `addCsv(name, text)` and
`finish()`, as in the demo.

### In the browser

The area report also runs as WebAssembly, so an interface can compute it on the
user's machine and no file is uploaded. Build the package and open the demo:

```sh
cargo install wasm-pack
wasm-pack build crates/karhutla-wasm --target web --release --out-dir ../../web/pkg
(cd web && npx serve .)     # any static file server works
```

```js
import init, { AreaReportBuilder } from "./pkg/karhutla_wasm.js";
await init();
const builder = new AreaReportBuilder(areaGeojson, JSON.stringify({ margin_deg: 0.25 }));
for (const file of files) builder.addCsv(file.name, await file.text());
const report = JSON.parse(builder.finish());   // schema karhutla.area-report/1
const map = JSON.parse(builder.cells());       // {cell_m, cells: [[lat, lon, years], ...]}
```

The [online demo](https://kunci115.github.io/karhutla/) needs no files: pick a
place or draw a box on the map (English and Indonesian). It
downloads only the one-degree squares of hotspot data around the area. Those
squares are made with `karhutla tiles --input ... --extra-input ... --out web/data`
(373 squares and 46 MB for Indonesia 2012–2026) and live on the `data` branch.
2026 comes from the FIRMS area API (`scripts/fetch_firms_api.sh`) and stops on
2 November, when the S-NPP feed ended; the page says so next to the numbers.
A selector on the page switches to NOAA-20 (2018 to 14 December 2026, 367
squares and 23 MB in `data/noaa20/`, made with `--cells-from` the Indonesian
S-NPP files because NOAA-20 has no Indonesia-only file); a report never mixes
the two.

On the 14 files of 2012–2025 (3.5 million rows) this takes 2.8 seconds and 0.5 GB
in Node, and gives the same years, months, return periods and summary as the
command line on the same rows. `margin_deg` drops rows far from the area to save
memory; an event that leaves that band and comes back is split.

## Limits

- **Event grouping depends on what you compare it with.** Against tighter
  reference settings the 1 km / 5 day default does better than 2 km / 10 days.
  Event counts and sizes change a lot with these values.
- The footprint is the area covered by hotspot detections. **It is not burned
  area, and the ratio depends on the place:** 2 to 3 times larger in Indonesia,
  about half in the Cerrado and the Amazon arc of Brazil
  ([docs/brazil-test.md](docs/brazil-test.md)). Swath orientation is ignored.
- The checks were made mainly in Indonesia, with one in Brazil. Elsewhere,
  check the ratio against a burned-area map before using the footprint as a size.
- Clouds, smoke and smouldering peat fires can be missed by the satellite, and
  the satellite itself is sometimes down (see the days without data in a report).
- Events are groups of hotspots close in space and time, not a count of fires.
- Grouping is space-time connectivity, so in severe haze seasons a chain of
  detections can merge separate fires. Check the largest event.
- MODIS hotspot files are not supported yet.
- The fire probability is the chance of a **hotspot** in a cell during a week,
  not of damage or burned area. It is a research backtest, not a warning system.
- Loss curves need exposure and damage curves you provide. The demo values are
  invented, fire intensity is binary (inside a hotspot footprint or not), and
  the footprint is not burned area.
- Spread is statistical, not a physical fire front, and it does not predict new
  ignitions away from existing fires.

## Roadmap

- [x] **Events:** fire-event tracking from satellite hotspots (v0.1)
- [x] **Hazard:** empirical probability of fire (v0.2)
- [x] **Spread:** next-day hotspot spread learned from data (v0.3)
- [x] **Loss:** loss engine for catastrophe risk (v0.4)
- [x] **Area report, WebAssembly and a browser demo** with a map, online hotspot
  data, Indonesian wording, days without data, reports per feature (v0.5)
- [x] **Published on crates.io**, version 0.8.0 (all ten crates)
- [x] **Release binaries** for macOS, Linux and Windows: a workflow builds and
  checks them, and attaches them to the next tagged release
- [x] **A forward test on 2026** (to 2 November, when S-NPP's feed ended):
  skill 0.19 against climatology, see [docs/validation-2026.md](docs/validation-2026.md)
- [x] **The current season in the demo:** 2026 up to 2 November, marked as
  incomplete (S-NPP)
- [x] **NOAA-20 as a separate record** in the area report (one satellite per run;
  see `docs/validation-2026.md`), to cover the days
  S-NPP no longer delivers. The MCP server, `tiles` and the browser demo take one
  satellite too (a selector in the demo; NOAA-20 tiles are made with
  `karhutla tiles --input <NOAA-20 box files> --cells-from <Indonesia files>`)
- [x] **Footprint polygons** in the events output (`footprints.geojson`; about
  100 MB for Indonesia 2019)
- [x] **GeoParquet** footprints (`events --parquet`, optional feature, pure Rust).
  Checked by reading the file back in Rust and in DuckDB 2.0 (spatial extension): it is read as a native
  geometry column in CRS84, all 2,254 test polygons valid, total area equal to the GeoJSON to every digit.
  Not yet opened in GeoPandas
- [x] **FlatGeobuf** footprints (`events --flatgeobuf`, optional feature, with a spatial
  index for web maps). Opened with GDAL: same polygons and area as the GeoJSON; not yet tried in a web map
- [x] **Pick a village or district by name** in the demo: Indonesia down to the village
  (89,503 places, BPS through OCHA on HDX, CC BY-IGO) and Brazil by municipality (5,570, IBGE through
  geoBoundaries, CC BY 3.0 IGO). The names and outlines are files of the site, so a search asks no
  outside service. The demo layout was redone around it (four ways to give a place, two satellite
  buttons, tables in tabs), and reads central and northern Brazil from its own hotspot tiles
  ([docs/data.md](docs/data.md))
- [x] **Peat per polygon**: `karhutla report --peat peat.tif` gives the share of
  the area and of the hotspot footprint that is on peat (6,000 polygons in about
  3 minutes)
- [x] **A second geography: Brazil** (Cerrado and the Amazon arc, 2012 to 2025,
  against INPE burned area at 1 km; [docs/brazil-test.md](docs/brazil-test.md)).
  The footprint was about half of the burned area, not 2 to 3 times: the
  Indonesian ratio does not travel. Canada (NBAC, 2021 and 2023) gave about 1
  ([docs/canada-test.md](docs/canada-test.md)) and one MODIS tile in southern
  Africa about 0.9 ([docs/africa-test.md](docs/africa-test.md))
- [x] **Easier start in the demo**: type a point (latitude, longitude, decimal comma accepted) and a radius
  instead of four corner numbers, and copy a short summary to paste in a chat. No place-name search yet:
  that needs an outside service, which would break "nothing leaves the page".
- [x] **Burned area in the demo**: under "More options" a person can pick burned-area GeoTIFFs
  (one per year, 1 = burned, EPSG:4326); the year is read from the file name and can be edited,
  and the page says plainly when a file has no burned pixel or uses other codes. Nothing is uploaded.
- [x] **Burned area per polygon**: `karhutla report --burned YEAR=map.tif` adds
  burned hectares and the footprint to burned ratio from any burned-area GeoTIFF
  (checked on 6,000 Brazil blocks against INPE; 61 seconds for two years). MCD64A1
  itself needs an Earthdata login and a conversion to GeoTIFF
- [x] **An npm package build** (`scripts/build_npm.sh`); publishing it needs an npm
  account
- [x] **A guide for journalists** on concessions and plantations: where boundaries come from,
  their licences, how to load them, and how not to over-read the numbers ([docs/journalists.md](docs/journalists.md)).
  No company names or boundaries are shipped: the licences of the common sources are unclear
- [ ] **A Python wheel** over the same report (in a separate repository)
- [x] **An MCP server** (`karhutla mcp`) so an agent can ask for an area report
- [x] **A parametric-trigger test** against MCD64A1 burned area
  ([docs/parametric-test.md](docs/parametric-test.md)): two strong years, so a
  first look, not a price
- [x] **A short technical note** ([docs/paper](docs/paper/karhutla-technical-note.md))
  and `CITATION.cff` (not peer reviewed; no DOI yet)

Not planned: a hosted service, accounts, and new hazard or spread models before
the forward test says they are worth it.

### The next five years

This plan comes from a product review made on 15 December 2026. The market
claims in it are judgements, not verified; each bet has a result that would
prove it and one that would stop it.

The strongest part of karhutla is the per-polygon fire history: deterministic,
auditable and free. The hazard model is modest (Brier skill 0.095 out of
sample) and the parametric test shows large basis risk, so karhutla is for
**screening and reporting, not forecasting and not triggering payments**.

| # | Bet | What to build | Proof | Stop signal |
|---|---|---|---|---|
| 1 | The trusted open "fire history of a polygon" component | NOAA-20/21 as the main record (S-NPP ended 2 Nov 2026), a second feed as a cross-check, a stable report schema, a validation page per country | 3 or more outside organisations run it unprompted within 12 months | No outside use after 12 months and 20 conversations |
| 2 | A second geography (Brazil first, then Africa and Canada) | Repeat the validation against local burned-area references; keep a caveat table per region | Footprint-to-burned ratios hold within a factor of 2 | The ratios differ so much that the claims narrow to Indonesia. First result, Brazil: the ratio was 0.5, against 2 to 3 in Indonesia, so the size claim is Indonesian ([docs/brazil-test.md](docs/brazil-test.md)) |
| 3 | Burned area added after the fact | A two-stage report: footprint first, then confirmed burned area (MCD64A1 or Sentinel-2) | Precision above 80 % at 70 % of events paid | No gain, or the data arrive too late |
| 4 | Distribution to AI agents | MCP registries, one end-to-end recipe such as "screen this supplier list" | Installs and calls grow without outreach | Fewer than 50 distinct users after 6 months |
| 5 | Seasonal hazard with weather | Rain (ERA5 or CHIRPS) and ENSO, seasonal rather than weekly | Skill above 0.3 in a quiet year, out of sample | Skill stays at or below 0.2: stop |
| 6 | Paid hosting or support | Only after bet 1 has users | Two unprompted requests | None by month 18: stay open source |

**Uses nobody has asked for yet, each to test in under four weeks**

| Idea | Buyer | Smallest test | Why it could fail |
|---|---|---|---|
| Plot screening for the EU deforestation rules (palm, pulp, rubber, cocoa) | Importers, auditors, certifiers | Run 50 public plot polygons and send the reports to one supply-chain body (first run on 100 public plantation patches: [docs/plot-screening-test.md](docs/plot-screening-test.md)) | Hotspots are not deforestation evidence |
| Fire-loss evidence for carbon-credit buffer pools and REDD+ | Registries, verifiers | Run 20 public project boundaries and compare with their stated risk | Registries are slow and use their own methods |
| Indemnity cover for plantations | Small insurers, MGAs | Run the loss demo on an anonymised exposure file | Needs real vulnerability data, not invented values |
| Haze early warning for districts | Disaster agencies | A weekly digest for one agency for four weeks | The hazard skill is low and liability is real |
| Teaching material | University courses | A lesson plan offered to three lecturers | Small audience, no revenue |
| Smoke-season exposure for health research | Epidemiologists | Reproduce one published haze-season analysis | Needs smoke transport, which karhutla lacks |
| The loss engine for other perils (flood, landslide) | Micro-insurance start-ups | A flood example with a public event list | Mature open engines may exist (unverified) |
| Claim checking for journalists, over MCP | Journalists, NGOs | Give three journalists the MCP server for a week | Small audience that does not pay |

**Biggest risks:** one data source whose satellite ended (test NOAA-20/21 now
and keep a cross-check feed); one developer (freeze the scope, write a
contributor guide, find a co-maintainer); validation in Indonesia only with
modest skill (validate a second country, repeat the parametric test in a quiet
year).

**The next 90 days:** make the NOAA-20/21 record the main one and run one
outside pilot. Weeks 1 to 4: demo and MCP on NOAA-20, and the headline checks
repeated on the overlap period. Weeks 5 to 12: screen 50 to 100 public plots and
ask each organisation already contacted for one concrete outcome, a list of
polygons to run or a reason why not. No new hazard or spread work. If nobody
supplies polygons, choose the teaching and research route and stop pursuing
commercial ones.

## Crates

| Crate | Contents |
|---|---|
| `karhutla-core` | types and geometry |
| `karhutla-io` | readers and writers |
| `karhutla-events` | event grouping |
| `karhutla-validate` | validation and calibration metrics |
| `karhutla-hazard` | weekly fire probability and its backtest |
| `karhutla-spread` | next-day hotspot spread and its backtest |
| `karhutla-loss` | event and year loss tables, exceedance curves |
| `karhutla-report` | fire history of one area as one JSON report |
| `karhutla-wasm` | the area report for the browser (WebAssembly) |
| `karhutla-cli` | the `karhutla` command |

## License

[MIT](LICENSE).
