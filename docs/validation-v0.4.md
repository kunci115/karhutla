# Validation of the v0.4 loss engine on Indonesian fire events

Run on 2026-12-15, Apple M5. Reproduce with the commands at the end.

**The asset values and damage ratios below are invented. The losses are example
numbers in arbitrary units, not estimates of real losses.** The run shows that
the engine works at scale and what its curves look like; it says nothing about
what fires cost in Indonesia.

## What is computed

Events are fire events from S-NPP hotspots 2012–2025 (1 km and 5 days linking,
low confidence removed). For each event the loss is the value of the assets in
its footprint times a damage ratio:

- Exposure (`loss demo-exposure`): every 375 m cell of any event footprint,
  1,936,110 cells, with an invented value of 100 per hectare on peat and 10 per
  hectare elsewhere.
- Damage curve: at intensity 1 (a hotspot footprint is all the catalog knows),
  a mean damage ratio of 0.5 on peat and 0.2 elsewhere, with a coefficient of
  variation of 0.3. Damage within one footprint is fully correlated (`ρ = 1`).
- 1,036,401 events in 14 seasons, all with a loss because the demo exposure
  covers every footprint. 2,755 of them (about 200 per season) are simulated one
  by one; the rest are condensed per season. The threshold `τ` is 17,578 units.
- 100,000 simulated years (100,002 for `resample`, rounded up to a whole number
  of seasons). Bootstrap: 1,000 replicates for `resample`, 200 for
  `parametric`.

## Results

Average annual loss: **32.06 million** (`resample`; the exact mean of the event
table is 32.0645 million) and **31.97 million** (`parametric`). The two models
agree on it.

Return periods, in millions of units, from the default run (seed 1). A dagger
(†) marks a period longer than the 14-season record; those values are not backed
by data.

| Period (years) | `resample` OEP | `resample` AEP | `parametric` OEP | `parametric` AEP (interval) |
|---|---|---|---|---|
| 2 | 0.47 | 15.9 | 0.80 | 27.3 (9.9 to 52.6) |
| 5 | 1.82 | 61.0 | 2.11 | 50.8 (27.4 to 76.4) |
| 10 | 3.07 | 87.7 | 3.57 | 63.1 (35.1 to 94.3) |
| 14 | 3.96 | 113.5 | 4.46 | 69.3 (37.8 to 101.3) |
| 20 † | 4.93 | 123.4 | 5.63 | 76.1 (40.7 to 110.4) |
| 50 † | 6.91 | 126.5 | 10.2 | 94.5 (48.3 to 135.4) |
| 100 † | 7.78 | 127.8 | 15.7 | 109.1 (52.6 to 154.9) |
| 200 † | 8.45 | 128.9 | 24.2 | 124.8 (56.5 to 179.0) |
| 250 † | 8.66 | 129.2 | 27.5 | 130.1 (58.5 to 186.6) |

`resample` has an interval only for periods within the record, for example
49.8 to 124.9 million for the AEP at 10 years.

The expected loss of each season (invented units, millions) shows how uneven
the record is: 2015 holds 124.9 (28% of all), 2014 87.5, 2019 62.0, 2012 45.5,
2013 37.6, 2023 29.2, and the other eight seasons 3.4 to 21.7.

## Reading

- **The models agree on the average and differ in the tail.** At 14 years the
  AEP is 113.5 million for `resample` and 69.3 million for `parametric`, and the
  `parametric` interval (37.8 to 101.3) does not contain the `resample` value.
  The record is very uneven: 2015 alone holds 28% of all expected loss, and the
  14-year AEP of `resample` is close to that season's 124.9. `resample` replays
  seasons whole. `parametric` draws the number of large events from a negative
  binomial (dispersion 0.67) and each severity independently of the season, so
  a season as bad as 2015 is less likely in it. That is a possible reason and was
  not tested.
- **Beyond 14 years `resample` is nearly flat:** it replays the 14 seasons, so
  its AEP only creeps up from 123.4 to 129.2 million between 20 and 250 years
  (the small rise comes from the damage draws on top of the worst season). Only
  `parametric` can extend past the record, with a wide interval (58.5 to 186.6
  million at 250 years).
- **The `parametric` tail depends on a modelling choice.** The model is fitted to
  the large events (those above `τ`), at most `--large-per-season` of them per
  season on average, and the small events are condensed and drawn independently
  of the number of large events. On the same data:

  | `--large-per-season` | OEP at 250 y | AEP at 14 y | AEP at 250 y |
  |---|---|---|---|
  | 20 | 16.2 | 81.4 | 115.1 |
  | 200 (default) | 27.5 | 69.3 | 130.1 |
  | 2000 | 40.5 | 73.6 | 156.2 |

  The setting changes the 250-year OEP by a factor of 2.5. Treat the
  `parametric` values beyond the record as one reading, not as the answer. The
  fitted tail has a shape of 0.62, so the variance of one event loss is infinite
  and the fit is capped at 0.9.
- **The curve is a staircase.** With 14 seasons there are 14 distinct annual
  outcomes before the damage uncertainty of each event. `resample` replays every
  season the same number of times (the 100,000 years are rounded up to 100,002),
  so the curves no longer move with the seed where a period falls on the edge of
  a step (2 and 14 years here). Before this was fixed, seed 2 gave 89.8 million
  instead of 119.5 for the 14-year AEP. The value at such a period is still
  between two seasons: it takes the exact rank (Y+1)/R and interpolates.
- **The `resample` interval cannot exceed the worst season.** It is a percentile
  bootstrap of seasons, so its upper end is the worst season's mean total
  (124.9 million) at 5, 10 and 14 years. It is a 2.5% to 97.5% range of that
  bootstrap, not a claim of 95% coverage, and it does not include the damage
  uncertainty of each event.
- **Occurrence losses (OEP) are small next to aggregates:** a season holds 28,000
  to 172,000 events here, so the largest single event is a small part of a bad
  year.

## Condensing of small events

Events with a mean loss below `τ` are replaced per season by a Normal draw with
their summed mean and variance. This keeps the mean exactly and changes the shape
of a season's total slightly. On synthetic data (12 seasons, 3,000 events each,
10,000 years) the condensed and the full simulation differ by 1.2% in the AAL
and by 0.5% and 0.1% in the AEP at 5 and 10 years; with 10,000 years the AAL
difference is of the size of Monte Carlo noise, so it is an upper bound on the
condensing error, not a measurement of it. The OEP of the condensed run leaves
out the individual small events: their losses are at most `max_loss` of each
event, which here reaches 87,047 (about 5 `τ`), against a 2-year OEP of 0.47
million. That is small here because every season has large events far above `τ`,
but it is not a general bound.

## Speed and memory

| Step | Time | Peak memory |
|---|---|---|
| `demo-exposure`, 1.0 million events | 4.9 s | 1.1 GB |
| `run`, `resample` | 5.1 to 5.4 s | 1.3 to 1.8 GB |
| `run`, `parametric` | 7.0 s | 1.8 GB |

Most of the time is reading the 14 FIRMS files and linking events. The
benchmark `cargo test --release -p karhutla-loss --test scale -- --ignored
--nocapture` shows that time grows about linearly: 10 times the simulated years
took 7.6 times as long (0.037 s to 0.282 s), and 10 times the events took 10.1
times as long for the event loss table (0.005 s to 0.047 s).

## Caveats

- The values and damage ratios are invented; the intensity of a fire is binary.
- The footprint is the area covered by hotspots, not burned area.
- Fourteen seasons are few. Anything beyond 14 years rests on a fitted tail and
  the intervals say so.
- Small events do not enter the OEP individually.
- `parametric` depends on `--large-per-season` and on the independence of counts
  and severities (see above).
- Neither interval includes the uncertainty of each event's damage, of the
  exposure values or of the damage curves.
- The record is the period the input files cover, from the first to the last
  year of their detections; a quiet year inside it counts as a season. Give
  files that cover whole years.
- A damage standard deviation too large for any Beta distribution with that mean
  (a mean ratio above about 0.92 with a coefficient of variation of 0.3) is
  reduced to the largest possible one, and the event becomes nearly all or
  nothing.

## Reproducibility

Reports are byte-identical at 1 and the default number of threads on the same
machine, for both models, and with the input files in reverse order (tests). The
order of the classes in the damage-curve file does not change them either.

## Commands

```sh
./scripts/fetch_history.sh
./scripts/prepare_peat.sh
cargo build --release
input=""
for year in $(seq 2012 2025); do
    input="$input --input data/firms/viirs-snpp_${year}_Indonesia.csv"
done
karhutla=target/release/karhutla
$karhutla loss demo-exposure $input --peat data/peat/peat_indonesia.tif \
  --value-peat 100 --value-other 10 --out out/demo
printf 'class,intensity,mean_ratio,cv\npeat,1.0,0.5,0.3\nother,1.0,0.2,0.3\n' \
  > out/demo/vulnerability.csv
$karhutla loss run $input --exposure out/demo/exposure.csv \
  --vulnerability out/demo/vulnerability.csv --model resample --out out/resample
$karhutla loss run $input --exposure out/demo/exposure.csv \
  --vulnerability out/demo/vulnerability.csv --model parametric --out out/parametric
```
