# Validation of v0.1 on Indonesian data

Run on 2026-12-12, Apple M5. Reproduce with the steps in [data.md](data.md).

## What this does and does not show

- **Shown:** how the hotspot footprint compares with the Sentinel-2 burned-area
  maps, and that outputs are reproducible.
- **Not shown:** whether detections are grouped into the right fire events.
  That needs reference events from MCD64A1, which needs an Earthdata or Earth
  Engine account. The default 1 km / 5 days is therefore **uncalibrated**.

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

## Grouping behaviour (no reference)

South Sumatra box, 2019:

| Radius | Gap 1 day | Gap 5 days | Gap 10 days |
|---|---|---|---|
| 500 m | 31,967 events, largest 11,056 | 25,163, largest 13,121 | 22,306, largest 15,271 |
| 1000 m | 25,377, largest 11,863 | 18,585, largest 15,319 | 15,585, largest 15,566 |
| 2000 m | 20,996, largest 12,417 | 14,153, largest 19,348 | 10,968, largest 21,865 |

- Event counts change by a factor of three across this range, so counts are not
  meaningful until the parameters are calibrated.
- A very large event (over 11,000 detections) remains even at 500 m and 1 day.
  Smaller parameters alone do not break it up. Whether it is one fire complex or
  chain merging cannot be decided without reference events.
- At the default, about 56 % of events in that box are single detections.

## Reproducibility and speed

- The event outputs for all of Indonesia 2023 are byte-identical between 1 thread
  and all cores; the four validation reports are identical on rerun.
- All of Indonesia 2019 (874,926 rows) takes 2.6 s and about 1.4 GB of memory.
- The reader's 2021 national burned total is 112,862 ha against 112,350 ha
  published with the maps (0.5 % apart, using an approximate pixel area).
- Linux has not been tested yet: CI exists but the repository has not been pushed.

## Caveats

- Land cover is ESA WorldCover 2020, also applied to 2019 fires, so it can show
  post-fire cover for that year.
- SiPongi cross-check and ST-DBSCAN decision are not done.

## Next

1. Create reference events from MCD64A1, then calibrate on 2019 and test on 2023.
2. Decide on ST-DBSCAN from the merge rate.
