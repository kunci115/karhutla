#!/bin/sh
# CHIRPS v2.0 monthly rainfall (public domain), cut to Indonesia by the IRI
# Data Library, so only the region is transferred. Needs curl and GDAL. Run
# from the repository root.
set -eu
base='https://iridl.ldeo.columbia.edu/SOURCES/.UCSB/.CHIRPS/.v2p0/.monthly/.global/.precipitation'
box='X/94.5/141.5/RANGEEDGES/Y/-11.5/6.5/RANGEEDGES'
mkdir -p data/rain
year=2005
while [ "$year" -le 2025 ]; do
    month=01
    for name in Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec; do
        out="data/rain/chirps_${year}.${month}.tif"
        month=$(printf '%02d' $((${month#0} + 1)))
        [ -s "$out" ] && continue
        tries=0
        # The library labels columns 0.025 degrees west of the CHIRPS grid and
        # returns one extra column: drop it and set the native cell edges.
        until curl -sSfL --max-time 300 -o "$out.part.nc" \
            "$base/$box/T/(${name}%20${year})/VALUE/data.nc" &&
            gdal_translate -q -srcwin 0 0 940 360 -a_srs EPSG:4326 \
                -a_ullr 94.5 6.5 141.5 -11.5 -a_nodata -9999 -co COMPRESS=DEFLATE \
                "$out.part.nc" "$out.part.tif"; do
            tries=$((tries + 1))
            [ "$tries" -lt 4 ] || exit 1
            sleep 60
        done
        mv "$out.part.tif" "$out"
        rm -f "$out.part.nc"
        sleep 1
    done
    year=$((year + 1))
done
