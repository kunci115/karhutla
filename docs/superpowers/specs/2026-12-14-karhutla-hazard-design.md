# karhutla phase B (v0.2): weekly empirical hazard

Date: 14 December 2026. The user asked for all three stages to be done in
sequence without waiting for approval per stage; this document records the
decisions used.

## Question answered

For each 0.1° cell (about 11 km) in Indonesia: what is the probability of at
least one vegetation hotspot detection next week? This probability is about
**satellite detections**, not burned area.

## Stages

| Stage | Added features | Data | Account |
| --- | --- | --- | --- |
| 1 | hotspot history, peat | FIRMS S-NPP 2012–2025, Peat-ML | no |
| 2 | rainfall anomaly | open rainfall (CHIRPS v2.0 via IRI Data Library; the CHC v3.0 server is too slow) | no |
| 3 | temperature, humidity, wind | ERA5 in the public ARCO-ERA5 bucket | no |

Each stage is compared with the previous stage and with climatology.

## Decisions

- **Sensor:** S-NPP only. NOAA-20 has only existed since 2018; mixing it makes
  detection counts between years not comparable.
- **Filtering:** same as phase A (drop static sources and low confidence).
- **Week:** days 1..7 of a year are week 0, and so on; the remaining
  days are merged into week 51.
- **Domain:** cells with at least one detection in 2012–2018. The number of test
  detections outside the domain is reported.
- **Time:** the prediction for week t uses only data up to the end of week t−1.
  The climatology for year Y uses only years before Y.
- **Split:** train 2015–2018 to choose settings, validate 2019–2021,
  then retrain 2015–2021 and test 2022–2025.
- **Comparison:** climatology per cell per week with a week window and
  shrinkage. Its parameters are also chosen on validation, so that the comparison
  is not weak.
- **Model:** logistic regression (Newton/IRLS, small ridge) in pure Rust, with no
  linear algebra dependency.
- **Metrics:** Brier score, Brier skill score against climatology, log loss,
  reliability table, per test year. 95% interval from a 4-week block bootstrap
  with an explicit seed.
- **Determinism:** output is byte-identical at any number of threads.

## Approaches considered

| Approach | Pros | Cons |
| --- | --- | --- |
| Logistic regression (chosen) | small, deterministic, easy to inspect | simple relations between features |
| Gradient boosting | usually more accurate | needs a large library or own implementation |
| Smoothed climatology only | simplest | cannot react in a dry year |

## Code shape

- New crate `karhutla-hazard`: cell × week panel, climatology, features,
  logistic regression, metrics. No file I/O.
- CLI: `karhutla hazard backtest` (report.json, report.md) and
  `karhutla hazard predict --date YYYY-MM-DD` (hazard.csv).

## Done criteria

The Brier skill score of each stage is reported on 2022–2025, including when the
result does not beat climatology. The test years are reused by each stage, so
small differences between stages are not read as certain improvements.

## Limitations

- Standard FIRMS files are published several months late; operational use
  needs NRT data, which has not been tested.
- Clouds and smoke cause missed detections, so "no hotspot" is not
  evidence of no fire.

## Changes after review (2026-12-14)

- A run of >= 4 days with no detections at all is treated as missing data (S-NPP was down
  26 July - 11 August 2022). Weeks that are mostly missing are not used
  for fitting, scoring, or climatology.
- Backtest rejects data with a gap > 20 days; predict rejects data that does not
  cover the previous week, or whose filter/cells/history/monthly files differ.
- Cells without rainfall/weather data use the average of other cells.
