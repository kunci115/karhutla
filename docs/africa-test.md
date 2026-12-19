# A check against MODIS burned area in southern Africa

Run on 2026-12-19. The fourth geography: central-southern African savanna, one
year, one MODIS tile. How large is the hotspot footprint next to the burned
area of the MCD64A1 product?

## Data

- Reference: MCD64A1 version 6.1 (MODIS Terra and Aqua burned area, monthly,
  500 m), tile h20v09, the 12 months of 2023, from NASA LP DAAC (needs a free
  Earthdata login). The tile covers 20° E to 30.6° E and 0° to 10° S: the south
  of the Democratic Republic of the Congo, the north of Zambia and the east
  edge of Angola. Cite the product, not this repository: the files are not
  redistributed here.
- The "Burn Date" layer of each month (1 to 366 is a burned day) was made a 0/1
  mask, the 12 masks were united (a pixel burned in any month counts once) and
  the result was resampled to EPSG:4326 at 0.0045° (about 500 m) with nearest
  neighbour. The pixels marked 1 total 21.7 million ha.
- Hotspots: S-NPP standard processing from the FIRMS area API, the whole of
  2023, the same box (1,133,000 rows).
- Sites: every 0.09° block (about 10 km square, 10,000 ha) that has a hotspot or
  a burned pixel: 10,743 blocks. The other blocks have nothing in either
  measure, so the totals are those of the whole tile.
- Read with `karhutla report --per-feature --burned 2023=…`.

## Result

| | |
|---|---|
| Footprint | 19.08 million ha |
| Burned (MCD64A1) | 21.67 million ha |
| Ratio, all blocks | **0.88** |
| Median ratio where a block was burned 10 % or more (5,106 blocks) | **0.65** |
| Rank correlation of footprint and burned, per block | 0.62 |
| Blocks with burned pixels / with hotspots / with both | 7,634 / 10,694 / 7,606 |
| Blocks burned 10 % or more with no hotspot | 0 |
| Blocks with a hotspot and no burned pixel | 3,088 |

## How to read it

- Four places, four ratios: Indonesia 2 to 3, central Brazil about 0.5, Canada
  about 1, this tile about 0.9 (about 0.65 in a typical burned block). The
  footprint is not a fixed multiple of the burned area; say which region a
  hectare figure was calibrated on.
- Savanna fires move fast and leave a large scar for few hotspot passes, so the
  footprint is a little smaller than the scar; 3,088 blocks had hotspots and no
  MODIS scar (small fires, agricultural burning, fires below the 500 m product's reach).
- Limits: one tile and one year; MCD64A1 is built from MODIS active fires and
  surface reflectance, so it is not independent of satellite hotspots, and it
  misses small fires; the reference was resampled by nearest neighbour; the
  tile does not represent all of Africa (the Sahel and the Horn have other
  fire types).

An early run of the block selection counted some burned hectares twice
(its two grids of blocks were shifted against each other); the totals above
come from the corrected run, whose burned total matches the mask (21.7 million
ha). The same check on the Canada run gave 3.71 and 14.33 million ha from the
raster against 3.70 and 14.29 in the report.
