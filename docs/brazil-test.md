# A check in Brazil: the footprint is not 2 to 3 times burned area everywhere

Run on 2026-12-15. This repeats, in the Cerrado and the Amazon arc of Brazil, the
two questions asked in Indonesia: how large is the hotspot footprint against
mapped burned area, and does a footprint trigger separate burned blocks from
unburned ones?

**Short answer:** the first result did not carry over. In Indonesia the
footprint was 2 to 3 times the burned area (against 20 m Sentinel-2 maps). Here
it was about **half**. The trigger result (a trade between missed events and
false payments) has the same shape, with better precision.

## Data

- Hotspots: FIRMS VIIRS S-NPP standard processing, 2012 to 2025, from the area
  API for the box -62,-18,-44,-3 (parts of Mato Grosso, Tocantins, Goiás, Bahia,
  Maranhão, Pará and Minas Gerais). 12.5 million rows, 1.0 GB.
- Reference: INPE burned area AQ1km, monthly GeoTIFF at 1 km (0.01°), 168 files.
  The directory states no licence; cite INPE.
- Sites: 6,000 random blocks of 5 by 5 reference pixels (0.05°, about 3,000 ha),
  of the 108,000 in the box. A block-year is burned in as many hectares as it has
  burned reference pixels in any month.
- Prediction: `karhutla report --per-feature` over the 6,000 blocks, S-NPP only,
  default filter. 427 seconds, 2.4 GB of memory.

## Footprint against burned area

Across all blocks and all 14 years the footprint was 9.6 million ha and the
burned area 18.8 million ha, a ratio of **0.51**. Where a block had 10 % or more
burned, the median footprint to burned ratio was 0.27 to 0.47 in every year
from 2012 to 2024, and 0.11 in 2025.

| Year | Blocks burned (reference) | Blocks with hotspots | Spearman correlation | Median footprint / burned (10 %+ burned) |
|---|---|---|---|---|
| 2012 | 1671 | 2950 | 0.73 | 0.37 |
| 2013 | 1126 | 2631 | 0.56 | 0.27 |
| 2014 | 1465 | 2892 | 0.63 | 0.34 |
| 2015 | 1737 | 3031 | 0.70 | 0.40 |
| 2016 | 1395 | 2835 | 0.61 | 0.32 |
| 2017 | 1574 | 2874 | 0.70 | 0.44 |
| 2018 | 960 | 2465 | 0.52 | 0.31 |
| 2019 | 1453 | 2833 | 0.67 | 0.42 |
| 2020 | 1496 | 2920 | 0.68 | 0.47 |
| 2021 | 1170 | 2630 | 0.61 | 0.39 |
| 2022 | 1433 | 2818 | 0.64 | 0.41 |
| 2023 | 1485 | 2540 | 0.62 | 0.31 |
| 2024 | 2052 | 2689 | 0.73 | 0.33 |
| 2025 | 1917 | 2065 | 0.70 | 0.11 |

Likely reasons, none tested here: Cerrado and pasture fires are fast grass fires
that can burn between two satellite passes (S-NPP passes once by day); the
reference marks a whole 1 km pixel, which overstates small burns; and the
footprint counts 375 m cells only where a hotspot fell. The 2025 value is a mismatch of the two sources, not a
data hole: S-NPP rows are present every month, but in August and September 2025
the box has 90,869 and 138,522 hotspots against 507,228 and 673,470 in 2024
(2024 was extreme), while INPE maps nearly as many burned blocks in 2025
(1,917) as in 2024 (2,052). Why is not known: a quieter season that INPE
overstates, a change in S-NPP's overpass, or provisional INPE data are all
possible and none was tested. Treat the 2025 numbers as unreliable.

## The trigger test

The trigger is "the year's footprint is at least T of the block", the loss event
"at least 10 % of the block burned". Each cell shows the hit rate (burned blocks
that the trigger paid) and the precision (payments that were burned blocks).

| T | 2018 (quiet) | 2019 | 2020 | 2024 (most burned) |
|---|---|---|---|---|
| any hotspot | 92 % / 23 % | 96 % / 35 % | 97 % / 34 % | 92 % / 53 % |
| 2 % | 84 % / 35 % | 91 % / 49 % | 94 % / 47 % | 82 % / 68 % |
| 5 % | 70 % / 54 % | 82 % / 67 % | 85 % / 63 % | 69 % / 81 % |
| 10 % | 49 % / 72 % | 65 % / 86 % | 70 % / 82 % | 54 % / 92 % |
| 20 % | 19 % / 94 % | 35 % / 98 % | 40 % / 96 % | 35 % / 99 % |

Choosing T = 10 % on 2019 (best F1) and applying it to the other years gives a
hit rate of 27 to 70 % (38 % in 2013, 48 % in 2023, 27 % in 2025) and a precision of
72 to 97 %. The best T differs from year to year (1 % to 10 %), so a trigger fixed
on one year misses more events in a quiet year.

## What this means

- **"2 to 3 times larger" is an Indonesian figure.** It rests on peat fires that
  smoulder for days and on 20 m reference maps. Here, with fast grass fires and a
  1 km reference, the footprint is smaller than the burned area. The reports now
  say so next to the numbers. A user in a new region should check the ratio
  before using the footprint as a size.
- Footprint and burned area still rank blocks alike (Spearman 0.52 to 0.73),
  so for screening the tool does what it says.
- The basis risk of a parametric trigger is large in both countries. Here
  precision is better, the hit rate is not.
- **Limits.** One reference at 1 km (itself a MODIS product), one box, one
  satellite, and the blocks are random draws, not insured sites.
