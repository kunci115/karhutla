# Where to get a burned-area map for `--burned`

`karhutla report --burned YEAR=map.tif` (and the "Have a map of burned land?"
box in the demo) wants a **GeoTIFF in latitude and longitude (EPSG:4326)** with
**1 where the ground burned** and 0 elsewhere. One file per year; several files
for one year (for example its months) are united, each pixel counted once.

The tool counts only the value 1. A map that codes burned ground another way
needs one conversion step first (below). The demo says so when it finds values
above 1 in your place.

## Check a file in one minute

```sh
gdalinfo map.tif | grep -E "Size is|Coordinate System|EPSG|NoData|Type="
```

- `Coordinate System` must say WGS 84 / EPSG:4326. If not:
  `gdalwarp -t_srs EPSG:4326 in.tif out.tif`
- The band must be one band of 8-bit integers (`Type=Byte`) or you convert it
  (see Sentinel-2 below). Colour-palette files are refused with a hint.
- Large national files are slow in a browser. Cut a window around your place:
  `gdal_translate -projwin WEST NORTH EAST SOUTH in.tif place.tif`

GDAL is free: `brew install gdal` (macOS), `apt install gdal-bin` (Debian,
Ubuntu), or conda-forge.

## Three sources

### INPE burned area AQ1km (Brazil, 2012 to 2025)

- Monthly GeoTIFFs, 1 km, already 0 and 1 in 8 bits, EPSG:4326. They work as they
  are. Give the 12 months of a year as `--burned 2019=jan.tif --burned 2019=feb.tif ...`.
- Directory: <https://dataserver-coids.inpe.br/queimadas/queimadas/area_queimada/AQ1km/tif/>
- The directory states no licence. Cite INPE and read their terms before you
  republish anything made from it.

### Sentinel-2 annual burned area for Indonesia (2019 to 2024)

- Zenodo record 19104282, CC BY 4.0, one file per year, 20 m:
  <https://zenodo.org/records/19104282>
- **The pixel value is the number of months in which the pixel was detected as
  burned** (0, 1, 2, ...). Make it a 0/1 map first, otherwise pixels burned in
  two or more months are left out:

  ```sh
  gdal_calc.py -A IDN_BurnedAreaAnnual_2019_TTM.tif --calc="A>0" \
    --type=Byte --NoDataValue=none --outfile=burned_2019.tif
  ```

  The files cover all of Indonesia (256,375 by 95,395 pixels). Cut your place
  out with `gdal_translate -projwin` first, so the conversion takes seconds.
- Checked on a window near Palangka Raya, 2019: the converted map keeps the same
  burned pixel count, and `karhutla report` read it (hotspot footprint 84 ha
  against 38 ha mapped burned in a 5 by 5 km test place, ratio 2.2).

### MODIS MCD64A1 (global, monthly, 500 m)

Not tested end to end here; this follows the product guide. Not usable as downloaded: it comes as HDF tiles in a sinusoidal projection, a
download needs a free NASA Earthdata login, and the value is the day of year of
burning, not 0 and 1. Reproject to EPSG:4326, then turn "a day was recorded"
into 1 (for example `A>0` and `A<367`), and unite the months. Plan an afternoon
the first time.

## What the comparison means

Hotspot footprint and mapped burned area measure different things. In Indonesia
the footprint was about 2 to 3 times the burned area; in central Brazil about
half. A ratio away from 1 is not an error score. See `docs/brazil-test.md` and
the caveats in `docs/report.md`.
