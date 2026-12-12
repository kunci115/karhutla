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

## MCD64A1 and firedpy (reference events)

No account is needed. The University of Maryland server and its public login
(`fire` / `burnt`) are printed in the
[MCD64A1 user guide](https://modis-fire.umd.edu/files/MODIS_C61_BA_User_Guide_1.1.pdf).

```sh
sftp fire@fuoco.geog.umd.edu
# for each tile h28v09 h29v08 h29v09 and each year 2019 2023:
get data/MODIS/C61/MCD64A1/HDF/h29v09/MCD64A1.A2019*.hdf data/mcd64a1/hdf/h29v09/
```

firedpy reads HDF4, which Homebrew GDAL does not include, so it gets its own
conda environment under `data/`:

```sh
micromamba create -p data/firedpy-env -c conda-forge --override-channels \
    python=3.12 gdal libgdal-hdf4 beautifulsoup4 earthaccess geopandas \
    matplotlib netcdf4 numpy pandas paramiko rasterio requests scipy shapely \
    tqdm xarray click pyproj pip 'setuptools>=80'
git clone https://github.com/earthlab/firedpy.git data/third_party/firedpy
git -C data/third_party/firedpy checkout f601f83846632f4b885c7442f472042bf1483ad6
data/firedpy-env/bin/python -m pip install --no-deps ./data/third_party/firedpy
cargo build --release
./scripts/run_calibration.sh
```

`scripts/reference_from_firedpy.py` adds one day to the dates firedpy returns:
version 2.0.0 stores days since 1970-01-01 and subtracts one more when it
prints them.
