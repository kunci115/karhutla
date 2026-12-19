# Using karhutla to look at concessions and plantations

For journalists, researchers and anyone who wants the satellite fire record of an
area that a company holds a permit for. karhutla does not ship company boundaries
or owner names. This page says where such boundaries come from, how to load them,
and what the numbers can and cannot support.

## What you get

For any outline: the years in which satellites saw hotspots, the hectares under
hotspots each year, the worst year, the share on peat (with a peat map), and the
days when the satellite had no data. Nothing is uploaded when you use the web
demo.

## Step 1: get an outline

The outline is a GeoJSON or KML file of the area. Where to look, and what we know
about each source (found by reading their pages in December 2026; **check the
licence and the date yourself before you rely on or republish anything**):

| Source | What it holds | What to check |
|---|---|---|
| Global Forest Watch, wood fiber concessions (Indonesia) | Pulpwood plantation permits, boundaries from the Ministry of Environment and Forestry (2021) | Metadata says CC BY; confirm on the dataset page |
| Global Forest Watch, oil palm concessions (Indonesia) | Palm permits from a 2012 Ministry of Forestry release | The page says CC BY but the layer is view-only and the download was withdrawn; the layer is known to be incomplete |
| Trase, Indonesia wood pulp concessions | Pulp concessions with supplier and corporate group names | Maps on the site are CC BY 4.0; for the data files and any commercial use, read their terms or write to them |
| SICAR, Brazil (rural environmental registry) | Property perimeters by state; in at least one state (Pará) the owner name | Terms of use not found by us; the public site is the source |
| The ministry or land agency of the country | The official permit map | Often only on request; ask in writing, keep the reply |
| Nusantara Atlas and Auriga | Many kinds of concession | Not open: their terms give no reuse licence. Ask for written permission |

A permit holder is not always the owner or the operator: subsidiaries, groups and
revoked permits are common. Boundaries are often years old and overlap.

## Step 2: load it

**In the web demo:** choose the File tab and pick the GeoJSON or KML. A file with
many polygons is reported as one area. The page downloads only the hotspot tiles
around it.

**For many concessions at once (command line):**

```sh
karhutla report --input firms/ --area concessions.geojson --per-feature \
  --since 2021 --peat peat.tif --out out/
```

This writes one report per feature and a `summary.csv` with the years with fire,
the mean and worst year, the peat share and, with `--since`, the years with a
hotspot since a cut-off year. See [report.md](report.md) and [data.md](data.md)
for the hotspot files.

## Step 3: read it carefully

- **A hotspot is heat the satellite saw, not burned land.** Hectares under
  hotspots were 2 to 3 times the mapped burned area in Indonesia, about half in
  central Brazil and about the same in Canada and one tile of southern Africa. Do
  not write "hectares burned" from this number. For burned area, add a map of
  burned land (see [burned-maps.md](burned-maps.md)).
- **A hotspot inside a boundary does not say who lit the fire.** Fire spreads in
  from outside, land is used by others, and a boundary can be wrong or old.
  Nothing here is evidence of cause, intent or responsibility.
- **No hotspot is not proof of no fire.** Cloud, smoke, smouldering peat and
  satellite outages hide fires. The report lists the days without data; a year
  with such days reads lower than it was.
- **Small areas are noisy.** In a test on 100 plantation patches (100 to 5,000 ha),
  the two satellites (S-NPP and NOAA-20) disagreed on whether a patch had any
  hotspot for about one patch in ten. For an area that matters, run both:
  [validation-2026.md](validation-2026.md).
- **The boundary is simplified.** The demo's village and district outlines are
  about 50 m approximations. Use the permit's own file for a concession.

## Before you publish

1. Say which satellite, which years and which boundary file, with its source and date.
2. Say that hotspots are not burned area, in the same paragraph as the number.
3. Give the company or permit holder a chance to answer, and say who owns the
   land according to which record.
4. Keep the input files and the report JSON (`karhutla` gives the same bytes for
   the same inputs), so that someone else can reproduce the figure.

This is not legal advice. A claim about a named company is yours; the tool only
counts satellite detections inside a polygon.
