# A forward test on 2026

Run on 2026-12-15. Hotspots up to 2 November 2026 were not seen by the model
when it was fitted; they are the test.

## Data

- S-NPP VIIRS 375 m from the FIRMS area API
  (`scripts/fetch_firms_api.sh`, box 94,-11.5,141.5,6.5).
- 1 January to 31 August 2026: standard processing, 221,758 rows.
  1 September to 2 November 2026: near-real-time (NRT) processing, 459,455 rows.
  NASA's S-NPP NRT feed ended on 2 November 2026 (FIRMS data availability on
  15 December), so **the test stops there**. Of the weeks up to that day, 43
  are scored: week of 9 July has no data on 6 days in a row (11 to 16 July) and
  is skipped as missing, as in v0.2. Other 2026 gaps were 1 to 3 days.
- The box holds some of the neighbouring countries. The model only scores the
  13,979 cells of its own domain (cells with a hotspot in 2012–2021, all inside
  the Indonesia files), so those rows are ignored.
- NRT rows have no `type` column. They are mixed with typed rows, so the static
  source mask handles them; NRT is also replaced by standard processing later.
  Neither was tested for its effect on the result.

2026 has 681,213 rows in this box, the second largest year after 2015 (875,824
in the Indonesia file) and larger than 2019 (437,281).

## Method

Same model as v0.2 (hotspots and peat, ridge logistic regression, benchmark: a
seasonal climatology per cell). Fitted on 2015–2021, settings chosen on
2022–2025, **2026 scored once** up to the last day of data. This is not the
split of `validation-v0.2.md` (fit 2015–2018, validate 2019–2021, test
2022–2025): the later years moved into fitting and validation so that the test
year is the newest one.

```sh
karhutla hazard backtest --input data/firms/viirs-snpp_*_Indonesia.csv data/firms-2026/*.csv \
  --peat data/peat/peat_indonesia.tif --fit 2015:2021 --validation 2022:2025 \
  --test 2026:2026 --until-data-end --out data/out/hazard_2026
```

`--until-data-end` lets the last test year end where the data end. Weeks after
that day are not scored, and `report.json` has `test_data_end`.

## Result: every week of 2026 up to 2 November

| | Rows | Cell-weeks with a hotspot | Brier, climatology | Brier, model | Skill (95% interval) |
|---|---|---|---|---|---|
| 2026, to 2 Nov | 601,097 | 68,067 | 0.0787 | 0.0641 | **0.186** (0.081 to 0.244) |

The model removes 19% of the climatology's error. In the 2022–2025 test of
v0.2 the figure was 0.095 (0.066 to 0.129), and 0.192 in 2022 alone. 2026 is
one year, so this is one more data point, not a better estimate of the skill.

Reliability: forecasts below 0.05 and above 0.5 are close to what happened.
Between 0.05 and 0.3 the model was too low in 2026 (for example 0.14 forecast,
0.20 observed; 0.24 forecast, 0.32 observed), as expected in a year with more
fire than the fitting years.

## Result: five single-week forecasts

`hazard predict` makes the forecast for a week from data that ended before it,
refitting on the years before 2026. The five weeks were chosen before looking
at any result, to cover the year. "Top 100" is the share of the 100 cells with
the highest forecast that had a hotspot that week.

| Week from | Cells with a hotspot | Top 100 | Top 500 | Forecast 0.5 or more: cells, had a hotspot | Forecast under 0.05: cells, had a hotspot (model expected) |
|---|---|---|---|---|---|
| 5 March | 234 | 31% | 19% | 12, 75% | 12,849, 0.8% (1.3%) |
| 18 June | 754 | 58% | 36% | 41, 68% | 10,538, 2.7% (1.8%) |
| 6 August | 3,394 | 97% | 86% | 691, 84% | 5,898, 5.0% (2.1%) |
| 3 September | 4,211 | 92% | 86% | 3,290, 70% | 3,611, 4.0% (2.3%) |
| 1 October | 4,451 | 98% | 95% | 3,180, 77% | 3,741, 4.7% (2.4%) |

In the dry season the cells ranked highest nearly always had a hotspot. In the
quiet months the same ranking was right a third to a half of the time.
Cells with a forecast under 0.05 still had hotspots about twice as often as the
model said in August to October.

## Result: a map of old hot spots

Cells ranked by the number of weeks with a hotspot before the test year; how
much of the test year's hotspots fell in the top cells.

| Test year, ranked on | Top 5% of cells | Top 10% | Top 20% | Hotspots in a ranked cell |
|---|---|---|---|---|
| 2019, from 2012–2018 | 18% | 32% | 54% | 99.9% |
| 2023, from 2012–2022 | 20% | 36% | 60% | 99.9% |
| 2026, from 2012–2025 | 10% | 21% | 42% | 90.5% |

Nearly every cell in the top 20% had a hotspot in every year (97% to 99%), so
"did it burn" is not a useful test of a map: the domain is almost everywhere.
What differs is concentration. In 2026 the fire was spread more widely than in
2019 or 2023, so the old map was less informative. Part of the 9.5% outside the
ranked cells is in neighbouring countries (the box is not cut to Indonesia's
border); this was not separated.

## What this does and does not show

- The model gives next-week odds, from hotspots up to the day before. It did
  not foresee in January that August would be a bad month. That needs a
  seasonal forecast of dryness, and the monthly rain and weather inputs tried
  in v0.2 added almost nothing.
- One year, partly scored (43 weeks, until the satellite feed ended). The
  interval resamples 4-week blocks and does not include the uncertainty of the
  fit.
- Standard and NRT processing are mixed in 2026 and in no earlier year.
- 2026 was scored once. The first run failed before scoring because the data
  did not cover the year; no setting was changed after seeing a score.
- The forecast for the week of 6 August used a previous week with 3 days
  without satellite data (3 to 5 August), so it saw fewer hotspots than there
  were.

## S-NPP and NOAA-20 side by side

`karhutla report` takes one satellite per run. The same block (113.9, -2.7,
114.4, -2.2, central Kalimantan) was run once on S-NPP and once on NOAA-20 for
2018 to 2026, with NOAA-20 files from the FIRMS area API (standard processing to
31 August, near real time after; to 14 December 2026).

| Year | S-NPP hotspots | S-NPP ha | NOAA-20 hotspots | NOAA-20 ha | Days without data, S-NPP / NOAA-20 |
|---|---|---|---|---|---|
| 2018 | 412 | 4,711 | 399 | 4,359 | 0 / 90 |
| 2019 | 12,095 | 52,762 | 11,763 | 52,481 | 0 / 0 |
| 2020 | 7 | 127 | 6 | 98 | 0 / 0 |
| 2021 | 14 | 225 | 9 | 169 | 0 / 0 |
| 2022 | 2 | 28 | 2 | 42 | 15 / 0 |
| 2023 | 3,086 | 21,445 | 2,679 | 21,698 | 2 / 5 |
| 2024 | 16 | 211 | 25 | 380 | 20 / 1 |
| 2025 | 2 | 70 | 9 | 183 | 1 / 0 |
| 2026 | 14,621 | 82,659 | 15,534 | 86,962 | 76 / 17 |

Reading it:

- The two satellites agree on which years were bad (2019, 2023, 2026) and which
  were quiet. The mean footprint is 18,027 ha a year on S-NPP and 18,486 ha on
  NOAA-20.
- Small counts differ more (2024: 16 against 25; 2025: 2 against 9), as expected
  when a few detections decide a year. Do not add the two or treat one as a
  check on the other's exact number.
- Outages do not coincide. The S-NPP gaps of 2022 (15 days) and 2024 (20 days)
  are not gaps for NOAA-20, and NOAA-20 has none of S-NPP's 2026 gap after 2
  November. NOAA-20 has no data before April 2018 (90 days in 2018), so its
  record is 9 seasons, not 15.
- So NOAA-20 is the way to keep a record going after S-NPP's feed ended, as a
  record of its own: its return periods rest on 9 seasons and say less.

## Plot screening on both satellites

Run on 2026-12-19. The 100 public plantation plots of
[plot-screening-test.md](plot-screening-test.md) were screened once with S-NPP
and once with NOAA-20, over the same years (2018 to 2025; NOAA-20 starts in
April 2018), with `report --per-feature --since 2021` and the same peat map.

| Check | S-NPP | NOAA-20 |
|---|---|---|
| Plots with a hotspot in 2018 to 2025 | 31 | 28 (24 in both, 11 differ) |
| Plots with a hotspot in 2021 to 2025 | 13 | 20 (11 differ) |
| Total mean annual footprint (ha) | 338 | 418 |
| Total footprint in 2021 to 2025 (ha) | 1,561 | 1,884 |

- NOAA-20 reads about 20 to 25 % more footprint than S-NPP on these plots, and
  the two do not flag the same plots: about one plot in ten changes between
  "fire" and "no fire", and mostly the small ones. Plots are small (100 to 5,000
  ha), so a single hotspot decides.
- The ranking of plots agrees fairly well: rank correlation 0.80 for the mean
  annual footprint, 0.68 for 2021 to 2025; the large totals correlate at 0.97
  to 0.98. 8 of the 10 plots with the most footprint are the same.
- The peat shares are identical (they do not use the satellite).
- Reading: either satellite is good for ranking plots, neither is a verdict on
  one plot. A screening that lists "no hotspot" for a plot should say which
  satellite was used, and a plot that matters should be run on both. This is one
  draw of 100 plots in Indonesia; no burned-area reference was used.
