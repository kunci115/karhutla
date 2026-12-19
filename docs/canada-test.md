# A check against Canadian burned-area polygons

Run on 2026-12-19. The third geography after Indonesia and Brazil: how large
is the hotspot footprint next to the burned area that Canada maps itself?

## Data

- Reference: the National Burned Area Composite (NBAC), fire perimeters mapped
  by the Canadian Forest Service from Landsat and Sentinel-2, files
  `NBAC_2021_20260513.zip` and `NBAC_2023_20260513.zip` from the CWFIS
  download folder (Natural Resources Canada). The licence was not confirmed
  from the pages read; the files are not in the repository and only totals are
  published here. Cite the Canadian Forest Service.
- Hotspots: S-NPP standard processing from the FIRMS area API, 1 May to 31
  October of 2021 and 2023, box 141° W to 52° W and 48° N to 66° N
  (467,000 and 1,666,000 rows).
- The perimeters were rasterised to 0.0025° (about 280 m by 140 to 190 m) GeoTIFFs where 1 is burned,
  and read with `karhutla report --burned 2021=… --burned 2023=…`.
- Sites: every 0.1° block (about 6,000 ha at 55° N) that has a hotspot or a
  burned pixel in either year: 16,029 blocks. The other blocks have nothing in
  either measure, so the totals are those of the whole box.

## Result

| Year | Footprint (Mha) | Burned (Mha) | Ratio | Blocks burned | With hotspots | Spearman correlation |
|---|---|---|---|---|---|---|
| 2021 | 3.95 | 3.70 | **1.07** | 3,125 | 6,659 | 0.58 |
| 2023 | 13.34 | 14.29 | **0.93** | 7,539 | 10,107 | 0.86 |
| Both | 17.30 | 17.99 | **0.96** | 10,664 | 16,766 | 0.78 |

Where a block was burned in 10 % or more (5,571 block-years), the median
footprint to burned ratio was 0.99, and only 20 of them had no hotspot.
But 7,176 block-years had a hotspot and no mapped burned pixel.

## How to read it

- Three places, three ratios: Indonesia 2 to 3, central Brazil about 0.5,
  Canada about 1. The footprint is **not** a fixed multiple of burned area, and
  a hectare figure from it should always say which region it is calibrated on.
  This is the answer to bet 2 of the roadmap: the size claim stays regional.
- In Canada large forest fires burn in big blocks and the 375 m footprint
  matches the mapped perimeter closely when a fire is big (2023, a very large
  year). In the small year (2021) the match is looser (correlation 0.58).
- The hotspots without burned area are mostly small or short fires, and also
  hotspots on the edge of a perimeter. Perimeters include unburned islands, so the burned
  hectares here are an upper bound of what truly burned.
- Limits: two years, one satellite, the fire season only; the box leaves out
  fires north of 66° N and south of 48° N; the rasterisation puts a pixel in or
  out by its centre; NBAC may not be independent of satellite hotspots (unverified: mapping
  may use them to find fires). Africa is still open:
  the usual reference (MCD64A1) needs an Earthdata login.
