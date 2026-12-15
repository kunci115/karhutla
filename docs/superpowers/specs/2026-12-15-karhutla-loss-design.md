# Design v0.4: loss engine (ELT, YLT, OEP/AEP)

Date: 2026-12-15. Status: awaiting approval. Follows the
[library design](2026-12-12-karhutla-library-design.md), the phase after
events, hazard and spread.

## Goal and reason

Fill a gap: Python has OasisLMF and CLIMADA, Rust has no crate that turns
**catastrophe events + asset values + damage curves** into an **event loss table
(ELT), a year loss table (YLT), OEP/AEP curves and the average annual loss
(AAL)**. The crate `prospicio-aggregate` exists, but it is general actuarial
code: it knows nothing about events with a location. Results must be identical at
any thread count and on the M5 (project rule).

User's choice: **A**, a general engine that can be tested mathematically. The
demo uses Indonesian fire events and example asset values that are labelled as
invented.

### Non-goals

- A real rupiah loss estimate for Indonesia (no asset-value or damage data has
  been checked).
- Layered reinsurance, policies, deductibles and post-event demand surge.
- Losses from smoke, health or carbon.

### Anti-goals (failure even if the tests pass)

- A return period above the record length is printed as if the data supported it.
- Results depend on the number of threads.
- The demo is read as a real loss.

## Approaches

| | Method | Note |
|---|---|---|
| 1 | Resample historical seasons (`resample`) | base; the events of one season stay together |
| 2 | Frequency and severity model (`parametric`) | option; the only one that can pass the record |
| 3 | From the v0.2 weekly probabilities | rejected: cells are independent, so simultaneous losses vanish |

Chosen: **1 as the base, 2 as an option**.

**An honest limit:** `S` historical seasons (14 in our data) give only `S`
different annual outcomes. The curve of method 1 is a staircase of `S` steps; it
looks smooth only because the damage uncertainty of each event is drawn at
random. Therefore:

- Return period `R ≤ S`: the value comes from the data.
- `R > S`: every row of `curves.csv` carries a column `beyond_record = true`.
  Method 1 still prints the value (it cannot exceed the worst season, and is
  flagged), without an interval. Method 2 prints the value and an uncertainty
  interval.
- No row lacks that column; a test checks it.

## Scale: small events are condensed

The fire catalog holds about **140 thousand events per season**, most of them a
single hotspot. Drawing every event for every simulated year is not feasible
(`Y·λ ≈ 10¹⁰`). So events are split by a threshold `τ` on `mean_loss`:

- **Large** (`mean_loss ≥ τ`): simulated one by one. `τ` is the smallest value
  that keeps the average number of large events per season at most `M` (default
  200).
- **Small**: per season only the sum of means and the sum of variances are kept
  (`Σ mean`, `Σ var`). The small loss of a year is drawn from a Normal
  (truncated at zero) with the parameters of that season. Small events do not
  enter the OEP; the OEP error is at most `τ`.
- `τ` and `M` are written to the report. A test compares the result with a full
  simulation without condensing on medium-sized synthetic data; the AAL and AEP
  differences must stay under a tolerance set in the test.

## Flow and interfaces

```
footprints (event, cell, intensity) ─┐
exposure   (lat, lon, class, value) ─┼─> ELT ─> YLT ─> OEP, AEP, AAL
vulnerability (class, intensity → ratio, cv) ┘
```

New crate `karhutla-loss`. Its core types do not depend on fire.

- `Exposure`: rows `(lat, lon, class, value)`, mapped to the same
  `core::geo::Cell` (functions `cell_y` and `cell_x`) as the event footprints. It
  is read as a stream; only cells that appear in the union of footprints are
  kept, so memory is `O(min(A, footprint cells))`, not `O(A)`.
- `Vulnerability`: per class, points `(intensity, mean ratio, cv)`; linear
  interpolation; constant outside the ends.
- `Footprint`: `(event, cell, intensity)`. The fire adapter uses
  `Event::footprint` with intensity 1.
- Year of an event: the calendar year (UTC) of `first`. An event that crosses
  31 December belongs to its starting year.
- `Elt`: per event `(id, year, rate, mean_loss, sd, max_loss)`; `rate = 1/S`
  (the event happened once in `S` seasons); `max_loss` is the exposed value in
  its footprint.
- Secondary uncertainty per event: one Beta draw with mean `mean_loss` and
  standard deviation `sd` on `[0, max_loss]`. Combined deviation:
  `sd² = (1−ρ)·Σ var_cell + ρ·(Σ sd_cell)²`, with `ρ` = `--damage-correlation`
  (default 1: damage within one fire footprint is strongly correlated). Different
  events are independent.
- `Ylt`: per simulated year `(year_index, n_large, max_event_loss, total_loss)`.
  Rows per event only on request (`--event-rows`).
- Plotting position: the exceedance probability of the `k`-th largest value is
  `k/(Y+1)`; the value at return period `R` is interpolated linearly between the
  two order statistics around position `(Y+1)/R`. OEP uses the largest event loss
  of each year, AEP the total of each year.
- CLI: `karhutla loss run --input firms.csv ... --exposure exposure.csv
  --vulnerability vulnerability.csv --out out/ [--years 100000] [--seed 1]
  [--model resample|parametric] [--damage-correlation 1]`; it writes `elt.csv`,
  `ylt.csv`, `curves.csv`, `report.json` and `report.md` with input hashes.
  `karhutla loss demo-exposure --peat peat.tif --value-peat X --value-other Y
  --out exposure.csv` makes an example exposure (per hectare) only in the cells
  that have an event footprint.

Insured values are plain numbers in the user's unit; the library knows no
currency.

## Method 2 (`parametric`)

- Frequency of large events per season: negative binomial by the method of
  moments (Poisson when the sample variance is at most the mean). It captures
  El Niño seasons through overdispersion, not through pairing the seasons.
- Severity of large events: empirical body (alias sampler), tail above `u` = the
  75th percentile with a Generalised Pareto (GPD) from probability-weighted
  moments (closed form, no iteration). The tail is fitted only when at least 30
  events lie above `u`; otherwise the tail uses the data as they are and the
  report says "tail not fitted".
- Small loss per year: a season drawn uniformly from `S`, with the Normal above.
- Uncertainty interval: 95% percentile bootstrap over the `S` seasons; each
  replicate refits the model and evaluates the curve with `Y_b` years (default
  5,000), `B` replicates (default 200). Method 1 has no bootstrap interval for
  `R > S`; for `R ≤ S` the interval comes from a bootstrap with `B = 1000` over
  the `S` seasons, using season totals (without secondary uncertainty).

## Complexity (Big-O)

Notation: `A` exposure rows, `K` curve points, `E` events, `F` footprint cells
over all events, `q` classes per cell (small), `Y` simulated years, `M` large
events per season (≤ 200), `R` return periods, `P` threads, `S` seasons, `B`
bootstrap replicates.

| Step | Time | Memory | How |
|---|---|---|---|
| Read exposure and keep what is relevant | O(A + F) | O(footprint cells) | streamed; a hash table only for lookup, sums follow the sorted footprint order |
| Loss of one event | O(F_e · (1 + q·log K)) | O(1) | one pass over the sorted footprint cells |
| Whole ELT | O(F · q · log K) | O(E) | each footprint is dropped after use; no E×A join |
| Choose `τ`, condense small events | O(E) | O(E) | quantile selection |
| Sampler (parametric) | O(M·S) | O(M·S) | alias over the large events |
| One simulated year | O(1 + M) | O(1) | a season is drawn, or `N~NB` large events |
| Whole YLT | O(Y·M / P) | O(Y) | only the per-year summary is kept |
| OEP and AEP curves | O(Y log Y + R) | O(Y) | sort once (parallel sort, `total_cmp`) |
| AAL | O(Y) | O(1) | sum per fixed chunk |
| Bootstrap, method 1 | O(B · S log S) | O(S) | |
| Bootstrap, method 2 | O(B · (S log S + Y_b·M / P)) | O(Y_b) | refit and simulate again |

Rule: no step is quadratic in `E`, `A` or `Y`; no per-event per-year rows are
stored unless requested.

## Determinism

- Years are split into fixed chunks (constant size, independent of the thread
  count); each chunk has its own `SplitMix64` stream from `(seed, chunk number)`.
  The result of each year is written to its own index.
- Sums (AAL) are added per chunk and then in order; sorting uses `total_cmp`.
  Transcendental functions go through `libm`, as in earlier phases.
- Test: reports are byte-identical at 1 and 10 threads and with the input order
  reversed.

## Testing

Mathematical correctness (known answers):

- One event, rate `r`, fixed loss `L` (method 2): AAL = `r·L`; the probability
  of exceeding `L` in the OEP is `1−e^{−r}`, within a Monte Carlo error band
  (4 binomial standard deviations).
- Compound Poisson with exponential severity: AAL and OEP against the closed
  form; AEP against a short Panjer recursion written in the test.
- Damage curve: ratio 0 at intensity 0, the curve value at the nodes,
  interpolation between them, constant beyond the ends.
- Empty exposure, or exposure that meets no footprint: AAL is zero, not an
  error.
- Every row of `curves.csv` has the column `beyond_record`; it is true exactly
  when `R > S`.
- Condensing of small events against the full simulation (above).
- Cross-check against a local Python (numpy) computation on small examples; the
  Python script is not part of the repository.
- Scale benchmark: with 10× as many `Y`, time is about 10× (not 100×); a
  separate benchmark, not a test that fails when the machine is slow.

Real data: fire events 2012–2025 from the S-NPP FIRMS files; an example exposure
from the peat map with invented values per hectare; results go to
`docs/validation-v0.4.md` as they are, labelled "example values, not real
losses".

## Left to the builder

- The exact form of the exposure and vulnerability CSV files, as long as the
  columns are as above.
- The Beta and Normal generators, as long as they are deterministic and use
  `libm`.
- Default return periods (suggestion: 2, 5, 10, 14, 20, 50, 100, 200, 250).
- The tolerance of the condensing test, set from synthetic data.

## My own decisions (correct if needed)

- Fire intensity is binary (1 inside the hotspot footprint), because the catalog
  keeps no intensity per cell; the demo damage curve is then one value per class.
- Demo classes: peat and not peat.
- `M = 200`, `ρ = 1`, `Y = 100,000`, 95% bootstrap: defaults that can be changed.
- Condensing small events with a Normal is an approximation; its error is
  measured in the tests and written in the report, not ignored.
