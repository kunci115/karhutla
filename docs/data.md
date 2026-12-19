# Data

Nothing here is committed; everything lands in `data/`.

| Data | Script | Licence / terms | Account |
|---|---|---|---|
| FIRMS VIIRS 375 m, S-NPP and NOAA-20, yearly Indonesia files, standard processing | `scripts/fetch.sh` | NASA open data; cite FIRMS | none |
| Sentinel-2 annual burned-area maps, 20 m ([Zenodo 19104282](https://zenodo.org/records/19104282)) | `scripts/fetch.sh` | CC BY 4.0 | none |
| Gaveau et al. 2019 reference points ([Zenodo 4551243](https://zenodo.org/records/4551243)) | manual download | CC BY 4.0 | none |
| Peat-ML peatland fraction, ~5 arc-minutes ([Zenodo 5794336](https://zenodo.org/records/5794336)) | `scripts/prepare_peat.sh` | CC BY 4.0 | none |
| ESA WorldCover 2020 v100 | `scripts/prepare_landcover.sh` | CC BY 4.0 | none |
| FIRMS VIIRS 375 m, S-NPP, every year 2012–2025 (hazard model) | `scripts/fetch_history.sh` | NASA open data; cite FIRMS | none |
| FIRMS VIIRS 375 m, S-NPP, the current year from the area API (standard processing, then near real time) | `scripts/fetch_firms_api.sh` | NASA open data; cite FIRMS | free MAP_KEY in `~/.firms_map_key` |
| CHIRPS v2.0 monthly rainfall, subset by the [IRI Data Library](https://iridl.ldeo.columbia.edu) | `scripts/fetch_rain.sh` | public domain | none |
| ERA5 from [ARCO-ERA5](https://github.com/google-research/arco-era5), for vapour pressure deficit and wind | `scripts/fetch_weather.sh` | Copernicus licence; credit ECMWF/Copernicus | none |
| Daily ERA5 wind, July to November, from [ARCO-ERA5](https://github.com/google-research/arco-era5) (spread model) | `scripts/fetch_wind.sh` | Copernicus licence; credit ECMWF/Copernicus | none |
| MCD64A1 burned area, for reference events | see below | NASA open data | none |
| Oil-palm plantation patches, Indonesia 2001–2019 ([Zenodo 6069212](https://zenodo.org/records/6069212), `Industrial_Oil_Palm.zip`, 192 MB) | manual download | CC BY 4.0 | none |
| FIRMS VIIRS 375 m, S-NPP, Brazil box -62,-18,-44,-3 (Cerrado and the Amazon arc), 2012–2025 | `FIRMS_BOX=-62,-18,-44,-3 scripts/fetch_firms_api.sh data/firms-brazil ...` | NASA open data; cite FIRMS | free MAP_KEY in `~/.firms_map_key` |
| INPE burned area AQ1km, monthly GeoTIFF, 1 km, Brazil, 2012–2025 (168 files, 135 MB) from `dataserver-coids.inpe.br/queimadas/queimadas/area_queimada/AQ1km/tif/` | plain `curl` | INPE open data; the directory states no licence, so check INPE's terms and cite INPE | none |

`prepare_*`, `fetch_rain.sh`, `fetch_weather.sh` and `fetch_wind.sh` need GDAL.

The wind script also downloads about 8 GB. The weather script downloads about 8 GB, because each value read transfers a
whole global field, and keeps about 200 MB. Commands for the hazard runs are in
[validation-v0.2.md](validation-v0.2.md).

## Reproduce the runs

```sh
./scripts/fetch.sh
./scripts/prepare_peat.sh
./scripts/prepare_landcover.sh kalteng 110.7 -3.6 115.9 0.8
./scripts/prepare_landcover.sh sumsel 102.0 -5.0 106.2 -1.6
cargo build --release
./scripts/run_validation.sh
```

The optional points comparison needs `data/gaveau/points.csv` (`lat,lon,burned`),
made from the Gaveau shapefile with any GIS tool.

The study boxes are rectangles around Central Kalimantan and South Sumatra, not
province borders.

## MCD64A1 and firedpy (reference events)

No account is needed. The University of Maryland server and its public login
(`fire` / `burnt`) are printed in the
[MCD64A1 user guide](https://modis-fire.umd.edu/files/MODIS_C61_BA_User_Guide_1.1.pdf).
Reference events come from
[firedpy](https://github.com/earthlab/firedpy) (commit
`f601f83846632f4b885c7442f472042bf1483ad6`) over tiles h28v09, h29v08 and
h29v09. Write them as `lat,lon,date,event_id`, one row per burned pixel, and
pass the file to `karhutla calibrate`.

The helper scripts that drive firedpy are not part of this repository. Note that
firedpy 2.0.0 prints dates one day early: it stores days since 1970-01-01 and
subtracts one more.

## Place outlines for the demo

The demo finds a place by name without a search service: the names and outlines
are static files next to the hotspot tiles (branch `data`, folder `places/`).

| Country | Levels | Places | Source | Licence |
|---|---|---|---|---|
| Indonesia | regency or city, district, village | 89,503 | Badan Pusat Statistik (BPS), COD-AB Indonesia version 01 (2020), through OCHA ROAP on HDX | CC BY-IGO |
| Brazil | municipality | 5,570 | IBGE and OCHA ROLAC, through geoBoundaries (gbOpen ADM2, 2020) | CC BY 3.0 IGO |

Layout, schema `karhutla.places/1`:

- `places/<cc>/index.json`: source, licence, number of places and the field order.
- `places/<cc>/names.json.gz`: one row per place, `[name, parent, level, group, id, west, south, east, north]`.
- `places/<cc>/geom/<group>.json.gz`: a GeoJSON FeatureCollection of the places of one group (a regency
  in Indonesia, a 2° square in Brazil), each a MultiPolygon with `id`, `name`, `parent`, `level`.

The outlines were simplified with a tolerance of 0.0005° (about 50 m), each place on its own, so
neighbours can overlap or leave a gap of that size, and positions are rounded to 5 decimals. They are
for picking a place, not for a legal boundary. The cutting script used GDAL and is not in the
repository (the project holds no Python). A place of another country still works from a file
(GeoJSON or KML), a point or a box.

Hotspot tiles of Brazil (`bra/`, S-NPP 2012 to 2025, box of the Brazil test) are read when the
Indonesian tiles hold nothing around the place. Other countries need the person's own FIRMS files.

