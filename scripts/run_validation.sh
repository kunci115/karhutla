#!/bin/sh
# Validate both study boxes for 2019 and 2023. Run from the repository root.
set -eu
K=target/release/karhutla
for year in 2019 2023; do
    for box in kalteng:110.7,-3.6,115.9,0.8 sumsel:102.0,-5.0,106.2,-1.6; do
        name=${box%%:*}
        set -- --input "data/firms/viirs-snpp_${year}_Indonesia.csv" \
            --input "data/firms/viirs-jpss1_${year}_Indonesia.csv" \
            --burned "data/burned/IDN_BurnedAreaAnnual_${year}_TTM.tif" \
            --bbox "${box#*:}" --peat data/peat/peat_indonesia.tif \
            --out "data/out/val_${name}_${year}"
        # The reference points are for 2019 only and are optional.
        [ "$year" = 2019 ] && [ -f data/gaveau/points.csv ] && set -- "$@" --points data/gaveau/points.csv
        "$K" validate "$@"
    done
done
