# karhutla: wildfire hazard and loss modelling from satellite hotspots, in Rust

Rino Alfian. Technical note for version 0.7.0, 15 December 2026. Not peer
reviewed. Code and data notes: <https://github.com/kunci115/karhutla> (MIT).

## Summary

karhutla turns NASA FIRMS VIIRS 375 m active-fire detections into fire events,
the hotspot history of any polygon, a weekly hazard forecast per 0.1° cell, a
next-day spread forecast, and catastrophe-model loss curves. It is one Rust
workspace with a command line, an MCP server for AI agents, and a WebAssembly
build that runs in a browser without uploading anything. Results are
deterministic: the same inputs, seed and settings give identical bytes at any
thread count. This note says what each part does, how it was checked on
Indonesian fires (2012 to 2026), and where it fails. The checks are modest. The
main finding for users is a caution: **hotspot footprint area is not burned
area**.

## 1. Motivation

Open fire data are plentiful, and the tools to turn them into numbers a risk
analyst can use are not. Typical needs are the fire history of a concession or
a village, a screening of many polygons, and a loss curve for a portfolio.
Existing workflows are mostly notebooks that depend on GIS stacks and differ
between machines. karhutla aims for a small, reproducible, inspectable tool whose
outputs state their own limits.

## 2. What it does

| Part | Input | Output |
|---|---|---|
| Events | FIRMS CSV | fire events (hotspots linked in space and time), their footprints and polygons |
| Area report | a GeoJSON polygon | hotspots and hectares under hotspots by year, worst years, return periods, days without satellite data, peat share |
| Hazard | hotspot history, optional peat map | weekly probability of a hotspot per 0.1° cell |
| Spread | the day's hotspots | next-day probability per 0.01° cell near fires |
| Loss | events, exposure and vulnerability tables | event loss table, year loss table, OEP/AEP curves, AAL |

Events link detections within 1 km and 5 days by default. A footprint is the
union of 375 m cells of the detections. The report counts years, not fires: a
return period longer than the record is shown as the worst year seen and flagged,
never extrapolated. Data gaps (days on which the input has no row anywhere) are
found from the files and shown per year, so a year with a satellite outage is not
read as a quiet year. Each report names its satellite (S-NPP, NOAA-20 or
NOAA-21); counts from two satellites are never added.

## 3. Checks and what they show

All numbers come from the documents in `docs/`, run on Indonesian data. The test
areas are Central Kalimantan and South Sumatra.

**Footprint against burned area (2019, 2023).** Against Sentinel-2 burned-area
maps the hotspot footprint misses 24 to 31 % of the burned area and is 2.2 to 3.0
times larger. Agreement is higher on peat. The footprint should not be used as
burned area. Against MCD64A1 (500 m, which misses small burns) the footprint at
a 4.6 km block is about the same size as the burned area where a block burned
(median ratio 0.84 to 0.93); the two references disagree.

**Event grouping.** Against firedpy events over MCD64A1, a radius and gap chosen
on 2019 (2 km, 10 days) give F1 0.844 and 0.701 on 2023 in the two areas, against
0.606 and 0.566 for the default (1 km, 5 days). The answer moves with the
reference's own settings, and only 39 to 55 % of hotspots have a reference pixel
nearby; the default stays at 1 km and 5 days.

**Weekly hazard.** Ridge logistic regression on hotspot history and a peat map,
against a per-cell seasonal climatology. Fitted on 2015 to 2018 and tested on
2022 to 2025 it removes 9.5 % of the climatology's Brier score (95 % interval
6.6 to 12.9 %), better in each of the four years. Rain and weather add almost
nothing (about 0.001). A **forward test on 2026**, scored once and not seen
during fitting, up to the day the S-NPP feed ended (2 November), gives 0.186
(0.081 to 0.244) over 43 weeks. In the five weekly forecasts looked at, the top
100 cells held a hotspot in 31 to 98 % of cases.

**Next-day spread.** Skill over a distance-only model is small (0.013 in the test
years, 95 % interval 0.011 to 0.016). It ranks: the top 5 % of candidate cells
hold about 21 % of the cells that burn the next day, four times a random pick.
Only 16 % of new hotspots appear within 3 km of the previous day's fire, and
the model says nothing about the others.

**Loss engine.** Run on invented exposure and damage values to show the engine
works at scale (1.04 million events, 14 seasons) and that two annual-loss models
(`resample` and `parametric`) agree on the mean and differ in the tail. It says
nothing about real losses in Indonesia.

**A parametric-trigger test.** Take "the year's hotspot footprint in a 2,148 ha
block is at least T of the block" as a trigger and MCD64A1 burned area of 10 % of
the block as the loss. With "any hotspot", 98 to 99 % of burned blocks are paid,
and 90 to 95 % of payments are not burned blocks. Raising T trades false
payments for misses: at T = 15 to 20 %, 60 to 77 % of events are paid and 51 to
73 % of payments are events. A T chosen on 2019 carries over to 2023 with a
similar hit rate. This rests on two strong fire years and on a reference that
itself misses small burns; it is a first look, not a price.

## 4. Limits

- Validated mainly in Indonesia. A check in central Brazil (docs/brazil-test.md)
  found the footprint about half of the burned area, not 2 to 3 times larger,
  so the size ratio does not carry over; the ranking of blocks and the shape of
  the trigger trade-off do.
- Hotspots are detections, not fires and not burned area. Clouds, smoke and
  smouldering peat can hide a fire, and a year without detections is not proof of
  no fire.
- Fire events are hotspot groups, not a count of fires.
- The hazard forecast beats climatology but modestly, and is not a warning
  system. Weather inputs were tested only as monthly series.
- The loss results use invented values.
- The S-NPP feed ended on 2 November 2026. NOAA-20 continues as a separate record
  of 9 seasons from 2018, so its return periods rest on less.
- One developer; independent review is welcome.

## 5. Reproducibility

Inputs are hashed and listed in each run's output; no timestamps or absolute
paths are written. Tests (223 at this version) include golden files, and the
binary's results do not depend on the number of threads. Floating-point
functions go through `libm`, not the platform's, so results match across
machines.

## How to cite

See `CITATION.cff` in the repository root.
