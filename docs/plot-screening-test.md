# A plot-screening test on public plantation polygons

Run on 2026-12-15. This is the smallest test of one idea from the product
review: use `karhutla report --per-feature` to screen many plots for fire
history, as a supply-chain or certification check might.

## Data

- Plots: *Industrial and Smallholder Oil Palm Plantation Expansion in Indonesia
  from 2001 to 2019* (Zenodo record 6069212, file `Industrial_Oil_Palm.zip`,
  192 MB, CC BY 4.0, md5 checked against the record). Attribution is to the
  authors of that record. The polygons are land-cover patches, not company
  concessions: Indonesian concession boundaries are not openly published
  (RSPO says national rules stop anyone but the government from sharing them).
- Selection: patches whose 2019 class is industrial oil palm and whose area is
  100 to 5,000 ha, 50 drawn at random (fixed seed) in Sumatra and 50 in
  Kalimantan, simplified to about 50 m. 100 plots, 1.5 MB of GeoJSON. The
  script is not in the repository (the project holds no Python).
- Hotspots: S-NPP 2012 to 2025; peat: `peat_indonesia.tif`.

```sh
karhutla report --input firms/ --peat peat.tif --area plots.geojson --per-feature --out out/
```

100 reports in 7 seconds.

## Result

| | Plots of 100 |
|---|---|
| Any hotspot in 2012 to 2025 | 66 |
| Any hotspot in 2021 to 2025 (after the EU cut-off year) | 13 |
| More than half of the plot on peat | 11 |

The median plot has about 1 ha a year under hotspots.

## How to read it

- **The tool does the job it was built for:** a ranked list of plots by fire
  history, with peat share and the days without satellite data, for 100 plots in
  seconds and with no upload.
- **It does not show what a buyer needs.** A hotspot before a patch was
  converted is a fire on forest or scrub, not on a plantation; the 66 % is mostly
  that. The conversion year is in the polygon file, and a screening would have to
  count hotspots only from that year on. This test did not.
- **A hotspot is not deforestation evidence.** The EU rules ask whether forest
  was cleared after 31 December 2020. Hotspots say fire, not land cover.
- **A year without hotspots is not proof of no fire** (clouds, smoke, peat
  smouldering, satellite outages).
- The plots are one random draw from one dataset; no precision or recall was
  measured, because no ground truth was used.

## What would make it useful

Count hotspots only after each plot's conversion year; add a column "years with
fire since the cut-off"; and test it against a list of plots that someone with
local knowledge says burned.
