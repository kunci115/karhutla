# Validation of the v0.3 spread model on Indonesian data

Run on 2026-12-14, Apple M5. Reproduce with the commands at the end.

## What is predicted

The probability that a 0.01° cell (about 1.1 km) near a fire has a vegetation
hotspot (VIIRS S-NPP, low confidence removed) on the next day. A day is a day in
western Indonesia (UTC+7).

- Candidate cells on day d: within 3 km of a cell with a hotspot on day d, and
  without any hotspot from d−4 to d.
- Season: 1 July to 30 November.
- Years: fitted on 2015–2018, ridge chosen on 2019–2021, refitted on 2015–2021,
  scored on 2022–2025.
- Inputs come from day d or earlier. Wind is ERA5 at 05 UTC **of day d**, so no
  weather forecast is used.
- Benchmark: a logistic model that knows only the distance to the fire. Model:
  ridge logistic regression.

## Results

3,578,342 candidate cells in the test years, 35,333 of them (0.99%) with a
hotspot the next day.

**Only 16.4% of all new hotspots were candidates.** The other 84% appeared more
than 3 km from any fire of the day before, and the model says nothing about
them.

Skill is the share of the Brier score of the distance-only model that is
removed. "Captured" is the share of burned candidates found in the 5% of each
day's candidates ranked highest; a random ranking finds 5%. Cells tied at the
cut share the places left.

| Inputs up to | Validation skill | Test skill | 95% interval | Captured in top 5% |
|---|---|---|---|---|
| distance | 0.000 | 0.000 | benchmark | 9.7% |
| + nearby fires | 0.0156 | 0.0100 | 0.0081 to 0.0129 | 19.3% |
| + history | 0.0184 | 0.0132 | 0.0111 to 0.0163 | 21.2% |
| + peat | 0.0185 | 0.0133 | 0.0112 to 0.0164 | 21.3% |
| + wind | 0.0190 | 0.0137 | 0.0115 to 0.0168 | 21.2% |

| Test year | Days | Candidates | With hotspot | Skill | Captured |
|---|---|---|---|---|---|
| 2022 | 132 | 340,741 | 1,573 | 0.028 | 18.2% |
| 2023 | 146 | 1,721,055 | 21,369 | 0.013 | 23.3% |
| 2024 | 117 | 750,924 | 5,316 | 0.014 | 17.3% |
| 2025 | 146 | 765,622 | 7,075 | 0.012 | 18.1% |

## Reading

- The gain over distance alone is **small but present in all four test years**.
- Ranking is where it helps: the top 5% holds about 21% of the burned
  candidates, four times a random pick. Still, only about 4 in 100 of those
  flagged cells have a hotspot the next day.
- Counted against **all** new hotspots, the top 5% holds about 3% of them
  (21% of 16%). This is not a warning system.
- Most of the gain comes from how many fires are nearby, how strong they are and
  how active the wider area was. Fire history adds a little.
- **Peat and wind add almost nothing here.** No interval was computed for the
  difference between input sets. One possible reason for wind, not tested: one
  0.25° value at one hour is too coarse for a step of 1 to 3 km. This says
  nothing against wind in a physical spread model.
- Reliability: forecasts below 0.2 (more than 99.99% of rows) are within 0.0012
  of the observed rate in each bin. Below 0.01, where most rows are, they are
  about 9% too high in relative terms. The 161 rows above 0.2 are too few to
  judge.

## Reach

The 16.4% was recounted from the raw FIRMS files by a separate script, with the
same numbers of hits and new hotspots. An earlier note of 22 to 34% in the
README did not use this definition and was wrong for it.

In that recount, taking the fires of the last five days as sources, not only
those of day d, would raise reach to 34.4%. This was seen on the test years, so
it is not part of the model. Adopting it would mean choosing it on the
validation years, and the test years would no longer be untouched.

## Caveats

- A hotspot is not a fire front. The satellite passes twice a day, and a "new"
  hotspot can be a fire that was there but hidden by cloud or smoke, or a
  separate ignition.
- The model is not compared with a physical spread model.
- The 3 km radius was fixed after reach had been measured on 2019, 2023 and
  2025, two of which are test years.
- The test years were scored twice. A review after the first run changed two
  rules: a day without any detection is now missing (before, only four or more
  in a row), and ties in "captured" are shared. Skill moved by less than 0.001.
- Four test years hold few independent fire seasons; 2023 supplies 60% of the
  hotspots. 2015 and 2019 are in fitting and validation, not in the test.
- Only S-NPP is used, and input with another satellite is refused. A day
  without any detection in the files is treated as missing, so days are not
  scored if they, or the day after, or one of the four before, are missing.
- The interval resamples 4-week blocks of the test period; it does not include
  the uncertainty of fitting.
- Using day-d wind at 05 UTC assumes the forecast is made after it is known.
  ERA5 itself appears days later.

## Forecasting

`spread predict` applies the coefficients of a report without refitting. It
refuses years up to the end of the validation years, data that do not reach past
midnight at the end of the forecast day, a missing day among the last five, a
history that differs from the backtest or has a gap over 20 days, other filters,
peat or satellites. The evening satellite passes belong to the forecast day, so
a forecast for tomorrow can only be made in the early hours of tomorrow.

## Reproducibility

The reports are byte-identical at 1 and 10 threads on the same machine. A run
took 8 seconds on 10 threads and 1.4 GB of memory.

## Commands

```sh
./scripts/fetch_history.sh
./scripts/prepare_peat.sh
./scripts/fetch_wind.sh
cargo build --release
input=""
for year in $(seq 2012 2025); do
    input="$input --input data/firms/viirs-snpp_${year}_Indonesia.csv"
done
target/release/karhutla spread backtest $input \
  --peat data/peat/peat_indonesia.tif --wind data/wind --out data/out/spread_v03
```
