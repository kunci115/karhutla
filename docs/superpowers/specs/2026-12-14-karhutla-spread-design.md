# karhutla-spread (v0.3): daily hotspot spread from data

Status: draft, awaiting approval.

## Goal

To answer: "from today's hotspots, which new patches around them will
have a hotspot tomorrow?" Learned from Indonesian data, including peat.

Not goals: fire front physics, new fires that appear far from old fires,
hourly forecasts, and an official warning system.

## Approaches considered

| Approach | Pros | Cons |
|---|---|---|
| A. Statistics from hotspots (**chosen**) | can be tested in Indonesia, applies on peat | not a physics model |
| B. Rothermel + fastest travel time | original plan, can run without training data | not for peat, cannot be tested here, Rothermel already exists in Rust |
| C. Skip to the loss engine | straight to risk | no loss data has been checked yet |

## Measured limit

In the July-November seasons of 2019, 2023, and 2025, new hotspots within
3 km of the previous day's hotspots were only **22-34%** of all new hotspots
(5 km: 31-45%). This model speaks only about that part. The base probability is
0.6-0.95% per candidate patch.

## Definitions

- Patch of 0.01 degree (about 1.1 km).
- Local day = UTC+7.
- Candidate on day d: a patch at most 3 km from a burning patch on
  day d, and with no hotspot on d-4 through d.
- Outcome: the candidate patch has a hotspot on day d+1.
- Days used: 1 July to 30 November. Days when the satellite was down
  are skipped (including when they fall in d-4 through d+1).
- Data: VIIRS S-NPP, low confidence dropped, vegetation only.

## Inputs (all known at the end of day d)

1. Distance to the nearest burning patch.
2. Number of burning patches within 3 km, and their total FRP.
3. Fire activity within about 25 km over the last 5 days.
4. History: how often the patch and its neighbors burned in previous years
   only.
5. Peat on the candidate patch.
6. ERA5 10 m wind at 05 UTC (12 noon WIB) on day d: speed, and whether or
   not it is aligned with the direction from the fire to the candidate patch.

## Model and comparison

- Logistic regression (using v0.2 code).
- Comparison: a regression using distance only, equivalent to "fire widens evenly".
- Tiered report: distance; then +surrounding fire; +history; +peat; +wind,
  so that it is visible what really adds value.
- Train: 2015-2018. Choose settings: 2019-2021. Test: 2022-2025.
- For training, all burning patches are used, plus a seeded 10% sample of
  patches that are not, with an intercept correction. Scoring uses all patches.

## Metrics

- Brier skill against the comparison, and log loss.
- Of the new hotspots in reach, what percent are captured by the 5% of candidate
  patches with the highest probability.
- 95% range from a 4-week block bootstrap, and reliability per probability group.

## Shape

- Crate `karhutla-spread` with no I/O.
- CLI: `spread backtest` (report.json, report.md) and
  `spread predict --date` (CSV: lat, lon, probability per candidate patch).
- `scripts/fetch_wind.sh`: daily wind July-November 2015-2025 from
  ARCO-ERA5, a download of about 8 GB, stored small.
- Results are identical at any number of threads and any row order.
- As in v0.2: data that is truncated or differs from the backtest is rejected.

## Done when

Tests pass, results on real data are written in `docs/validation-v0.3.md` as
they are, including if it does not beat the comparison.

## My decisions (can be changed)

Patch size 1 km, reach 3 km, July-November only, wind of day d (not
tomorrow's forecast), no land cover map (the 2020 map would leak burn scars
into earlier years).
