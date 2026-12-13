# Validation of v0.1 on Indonesian data

Run on 2026-12-12 and 2026-12-13, Apple M5. Reproduce with the steps in [data.md](data.md).

## What this does and does not show

- **Shown:** how the hotspot footprint compares with the Sentinel-2 burned-area
  maps, that outputs are reproducible, and how well event grouping agrees with
  events derived from MCD64A1.
- **Not shown:** that the grouping matches real fires. The reference is itself a
  product of an algorithm (firedpy) and its two settings, covers only part of the
  hotspots, and the best radius and gap depend on those settings.
- The command-line default stays at 1 km / 5 days.

Inputs: FIRMS VIIRS standard processing, S-NPP and NOAA-20, low confidence and
non-vegetation types removed. Study boxes are rectangles, not province borders.

## Footprint against burned area

Grouping does not change these numbers. "Omission" is the share of burned area
outside the footprint; "commission" is the share of the footprint not burned.
"Bias" is footprint area divided by burned area.

| Box, year | Subset | Omission | Commission | Dice | Bias |
|---|---|---|---|---|---|
| Central Kalimantan 2019 | all | 0.238 | 0.685 | 0.445 | 2.42 |
| | peat | 0.172 | 0.482 | 0.638 | 1.60 |
| | non-peat | 0.314 | 0.796 | 0.315 | 3.35 |
| Central Kalimantan 2023 | all | 0.310 | 0.732 | 0.386 | 2.57 |
| | peat | 0.270 | 0.496 | 0.597 | 1.45 |
| | non-peat | 0.341 | 0.809 | 0.297 | 3.44 |
| South Sumatra 2019 | all | 0.282 | 0.670 | 0.452 | 2.18 |
| | peat | 0.209 | 0.424 | 0.667 | 1.37 |
| | non-peat | 0.321 | 0.738 | 0.378 | 2.60 |
| South Sumatra 2023 | all | 0.314 | 0.774 | 0.340 | 3.04 |
| | peat | 0.241 | 0.545 | 0.569 | 1.67 |
| | non-peat | 0.337 | 0.809 | 0.297 | 3.47 |

Reading:

- The footprint misses 24 to 31 % of mapped burned area.
- It is 2.2 to 3.0 times larger than the burned area. A 375 m pixel is flagged
  even when only part of it burns. **Do not use footprint area as burned area.**
- Agreement is higher on peat than elsewhere. The peat mask is about 10 km
  coarse, so the split is approximate, and this run does not test why.
- Gaveau 2019 points (cross-check, not an accuracy estimate): Central
  Kalimantan 99 of 132 burned and 20 of 259 unburned points inside the
  footprint; South Sumatra 70 of 95 and 14 of 115.
- The burned maps are themselves a satellite product with their own errors.

## Event grouping against MCD64A1 events

Reference: firedpy 2.0.0 over MCD64A1 Collection 6.1 (tiles h28v09, h29v08,
h29v09), one day added to its dates (see [data.md](data.md)). All 57,304 pixels
for 2019 and 30,242 for 2023 in the two boxes were checked against the raw HDF
burn dates: every location and date is identical.

Fixed before any result was seen: main reference 5 pixels / 11 days (the
defaults in the firedpy README); also 8 / 3 (its command-line defaults) and
3 / 5; choose the highest mean pairwise F1 of the two boxes on 2019; run 2023
with that choice without tuning.

**Chosen on 2019: radius 2000 m, gap 10 days** (mean F1 0.868).

| Box | 2019 F1 (calibration) | 2023 F1 (test) | 2023 F1 at default 1 km / 5 days | 2023 precision / recall at chosen |
|---|---|---|---|---|
| Central Kalimantan | 0.829 | 0.844 | 0.606 | 0.763 / 0.944 |
| South Sumatra | 0.908 | 0.701 | 0.566 | 0.552 / 0.960 |

Baselines on South Sumatra 2023: each detection its own event, F1 0.000; same
day only, F1 0.039.

Read these numbers with the following limits.

- **The answer depends on the reference settings.** 2023 F1:

  | Box | Parameters | firedpy 5/11 | firedpy 8/3 | firedpy 3/5 |
  |---|---|---|---|---|
  | Central Kalimantan | 2 km / 10 days | 0.844 | 0.780 | 0.635 |
  | | 1 km / 5 days | 0.606 | 0.646 | 0.785 |
  | South Sumatra | 2 km / 10 days | 0.701 | 0.920 | 0.556 |
  | | 1 km / 5 days | 0.566 | 0.383 | 0.643 |

  Against the tightest reference (3/5) the default is better than the chosen
  values. On 2019 the choice itself would be 2000 m / 5 days under 8/3 and
  1500 m / 7 days under 3/5.
- **Only 39 to 55 % of hotspots have a reference pixel nearby.** The others are
  left out of the scores.
- **F1 is dominated by a few large events.** In South Sumatra 2019 the five
  largest reference events hold 95 % of all detection pairs counted over
  reference pixels (Central Kalimantan 63 %). Small fires barely affect the score.
- **Start dates still differ:** median 8 days (Central Kalimantan 2019) and 10
  days (South Sumatra 2019) at the chosen values.
- **The choice sits at the edge of the tested grid** (2 km, 10 days). A check on
  2019 only, not used for the choice: longer gaps of 21 and 30 days and a 3 km
  radius are worse; 1.5 km / 14 days is about the same (mean F1 0.873).

ST-DBSCAN was not added. At the chosen values a predicted event covers 1.2 to
1.3 reference events on average, which is moderate, although precision in South
Sumatra 2023 (0.55) shows that large events are still merged.

## Sensitivity of event counts

South Sumatra box, 2019:

| Radius | Gap 1 day | Gap 5 days | Gap 10 days |
|---|---|---|---|
| 500 m | 31,967 events, largest 11,056 | 25,163, largest 13,121 | 22,306, largest 15,271 |
| 1000 m | 25,377, largest 11,863 | 18,585, largest 15,319 | 15,585, largest 15,566 |
| 2000 m | 20,996, largest 12,417 | 14,153, largest 19,348 | 10,968, largest 21,865 |

- Event counts change by a factor of three across this range.
- A very large event (over 11,000 detections) remains even at 500 m and 1 day.
- At 1 km / 5 days, about 56 % of events in that box are single detections.

## Reproducibility and speed

- The event outputs for all of Indonesia 2023 are byte-identical between 1 thread
  and all cores; the validation reports and calibration sweeps are identical on
  rerun, and so is a rebuilt reference file.
- All of Indonesia 2019 (874,926 rows) takes 2.6 s and about 1.4 GB of memory.
- The reader's 2021 national burned total is 112,862 ha against 112,350 ha
  published with the maps (0.5 % apart, using an approximate pixel area).
- CI runs format, lint and tests on macOS and Linux, and passes on both. The
  real-data runs above were made on macOS only.
- The helper scripts that built the firedpy reference are not in this
  repository; [data.md](data.md) describes the inputs.

## Caveats

- Land cover is ESA WorldCover 2020, also applied to 2019 fires, so it can show
  post-fire cover for that year.
- SiPongi cross-check is not done.

## Next

1. Decide which reference setting defines an "event" for the hazard layer, or
   carry more than one through it.
2. Add a score that does not let a few large events dominate.
