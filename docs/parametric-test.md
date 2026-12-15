# A parametric-trigger test against MCD64A1 burned area

Run on 2026-12-15. This asks one question: if an insurance trigger were "the
hotspot footprint of the year in this site reaches T", how often would it pay
when a fire burned the site, and how often would it pay when none did?

## What this does and does not show

- **Shown:** how well the hotspot footprint that `karhutla report` gives
  predicts burned area from MCD64A1, site by site, in two years.
- **Not shown:** a product price, a payout curve, or anything about years other
  than 2019 and 2023. Both were strong fire years (El Niño), so the test says
  little about quiet years or about a site that burns rarely.
- MCD64A1 is itself a satellite product at 500 m. It misses small burns. A
  payment that the test calls "false" may sit next to a fire the reference did
  not see.

## Method

- **Sites.** The MODIS sinusoidal grid of tiles h28v09, h29v08 and h29v09
  (southern Sumatra and Kalimantan) was cut into blocks of 10 × 10 pixels,
  about 4.6 km a side and 2,148 ha. 57,149 blocks have at least half land. A
  seeded random sample of 6,000 was kept, so the base rates below are those of
  the region, not of a hand-picked set.
- **Reference.** MCD64A1 Collection 6.1: a block-year has `burned` hectares when
  any month has a burn date from 1 to 366 in its pixels.
- **Prediction.** The FIRMS VIIRS S-NPP files of 2019 and 2023 (Indonesia,
  default filter, low-confidence rows dropped), run through
  `karhutla report --per-feature` on the 6,000 block polygons. The footprint of
  a year is the area covered by hotspot footprints of that year in the block.
- **Trigger.** The footprint of the year is at least T times the area of the
  site, with T from 1 % to 50 % ("any hotspot" is any footprint above zero).
- **Loss event.** Burned area of at least 5 %, 10 % or 25 % of the site.
- **Out of sample.** T was chosen on one year (best F1) and tested on the other.

## What the data look like

| | 2019 | 2023 |
|---|---|---|
| Sites with any MCD64A1 burned area | 499 | 263 |
| Sites with any hotspot | 2,323 | 2,005 |
| Sites with 10 % or more burned | 225 | 106 |
| Rank correlation of footprint and burned area, all sites | 0.44 | 0.31 |
| Same, where both are positive | 0.67 | 0.65 |
| Median footprint ÷ burned area, sites 10 % or more burned | 0.93 | 0.84 |

Hotspots are four to nine times more common than MCD64A1 burned sites. At block
scale the footprint is not larger than the burned area where a site burned, which
differs from the 2 to 3 times found against 20 m Sentinel-2 maps in
[validation-v0.1.md](validation-v0.1.md): MCD64A1's 500 m pixels miss small
burns, so the two references disagree with each other.

## Result: loss event is 10 % of the site burned

| T | Year | Payments | Events | Events paid | Payments that were events | Missed | False payments |
|---|---|---|---|---|---|---|---|
| any hotspot | 2019 | 2,323 | 225 | 98 % | 10 % | 4 | 2,102 |
| any hotspot | 2023 | 2,005 | 106 | 99 % | 5 % | 1 | 1,900 |
| 5 % | 2019 | 870 | 225 | 96 % | 25 % | 9 | 654 |
| 5 % | 2023 | 597 | 106 | 97 % | 17 % | 3 | 494 |
| 10 % | 2019 | 468 | 225 | 89 % | 43 % | 25 | 268 |
| 10 % | 2023 | 278 | 106 | 85 % | 32 % | 16 | 188 |
| 15 % | 2019 | 282 | 225 | 77 % | 62 % | 51 | 108 |
| 15 % | 2023 | 152 | 106 | 74 % | 51 % | 28 | 74 |
| 20 % | 2019 | 197 | 225 | 64 % | 73 % | 82 | 54 |
| 20 % | 2023 | 96 | 106 | 60 % | 67 % | 42 | 32 |
| 30 % | 2019 | 108 | 225 | 40 % | 83 % | 135 | 18 |
| 30 % | 2023 | 45 | 106 | 35 % | 82 % | 69 | 8 |

Out of sample: T = 15 % fitted on 2019 pays 74 % of the 2023 events, and 51 % of
its payments are events; T = 20 % fitted on 2023 pays 64 % of the 2019 events,
with 73 % of payments being events. The other loss thresholds (5 % and 25 %) are
in the same range and move the best T from about 10 % to 30 %.

## Reading it

1. **Hotspots almost never miss a burned site** (94 to 99 % at "any hotspot"),
   but pay on four to twenty times as many sites as MCD64A1 says burned. A
   trigger on "any hotspot" is nearly all false payments.
2. **Raising T trades false payments for misses, with no clean point.** Near
   T = 15 to 20 % of the site, about half to two thirds of payments are events,
   and 60 to 75 % of events are paid. That is basis risk a buyer would feel.
3. **The best T moves with the loss definition and the year.** A fixed T fitted
   on one strong year carries over to the other with a similar hit rate, but the
   precision moves by 6 to 10 points.
4. **A footprint is a weaker trigger than a burned-area product** such as
   MCD64A1 itself, which is why parametric wildfire covers that pay on burned
   area use one. The footprint is the quick signal: it exists the day after the
   fire, MCD64A1 months later.

## Limits

- Two years, both with strong fire. Nothing here covers a quiet year or the tail.
- Sumatra and Kalimantan only. Nothing is known for Papua, Java or other
  countries.
- One satellite (S-NPP) and one linking setting (1 km, 5 days). The trigger uses
  the footprint of a whole year, not of one event or one month.
- Block size matters: smaller sites make false payments more likely, larger ones
  less so. Peat, land cover and land use were not used.

## Reproduce

Python was used for the grid and the scoring and is not part of the repository;
the repository's part is `karhutla report --per-feature`:

```sh
karhutla report --input viirs-snpp_2019_Indonesia.csv viirs-snpp_2023_Indonesia.csv \
  --area blocks.geojson --per-feature --out rep/
```

`blocks.geojson` is the FeatureCollection of the 6,000 polygons; the burned
hectares per block come from the MCD64A1 HDF files of the three tiles
(download from NASA LP DAAC with an Earthdata login).
