#!/bin/sh
# S-NPP VIIRS hotspots for Indonesia, every complete year, for the hazard
# backtest. About 250 MB. Run from the repository root.
set -eu
FIRMS=https://firms.modaps.eosdis.nasa.gov/data/country
mkdir -p data/firms
year=2012
while [ "$year" -le 2025 ]; do
    f="viirs-snpp_${year}_Indonesia.csv"
    if [ ! -s "data/firms/$f" ]; then
        curl -sSfL -o "data/firms/$f.part" "$FIRMS/viirs-snpp/$year/$f"
        mv "data/firms/$f.part" "data/firms/$f"
    fi
    year=$((year + 1))
done
