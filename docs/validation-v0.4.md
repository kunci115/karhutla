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
- 100,000 simulated years. Bootstrap: 1,000 replicates for `resample`, 200 for
  `parametric`.

## Results

Average annual loss: **32.4 million** (`resample`) and **32.0 million**
(`parametric`). The two models agree on it.

Return periods, in millions of units. A dagger (†) marks a period longer than the
14-season record; those values are not backed by data.

| Period (years) | `resample` OEP | `resample` AEP | `parametric` OEP | `parametric` AEP (95% interval) |
|---|---|---|---|---|
| 2 | 0.48 | 21.1 | 0.80 | 27.3 (9.9 to 52.6) |
| 5 | 1.85 | 61.1 | 2.11 | 50.8 (27.4 to 76.4) |
| 10 | 3.13 | 87.8 | 3.57 | 63.1 (35.1 to 94.3) |
| 14 | 4.04 | 119.5 | 4.46 | 69.3 (37.8 to 101.3) |
| 20 † | 5.03 | 123.6 | 5.63 | 76.1 (40.7 to 110.4) |
| 50 † | 6.94 | 126.6 | 10.2 | 94.5 (48.3 to 135.4) |
| 100 † | 7.81 | 127.9 | 15.7 | 109.1 (52.6 to 154.9) |
| 200 † | 8.48 | 129.0 | 24.2 | 124.8 (56.5 to 179.0) |
| 250 † | 8.68 | 129.3 | 27.5 | 130.1 (58.5 to 186.6) |

`resample` has an interval only for periods within the record, for example
49.8 to 124.9 million for the AEP at 10 years.

The expected loss of each season (invented units, millions) shows how uneven
the record is: 2015 holds 124.9 (28% of all), 2014 87.5, 2019 62.0, 2012 45.5,
2013 37.6, 2023 29.2, and the other eight seasons 3.4 to 21.7.

## Reading

- **The models agree on the average and differ in the tail.** At 14 years the
  AEP is 119.5 million for `resample` and 69.3 million for `parametric`. The
  record is very uneven: 2015 alone holds 28% of all expected loss, and the
  14-year AEP of `resample` (119.5) is close to that season's 124.9, the 10-year
  value (87.8) to 2014's 87.5. `resample` replays seasons whole. `parametric` draws the number of events from a
  negative binomial and each severity independently, so a bad season is only as
  bad as chance makes it. This is a possible reason, not tested, and it means the
  `parametric` aggregate tail is probably too low where seasons are strongly
  clustered. The `parametric` interval at 14 years (37.8 to 101.3) does not
  contain the `resample` value.
- **Beyond 14 years `resample` is flat:** it cannot exceed the worst season, so
  its AEP only creeps up from 123.6 to 129.3 million between 20 and 250 years.
  Only `parametric` can extend past the record, with an interval that is wide
  (58.5 to 186.6 million at 250 years).
- **The curve is a staircase.** With 14 seasons there are 14 distinct annual
  outcomes before the damage uncertainty of each event. A period that falls on
  an edge of a step (for example 2 years with 12 seasons) can move to the next
  step from one run to another; the condensing test therefore compares periods in
  the middle of a step.
- **Occurrence losses (OEP) are small next to aggregates:** the largest single
  event is a few percent of a bad year, since a season holds hundreds of
  thousands of small events.

## Condensing of small events

Events with a mean loss below `τ` are replaced per season by a Normal draw with
their summed mean and variance. On synthetic data (12 seasons, 3,000 events
each, 10,000 years) the AAL differs from the full simulation by 1.2%, the AEP
at 5 and 10 years by 0.5% and 0.1%. The OEP of the condensed run leaves out
small events, so it is too low by at most `τ` (17,578 units here, 3.7% of the
2-year `resample` OEP of 0.476 million).

## Speed and memory

| Step | Time | Memory |
|---|---|---|
| `demo-exposure`, 1.0 million events | 4.9 s | 1.1 GB |
| `run`, `resample` | 5.3 s | 1.2 GB |
| `run`, `parametric` | 6.9 s | 1.2 GB |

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
- Small events do not enter the OEP.
- `parametric` ignores the pairing of event counts and severities within a
  season (see above).
- The interval of `resample` does not include the uncertainty of each event's
  damage, and neither interval includes uncertainty in exposure or damage curves.

## Reproducibility

Reports are byte-identical at 1 and the default number of threads on the same
machine, for both models, and with the input files in reverse order (tests).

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
