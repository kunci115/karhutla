#!/bin/sh
# S-NPP VIIRS hotspots for Indonesia from the FIRMS area API, for a period
# that has no yearly country file yet. Needs a free MAP_KEY in the file
# ~/.firms_map_key (https://firms.modaps.eosdis.nasa.gov/api/map_key/).
# The key is read from the file and never printed.
#
#   scripts/fetch_firms_api.sh OUTDIR SOURCE FIRST LAST [SOURCE FIRST LAST]...
#   scripts/fetch_firms_api.sh data/firms-2026 \
#       VIIRS_SNPP_SP 2026-01-01 2026-08-31 VIIRS_SNPP_NRT 2026-09-01 2026-11-02
#
# One file per source, OUTDIR/<SOURCE>_<FIRST>_<LAST>.csv, because the two
# sources do not have the same columns.
#
# SOURCE is VIIRS_SNPP_SP (standard processing) or VIIRS_SNPP_NRT (near real
# time, which NASA later replaces). The box is west,south,east,north around
# Indonesia, so a few rows of neighbouring countries come with it; the hazard
# model ignores cells outside its own domain. Requests are 5 days each.
set -eu
KEYFILE="${FIRMS_KEY_FILE:-$HOME/.firms_map_key}"
[ -s "$KEYFILE" ] || { echo "no key file $KEYFILE" >&2; exit 2; }
KEY=$(tr -d ' \n\r' < "$KEYFILE")
API=https://firms.modaps.eosdis.nasa.gov/api/area/csv
# FIRMS_BOX overrides the box (west,south,east,north), for another country.
BOX="${FIRMS_BOX:-94,-11.5,141.5,6.5}"
outdir="$1"; shift
mkdir -p "$outdir"

epoch() { date -u -j -f %Y-%m-%d "$1" +%s 2>/dev/null || date -u -d "$1" +%s; }
iso() { date -u -r "$1" +%Y-%m-%d 2>/dev/null || date -u -d "@$1" +%Y-%m-%d; }

while [ $# -ge 3 ]; do
    source=$1; first=$2; last=$3; shift 3
    out="$outdir/${source}_${first}_${last}.csv"
    : > "$out.part"
    header=""
    t=$(epoch "$first"); end=$(epoch "$last")
    while [ "$t" -le "$end" ]; do
        days=$(( (end - t) / 86400 + 1 )); [ "$days" -gt 5 ] && days=5
        day=$(iso "$t")
        body=""; try=0
        while [ -z "$body" ]; do
            body=$(curl -sf --max-time 180 "$API/$KEY/$source/$BOX/$days/$day" || true)
            [ -n "$body" ] && break
            try=$((try + 1))
            [ "$try" -ge 12 ] && { echo "request failed for $source $day" >&2; exit 1; }
            sleep 20
        done
        case "$body" in
            latitude,*) ;;
            *) echo "unexpected answer for $source $day: $(echo "$body" | head -c 120 | sed "s/$KEY/<key>/g")" >&2; exit 1 ;;
        esac
        if [ -z "$header" ]; then header=$(echo "$body" | head -1); echo "$header" > "$out.part"; fi
        [ "$(echo "$body" | head -1)" = "$header" ] || { echo "columns changed at $day" >&2; exit 1; }
        echo "$body" | tail -n +2 >> "$out.part"
        t=$(( t + days * 86400 ))
        # The API allows 5000 transactions in 10 minutes; one request costs several.
        sleep 1
    done
    mv "$out.part" "$out"
    echo "$(( $(wc -l < "$out") - 1 )) rows written to $out"
done
