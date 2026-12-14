#!/bin/sh
# Monthly vapour pressure deficit (kPa) and 10 m wind speed (m/s) over
# Indonesia from ERA5, public ARCO-ERA5 bucket, no account. Each month is the
# mean of 05 UTC (noon WIB) on days 1, 8, 15 and 22. Needs GDAL.
# Run from the repository root. Optional: first and last year.
set -eu
B=https://storage.googleapis.com/gcp-public-data-arco-era5/ar/full_37-1h-0p25deg-chunk-1.zarr-v3
raw=data/weather/raw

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
        "ZARR:\"/vsicurl/$B\":/$1:$2" "$3.part.tif"; do
        tries=$((tries + 1))
        [ "$tries" -lt 5 ] || return 1
        sleep $((tries * 10))
    done
    mv "$3.part.tif" "$3"
}

if [ "${1:-}" = --day ]; then
    year=$2 month=$3 day=$4
    hour=$(($(days_since_1900 "$year" "${month#0}" "$day") * 24 + 5))
    stamp="$year.$month.$day"
    slice 2m_temperature "$hour" "$raw/t_$stamp.tif"
    slice 2m_dewpoint_temperature "$hour" "$raw/d_$stamp.tif"
    slice 10m_u_component_of_wind "$hour" "$raw/u_$stamp.tif"
    slice 10m_v_component_of_wind "$hour" "$raw/v_$stamp.tif"
    exit 0
fi

first=${1:-2009} last=${2:-2025}
mkdir -p "$raw" data/weather/vpd data/weather/wind
months="01 02 03 04 05 06 07 08 09 10 11 12"
year=$first
while [ "$year" -le "$last" ]; do
    for month in $months; do
        [ -s "data/weather/wind/wind_$year.$month.tif" ] && continue
        for day in 1 8 15 22; do echo "$year $month $day"; done
    done
    year=$((year + 1))
done | xargs -P 8 -n 3 "$0" --day

# Saturation vapour pressure (kPa) of a temperature in kelvin, for gdal_calc.
es() { echo "0.6108*exp(17.27*($1-273.15)/($1-35.85))"; }
year=$first
while [ "$year" -le "$last" ]; do
    for month in $months; do
        vpd="data/weather/vpd/vpd_$year.$month.tif"
        wind="data/weather/wind/wind_$year.$month.tif"
        [ -s "$wind" ] && continue
        p="$year.$month"
        gdal_calc.py --overwrite --quiet --type=Float32 --co=COMPRESS=DEFLATE \
            -A "$raw/t_$p.1.tif" -B "$raw/t_$p.8.tif" -C "$raw/t_$p.15.tif" -D "$raw/t_$p.22.tif" \
            -E "$raw/d_$p.1.tif" -F "$raw/d_$p.8.tif" -G "$raw/d_$p.15.tif" -H "$raw/d_$p.22.tif" \
            --calc="maximum(($(es A)+$(es B)+$(es C)+$(es D)-$(es E)-$(es F)-$(es G)-$(es H))/4,0)" \
            --outfile="$vpd"
        gdal_calc.py --overwrite --quiet --type=Float32 --co=COMPRESS=DEFLATE \
            -A "$raw/u_$p.1.tif" -B "$raw/u_$p.8.tif" -C "$raw/u_$p.15.tif" -D "$raw/u_$p.22.tif" \
            -E "$raw/v_$p.1.tif" -F "$raw/v_$p.8.tif" -G "$raw/v_$p.15.tif" -H "$raw/v_$p.22.tif" \
            --calc="(hypot(A,E)+hypot(B,F)+hypot(C,G)+hypot(D,H))/4" \
            --outfile="$wind.part.tif"
        mv "$wind.part.tif" "$wind"
    done
    year=$((year + 1))
done
