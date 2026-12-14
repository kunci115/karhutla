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
| hotspots + peat | 0.127 | 0.098 (0.070 to 0.129) |
| + rain | 0.130 | 0.099 (0.070 to 0.131) |
| + rain, vapour pressure deficit, wind | 0.131 | 0.099 (0.070 to 0.132) |

| Test year | hotspots + peat | + rain | + rain and weather |
|---|---|---|---|
| 2022 | 0.202 | 0.205 | 0.206 |
| 2023 | 0.078 | 0.074 | 0.075 |
| 2024 | 0.052 | 0.056 | 0.056 |
| 2025 | 0.079 | 0.081 | 0.082 |

## Reading

- The model beats climatology in all four test years, by 5 to 21 %.
- **Rain and weather add almost nothing here**: about 0.001 of skill, and 2023
  gets slightly worse. No interval was computed for the difference between
  inputs, so these runs do not show that the extra data helps at all.
- One possible reason, not tested: recent hotspots already reflect a dry spell,
  and monthly inputs that lag by up to a month come too late to add to that.
  Daily or forecast weather was not tried, so this says nothing against weather
  in general.
- Simplest recommendation: use hotspots and peat.
- Reliability is reasonable. Forecasts between 0.05 and 0.3 are low by 1 to 4
  points; forecasts between 0.5 and 0.9 are high by 3 to 4 points.

## Caveats

- The test years were scored more than once: the range of ridge and climatology
  settings was widened after a first run had already scored them (0.098 before
  and after), and then three input sets were compared on them. Every setting
  was still chosen on validation years only.
- Four test years hold few independent fire seasons. 2015 and 2019, the large
  haze years, are in fitting and validation, not in the test.
- Only S-NPP is used, so that the sensor mix is the same in every year.
- The interval resamples 4-week blocks of the test period; it does not include
  the uncertainty of fitting.
- Rain is CHIRPS **v2.0** from the IRI Data Library. Weather is ERA5 sampled at
  05 UTC on four days per month, not a full monthly mean.

## Reproducibility

The reports are byte-identical at 1 and 10 threads on the same machine. A run
takes 5 to 13 seconds and at most 1.7 GB of memory.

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
