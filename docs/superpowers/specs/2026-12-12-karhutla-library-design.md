# Design: Rust library for forest and land fire analysis

Date: 2026-12-12. Status: draft, awaiting approval. Working name: `karhutla` (proposed; this name was not yet taken on crates.io when checked).

The mark **[proposal]** means a decision of mine that you have not yet discussed. Please correct it.

## 1. Goals

An open-source, pure Rust library for researchers and modelers. It fills capabilities that already exist in Python but not yet in Rust, and it is tested with open data for Indonesian forest and land fires.

Already decided by you:

- Identical results on CPU. Working machine: Apple M5 (10 CPU cores, 10 GPU cores, 16 GB RAM).
- Fill the Python-to-Rust gap.
- Test with open-source data for Indonesia.
- All three phases are done: A, B, C.

### Success for v0.1

A researcher can run one command or a few lines of Rust: a FIRMS hotspot CSV goes in, a fire event catalog comes out, together with a report of agreement with comparison data. Running again with the same input and configuration produces the same files byte for byte.

### Not goals of v0.1

- Fire spread simulation (phase C).
- Hazard maps or prediction (phase B).
- Loss engine (ELT, YLT, OEP/AEP): not yet part of A, B, or C; to be discussed again after C.
- GPU, Python bindings, graphical interface, near-real-time monitoring.

### Anti-goals

- Calling the area of the hotspot footprint the "burned area".
- Parameters tuned on the same data as the test data.
- Copying GPL-licensed code into a permissive library.

## 2. Order of phases

| Phase | Content | Done when |
| --- | --- | --- |
| A (v0.1) | Fire event tracking from hotspots | The Indonesian catalog and validation report can be reproduced |
| B (v0.2) | Empirical hazard: probability of occurrence per cell per week | Beats the climatology baseline in the test year (Brier score) |
| C (v0.3) | Physical spread: Rothermel and minimum travel time | Equations match the reference table; peat limitations documented |

Each phase has its own design document and plan. This document details A. B and C are only outlined.

## 3. Approach for phase A

| Approach | How it works | Pros | Cons |
| --- | --- | --- | --- |
| 1. Space-time connected components | Two detections are connected if their distance is ≤ r and their time difference is ≤ τ; event = connected component | Simple, independent of order, easy to make deterministic, two parameters | In smoke season, chains of detections can merge different fires |
| 2. ST-DBSCAN | Same, plus a density condition | Removes isolated detections | Edge points depend on order unless given a rule; more parameters |
| 3. Incrementally growing perimeter (FEDS style) | The perimeter of each event is updated per satellite pass | Richer information on shape and growth | Much more complex; hard to validate without daily perimeters |

**[proposal]** Use approach 1, behind a `Linker` trait so that 2 can be added if chain merging proves severe. The validation report must measure that chain merging (size of the largest event, sensitivity to r and τ).

## 4. Workspace layout

One Cargo workspace. Crates are created when their phase arrives; there are no empty crates.

| Crate | Content | Depends on |
| --- | --- | --- |
| `karhutla-core` | Detection and event types, UTC time, geometry, determinism utilities. No file I/O | no internal crate |
| `karhutla-io` | Read FIRMS CSV and GeoTIFF; write CSV and GeoJSON | core |
| `karhutla-events` | Filtering, linking, tracking, event metrics | core |
| `karhutla-validate` | Footprint rasterization and comparison metrics | core, io, events |
| `karhutla-cli` | `events` and `validate` commands | all of the above |

Phase B adds `karhutla-hazard`, phase C adds `karhutla-spread`.

License **[proposal]**: MIT OR Apache-2.0. The license of every dependency is checked before use; `cffdrs` (GPL-2.0) is not used.

## 5. Behavior of phase A

### Input

FIRMS VIIRS 375 m CSV (S-NPP, NOAA-20, NOAA-21): `latitude, longitude, scan, track, acq_date, acq_time, satellite, confidence, frp, daynight`, and `type` if present (archive data). MODIS **[proposal]** follows later, not v0.1.

**[proposal]** Calibration and testing use the same satellites, S-NPP and NOAA-20, standard data (not near-real-time). NOAA-21 is not used because its archive is believed to have only started in 2024. The availability of NOAA-20 for 2019 is checked through FIRMS `data_availability`; if it is incomplete, both years use S-NPP only.

FIRMS downloads and the MAP_KEY are handled by the user; the library reads local files. Data is not stored in the repo.

A corrupt row produces an error with the line number. A missing required column stops the process.

### Filtering **[proposal]**

- The `type` column exists only in standard-quality archive data, and may not exist for all satellites. Filtering is done per row: take `type = 0` if present.
- For rows without `type`, use a static source mask built from S-NPP locations with `type` 1–3 (radius 500 m). The manifest records the method used per satellite.
- Check the actual file first before locking this rule.
- Drop `confidence = l`, changeable through configuration.
- The number of rows dropped per reason is recorded in the manifest.

### Linking

- Distance: straight-line 3D distance between positions on a sphere, trigonometric functions from `libm`.
- Initial defaults r = 1 km and τ = 5 days. This is a starting point for calibration, not a proven value.
- Neighbor search uses a grid index; edges are computed in parallel (`rayon`), merging uses union-find.

### Output

Per event: ID, first and last time, number of detections, centroid, bounding box, detection footprint area (union of pixel footprints from `scan` × `track` on an equal-area 375 m grid), total and maximum FRP, daily centroid shift (apparent direction of movement), and percent of footprint over peat and per land cover class if the rasters are provided.

Files: `events.csv`, `detections.csv` (detections with their event ID), `events.geojson`, `manifest.json` (version, configuration, input hash, number dropped).

### Determinism

- Detections are sorted with a total order (time, latitude, longitude, satellite, remaining columns) before processing.
- The event ID is derived from its first detection.
- Float summation is in a fixed order; no `HashMap` iteration affects the output.
- Tested: 1 thread and many threads, and shuffled input row order, produce the same bytes.
- Required target: macOS aarch64. **[proposal]** Linux x86_64 is also tested in CI and expected to be the same.
- Phase A does not need random numbers. If phase B needs them, the RNG is derived from an explicit seed.

### API

Pure functions: data and configuration in, result out. Errors use a `thiserror` enum per crate, with no panics for user data.

```rust
let detections = io::read_firms(path)?;
let (kept, report) = events::filter(detections, &cfg.filter);
let catalog = events::track(&kept, &SpaceTimeLinker::new(cfg.link));
```

## 6. Validation

There is one trap: the union footprint area does not change with the way of grouping. So the area comparison tests the data and the filtering, not the tracker. Because of this there are three layers.

| Layer | Tests | Comparison | Metric |
| --- | --- | --- | --- |
| 1. Synthetic | Correctness of the tracker | Artificial scenarios with exact answers | Must be exact |
| 2. Segmentation | Event grouping | Events derived from MCD64A1 burn dates (with `firedpy` as the method reference) | Split and merge ratios, pairwise agreement, start date difference |
| 3. Spatial | Detection footprint against burn scars | Annual Sentinel-2 map 2019–2024 (Zenodo 19104282); Gaveau 2019 reference points (Zenodo 4551243) | Omission, commission, Dice, area bias; separated into peat and non-peat and per size class |

Honest notes:

- MCD64A1 partly uses MODIS active fire detections, so it is not fully independent. It is also not absolute truth.
- The Sentinel-2 map is annual, so it does not test timing.
- SiPongi comes from the same satellites, so it is only for cross-checking.

### Comparison details **[proposal]**

- **Reference events:** `firedpy` with its default parameters on MCD64A1; its sensitivity to parameters is also reported. MCD64A1 is taken as GeoTIFF (University of Maryland distribution or Earth Engine export), not HDF4.
- **Matching:** a detection matches a burned pixel if it is ≤ 1 km away and its date difference is ≤ 3 days. Unmatched detections do not enter the segmentation metrics, but their number is reported.
- **Calibration objective:** maximize pairwise F1 (whether two detections are in the same event) on 2019. The split and merge ratios are reported separately. ST-DBSCAN is added if the merge ratio stays bad across the whole range of r and τ.
- **Gaveau points:** only a cross-check of points in 2019, the calibration year. Not an area estimate or a sample-design-based accuracy.
- **Peat:** Peat-ML, converted once to GeoTIFF with a documented step. Its resolution is coarse (about 10 km), so the peat separation is only approximate. A finer national map is used if its license is clear.
- **Land cover:** ESA WorldCover 2020.

**[proposal]** Study regions: Central Kalimantan and South Sumatra. Calibrate r and τ on 2019, test on 2023 without re-tuning.

v0.1 does not promise accuracy figures. It promises figures that are reported honestly and can be repeated. Comparison baselines: each detection as its own event, and per-day grouping regardless of other dates.

## 7. Testing and performance

- Unit tests and property tests (invariance to input order, detection count conserved, stable IDs).
- Small fixtures in the repo in the form of synthetic data.
- `criterion` benchmarks for linking: detections per second and scaling against thread count. Record the baseline first, then optimize; no numeric target before it is measured.
- CI: `fmt`, `clippy`, tests on macOS and Linux.

## 8. Outline of phases B and C

**B.** The A catalog plus ERA5-Land, fire weather index (using an existing crate if its license and accuracy pass), peat map (Peat-ML) and land cover. Output: probability of occurrence per cell per week. The first model is simple (logistic regression), compared with climatology.

**C.** Rothermel for surface fire and minimum travel time, with a seeded ensemble. For Indonesia it applies only on non-peat land; smoldering peat fire is not modeled. Sub-daily perimeters for Indonesia have not been found, so the main validation is against the reference equations (Andrews 2018). The `firespread` project is re-evaluated at that time: contribute or build our own.

## 9. Risks

- Clouds and smoke cause missed detections; smoldering peat fire may go undetected.
- Chain merging in heavy smoke season.
- The access to and format of the comparison data have not had their contents checked; the plan must check them first.
- The Rust toolchain is not yet installed on the working machine; the project folder is not yet a git repository. Both are prepared at the start of the plan.

## 10. Data access

FIRMS needs a MAP_KEY or an archive download request, and MCD64A1 needs an Earthdata or Earth Engine account. Accounts are created and held by the user; keys are stored in environment variables, not in the repo. The Zenodo maps can be downloaded without an account.

## 11. Left to the builder

The module structure inside crates, the choice of crates for CSV, GeoTIFF, GeoJSON, and the CLI, the form of the spatial index, and the exact column schema.

## Sources

- FIRMS: https://firms.modaps.eosdis.nasa.gov/api/map_key/
- Indonesian burn scar map: https://zenodo.org/records/19104282
- Gaveau 2019: https://zenodo.org/records/4551243
- MCD64A1: https://developers.google.com/earth-engine/datasets/catalog/MODIS_061_MCD64A1
- Peat-ML: https://zenodo.org/records/5794336
- firedpy: https://github.com/earthlab/firedpy
- FEDS: https://github.com/Earth-Information-System/fireatlas
