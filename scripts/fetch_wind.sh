#!/bin/sh
# Daily 10 m wind over Indonesia at 05 UTC (noon WIB), 1 July to 30 November,
# from the public ARCO-ERA5 bucket, no account. u is eastward and v northward,
# in m/s. Needs GDAL. About 8 GB is transferred for 2015-2025, because every
# read is a whole global field. Run from the repository root. Optional: first
# and last year.
set -eu
B=https://storage.googleapis.com/gcp-public-data-arco-era5/ar/full_37-1h-0p25deg-chunk-1.zarr-v3
out=data/wind
mkdir -p "$out"

days_since_1900() {
    # Julian day number of a date, minus that of 1900-01-01.
    a=$(((14 - $2) / 12)) y=$(($1 + 4800 - a)) m=$(($2 + 12 * a - 3))
    echo $(($3 + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045 - 2415021))
}

# One variable at one time, cut to 94.5-141.5 E, 11.5 S - 6.5 N.
slice() { # name hour_index output
    [ -s "$3" ] && return 0
    tries=0
    until gdal_translate -q --config GDAL_DISABLE_READDIR_ON_OPEN EMPTY_DIR \
        -srcwin 378 334 189 73 -a_srs EPSG:4326 -a_ullr 94.375 6.625 141.625 -11.625 \
        -co COMPRESS=DEFLATE "ZARR:\"/vsicurl/$B\":/$1:$2" "$3.part.tif"; do
        tries=$((tries + 1))
        [ "$tries" -lt 5 ] || return 1
        sleep $((tries * 10))
    done
    mv "$3.part.tif" "$3"
}

if [ "${1:-}" = --day ]; then
    year=$2 month=$3 day=$4
    hour=$(($(days_since_1900 "$year" "${month#0}" "${day#0}") * 24 + 5))
    stamp="$year.$month.$day"
    slice 10m_u_component_of_wind "$hour" "$out/u_$stamp.tif"
    slice 10m_v_component_of_wind "$hour" "$out/v_$stamp.tif"
    exit 0
fi

first=${1:-2015} last=${2:-2025}
year=$first
while [ "$year" -le "$last" ]; do
    for month in 07 08 09 10 11; do
        case $month in 09 | 11) length=30 ;; *) length=31 ;; esac
        day=1
        while [ "$day" -le "$length" ]; do
            printf '%s %s %02d\n' "$year" "$month" "$day"
            day=$((day + 1))
        done
    done
    year=$((year + 1))
done | xargs -P 8 -n 3 "$0" --day
