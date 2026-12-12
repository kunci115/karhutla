# Data

Nothing here is committed; everything lands in `data/`.

| Data | Script | Licence / terms | Account |
|---|---|---|---|
| FIRMS VIIRS 375 m, S-NPP and NOAA-20, yearly Indonesia files, standard processing | `scripts/fetch.sh` | NASA open data; cite FIRMS | none |
| Sentinel-2 annual burned-area maps, 20 m ([Zenodo 19104282](https://zenodo.org/records/19104282)) | `scripts/fetch.sh` | CC BY 4.0 | none |
| Gaveau et al. 2019 reference points ([Zenodo 4551243](https://zenodo.org/records/4551243)) | `scripts/points_from_gaveau.py` | CC BY 4.0 | none |
| Peat-ML peatland fraction, ~5 arc-minutes ([Zenodo 5794336](https://zenodo.org/records/5794336)) | `scripts/prepare_peat.sh` | CC BY 4.0 | none |
| ESA WorldCover 2020 v100 | `scripts/prepare_landcover.sh` | CC BY 4.0 | none |
| MCD64A1 burned area, for reference events | not scripted yet | NASA open data | Earthdata or Earth Engine |

`prepare_*` scripts need GDAL.

## Reproduce the runs

```sh
./scripts/fetch.sh
./scripts/prepare_peat.sh
./scripts/prepare_landcover.sh kalteng 110.7 -3.6 115.9 0.8
./scripts/prepare_landcover.sh sumsel 102.0 -5.0 106.2 -1.6
# Gaveau points
curl -sSfL -o data/gaveau.zip 'https://zenodo.org/records/4551243/files/Reference_dataset.zip?download=1'
unzip -oq data/gaveau.zip -d data/gaveau/ref
python3 -I scripts/points_from_gaveau.py data/gaveau/ref/Reference_dataset.shp data/gaveau/points.csv

cargo build --release
./scripts/run_validation.sh
```

The study boxes are rectangles around Central Kalimantan and South Sumatra, not
province borders.
