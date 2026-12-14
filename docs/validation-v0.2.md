# Validation of the v0.2 hazard model on Indonesian data

Run on 2026-12-14, Apple M5. Reproduce with the commands at the end.

## What is predicted

The probability that a 0.1° cell has at least one vegetation hotspot (VIIRS
S-NPP, low confidence removed) in a given week. It is **not** the probability of
a burned house, a burned hectare or a confirmed fire.

- Domain: 13,704 cells with at least one detection between 2012 and 2018.
  1,143 later detections fall outside it and are not scored.
- Weeks: 52 per calendar year; the last one holds the remaining days.
- Years: fitted on 2015–2018, settings chosen on 2019–2021, refitted on
  2015–2021, scored on 2022–2025.
- Everything used to predict a week comes from before that week. Rain and
  weather use only months that had ended.
- Benchmark: a seasonal climatology per cell (window ±4 weeks, strength 30),
  tuned on the same validation years. Model: ridge logistic regression.

## Results

Brier skill is the share of the climatology's Brier score that the model
removes. 0 means no better than climatology, 1 is perfect.

| Inputs | Validation 2019–2021 | Test 2022–2025 (95% interval) |
|---|---|---|
| hotspots + peat | 0.127 | 0.095 (0.066 to 0.129) |
| + rain | 0.130 | 0.095 (0.065 to 0.131) |
| + rain, vapour pressure deficit, wind | 0.131 | 0.096 (0.066 to 0.131) |

| Test year | hotspots + peat | + rain | + rain and weather |
|---|---|---|---|
| 2022 | 0.192 | 0.195 | 0.196 |
| 2023 | 0.078 | 0.074 | 0.075 |
| 2024 | 0.047 | 0.051 | 0.052 |
| 2025 | 0.081 | 0.083 | 0.084 |

## Reading

- The model beats climatology in all four test years, by 5 to 20 %.
- **Rain and weather add almost nothing here**: about 0.001 of skill, and 2023
  gets slightly worse. No interval was computed for the difference between
  inputs, so these runs do not show that the extra data helps at all.
- One possible reason, not tested: recent hotspots already reflect a dry spell,
  and monthly inputs that lag by up to a month come too late to add to that.
  Daily or forecast weather was not tried, so this says nothing against weather
  in general.
- Simplest recommendation: use hotspots and peat.
- Reliability, for hotspots + peat: forecasts below 0.02 (53 % of rows) are 1.6
  to 1.8 times the observed rate; between 0.1 and 0.3 they are about 3 points
  low; between 0.5 and 0.9 they are 4 to 6 points high.

## Missing satellite days

S-NPP delivered nothing from 26 July to 11 August 2022, in the fire season, and
had shorter breaks in 2024. A run of four or more days without any detection in
the input files is treated as missing data. Weeks that are mostly missing (5 of
them in 2015–2025) are not fitted or scored, and do not count in the
climatology. Features just after a break still see too few hotspots.

A run stops if the data have more than 20 days in a row without any detection,
or end that long before the last test year does: that means files are missing or
cut. Give whole national files and choose a region with `--bbox`.

## Forecasting

`hazard predict` takes the settings from a report, but **refits** the model on
every year before the forecast year. The backtest scored one model, fitted up to
2021, so the scores above are not measured for that yearly refit. It refuses
data that do not cover the week before, years up to the end of the fit years,
and filters, cells, history or monthly files that differ from the backtest.

## Caveats

- The test years were scored more than once: the range of ridge and climatology
  settings was widened after a first run had already scored them, missing
  satellite weeks were removed after a review, and three input sets were
  compared on them. Every setting was still chosen on validation years only.
- The domain (cells with a hotspot in 2012–2018) includes the fit years
  2015–2018, so training rows are slightly conditioned on later fires. The test
  years are not affected.
- Monthly values are assumed to be available the day the month ends. Final
  CHIRPS appears weeks later, so real use would do no better than shown.
- Four test years hold few independent fire seasons. 2015 and 2019, the large
  haze years, are in fitting and validation, not in the test.
- Only S-NPP is used, so that the sensor mix is the same in every year.
- The interval resamples 4-week blocks of the test period; it does not include
  the uncertainty of fitting.
- Rain is CHIRPS **v2.0** from the IRI Data Library. Weather is ERA5 sampled at
  05 UTC on four days per month, not a full monthly mean.

## Reproducibility

The reports are byte-identical at 1 and 10 threads on the same machine. A run
takes 7 to 15 seconds on 10 threads and at most 1.7 GB of memory.

## Commands

```sh
./scripts/fetch_history.sh
./scripts/prepare_peat.sh
./scripts/fetch_rain.sh
./scripts/fetch_weather.sh
cargo build --release
input=""
for year in $(seq 2012 2025); do
    input="$input --input data/firms/viirs-snpp_${year}_Indonesia.csv"
done
karhutla=target/release/karhutla
$karhutla hazard backtest $input --peat data/peat/peat_indonesia.tif --out data/out/hazard_stage1
$karhutla hazard backtest $input --peat data/peat/peat_indonesia.tif \
  --rain data/rain --out data/out/hazard_stage2
$karhutla hazard backtest $input --peat data/peat/peat_indonesia.tif \
  --rain data/rain --vpd data/weather/vpd --wind data/weather/wind \
  --out data/out/hazard_stage3
```
