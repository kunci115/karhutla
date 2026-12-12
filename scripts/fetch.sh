#!/bin/sh
# Download the open inputs that need no account. Run from the repository root.
set -eu
FIRMS=https://firms.modaps.eosdis.nasa.gov/data/country
ZENODO=https://zenodo.org/records
mkdir -p data/firms data/burned data/gaveau
for year in 2019 2023; do
    for sensor in viirs-snpp viirs-jpss1; do
        f="${sensor}_${year}_Indonesia.csv"
        [ -s "data/firms/$f" ] || curl -sSfL -o "data/firms/$f" "$FIRMS/$sensor/$year/$f"
    done
    tif="data/burned/IDN_BurnedAreaAnnual_${year}_TTM.tif"
    if [ ! -s "$tif" ]; then
        zip="data/burned/$year.zip"
        curl -sSfL -o "$zip" "$ZENODO/19104282/files/IDN_BurnedAreaAnnual_${year}_TTM.zip?download=1"
        unzip -oq "$zip" '*.tif' -d data/burned
        rm "$zip"
    fi
done
