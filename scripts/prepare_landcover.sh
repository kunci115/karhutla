#!/bin/sh
# ESA WorldCover 2020 v100 (CC BY 4.0) over one study box, mode-resampled to
# 0.0025 degrees. Needs GDAL. Usage: prepare_landcover.sh name west south east north
set -eu
name=$1 west=$2 south=$3 east=$4 north=$5
mkdir -p data/landcover
base=https://esa-worldcover.s3.eu-central-1.amazonaws.com/v100/2020/map
# 3-degree tiles named by their south-west corner.
tiles=$(python3 -I -c '
import math, sys
w, s, e, n = map(float, sys.argv[1:])
for lat in range(math.floor(s / 3) * 3, math.ceil(n / 3) * 3, 3):
    for lon in range(math.floor(w / 3) * 3, math.ceil(e / 3) * 3, 3):
        ns, ew = "S" if lat < 0 else "N", "W" if lon < 0 else "E"
        print(f"{ns}{abs(lat):02}{ew}{abs(lon):03}")
' "$west" "$south" "$east" "$north")
sources=""
for t in $tiles; do
    url="$base/ESA_WorldCover_10m_2020_v100_${t}_Map.tif"
    if curl -sfI "$url" >/dev/null; then sources="$sources /vsicurl/$url"; fi
done
out="data/landcover/$name.tif"
# shellcheck disable=SC2086
gdalwarp -q -overwrite -te "$west" "$south" "$east" "$north" -tr 0.0025 0.0025 \
    -r mode -ovr NONE -co COMPRESS=LZW $sources "$out.palette.tif"
# The reader cannot decode colour palettes; class codes are unchanged.
gdal_calc.py --overwrite --quiet -A "$out.palette.tif" --calc=A --type=Byte \
    --NoDataValue=0 --co=COMPRESS=LZW --outfile="$out"
rm "$out.palette.tif"
