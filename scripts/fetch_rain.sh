#!/bin/sh
# CHIRPS v3.0 monthly rainfall (public domain), cut to Indonesia. Needs GDAL.
# Only the needed strips of each global file are transferred. Run from the
# repository root.
set -eu
base=https://data.chc.ucsb.edu/products/CHIRPS/v3.0/monthly/global/tifs
mkdir -p data/rain
year=2005
while [ "$year" -le 2025 ]; do
    for month in 01 02 03 04 05 06 07 08 09 10 11 12; do
        out="data/rain/chirps_${year}.${month}.tif"
        [ -s "$out" ] && continue
        tries=0
        until gdal_translate -q -projwin 94.5 6.5 141.5 -11.5 -co COMPRESS=DEFLATE \
            --config GDAL_DISABLE_READDIR_ON_OPEN EMPTY_DIR \
            --config CPL_VSIL_CURL_CHUNK_SIZE 2097152 \
            "/vsicurl/$base/chirps-v3.0.${year}.${month}.tif" "$out.part.tif"; do
            tries=$((tries + 1))
            [ "$tries" -lt 4 ] || exit 1
            sleep 60
        done
        mv "$out.part.tif" "$out"
        sleep 1
    done
    year=$((year + 1))
done
