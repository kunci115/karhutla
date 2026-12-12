#!/bin/sh
# Peat-ML (CC BY 4.0, Zenodo 5794336) to a 0/1 GeoTIFF over Indonesia:
# 1 where peatland covers at least 50 % of the ~5 arc-minute cell. Needs GDAL.
set -eu
mkdir -p data/peat
[ -s data/peat/peatml.nc ] || curl -sSfL -o data/peat/peatml.nc \
    'https://zenodo.org/records/5794336/files/Peat-ML_global_peatland_extent.nc?download=1'
gdal_calc.py --overwrite --quiet -A data/peat/peatml.nc --calc='where(A>=50,1,0)' \
    --type=Byte --NoDataValue=none --outfile=data/peat/peat_global.tif
gdal_translate -q -a_srs EPSG:4326 -projwin 94 7 142 -12 -co COMPRESS=LZW \
    data/peat/peat_global.tif data/peat/peat_indonesia.tif
rm data/peat/peat_global.tif
