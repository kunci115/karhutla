use karhutla_core::{Confidence, DayNight, Detection, Satellite, UtcMinutes};
use karhutla_hazard::SplitMix64;
use karhutla_spread::*;

fn day(date: &str) -> i64 {
    UtcMinutes::parse(date, "0000").unwrap().day()
}

/// A detection in the cell `(y, x)` of 0.01 degrees, on the early-afternoon
/// pass of local day `d`.
fn at(d: i64, y: i32, x: i32) -> Detection {
    Detection {
        lat: (f64::from(y) + 0.5) / 100.0,
        lon: (f64::from(x) + 0.5) / 100.0,
        scan_km: 0.4,
        track_km: 0.4,
        time: UtcMinutes(d * 1440 + 6 * 60),
        satellite: Satellite::SNpp,
        confidence: Confidence::Nominal,
        frp_mw: 2.0,
        day_night: DayNight::Day,
        kind: Some(0),
    }
}

/// Peat nowhere, and a wind that blows east on even days and west on odd ones.
struct Calm;
impl Environment for Calm {
    fn peat(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn wind(&self, d: i64, _: f64, _: f64) -> Option<(f64, f64)> {
        Some((if d % 2 == 0 { 3.0 } else { -3.0 }, 0.0))
    }
}

fn value(c: &Candidate, row: &[f64], name: &str) -> f64 {
    let _ = c;
    row[FEATURES.iter().position(|f| *f == name).unwrap()]
}

#[test]
fn days_are_local_to_western_indonesia() {
    let mut d = at(0, 0, 0);
    d.time = UtcMinutes::parse("2019-08-01", "1830").unwrap();
    assert_eq!(local_day(d.time), day("2019-08-02"));
    d.time = UtcMinutes::parse("2019-08-01", "0630").unwrap();
    assert_eq!(local_day(d.time), day("2019-08-01"));
}

#[test]
fn candidates_are_unburnt_cells_within_three_kilometres() {
    let d = day("2019-08-10");
    let fires = Fires::build(&[at(d, -200, 11000)]);
    let c = fires.candidates(d);
    // 5 by 5 cells less the centre and the four corners.
    assert_eq!(c.len(), 20);
    assert!(c.iter().all(|c| c.distance_km <= 3.0 && c.sources == 1));
    assert!(!c.iter().any(|c| (c.y, c.x) == (-200, 11000)));
}

#[test]
fn a_cell_that_burned_in_the_last_five_days_is_not_a_candidate() {
    let d = day("2019-08-10");
    let recent = Fires::build(&[at(d, -200, 11000), at(d - 4, -200, 11001)]);
    assert!(!recent
        .candidates(d)
        .iter()
        .any(|c| (c.y, c.x) == (-200, 11001)));
    let old = Fires::build(&[at(d, -200, 11000), at(d - 5, -200, 11001)]);
    assert!(old
        .candidates(d)
        .iter()
        .any(|c| (c.y, c.x) == (-200, 11001)));
}

#[test]
fn the_outcome_is_a_hotspot_on_the_next_day() {
    let d = day("2019-08-10");
    let fires = Fires::build(&[
        at(d, -200, 11000),
        at(d + 1, -200, 11001),
        at(d + 2, -200, 10999),
    ]);
    let rows = fires.rows(d, &Calm).unwrap();
    let hits: Vec<i32> = rows
        .iter()
        .filter(|r| r.burned)
        .map(|r| r.candidate.x)
        .collect();
    assert_eq!(hits, [11001]);
}

#[test]
fn features_do_not_see_tomorrow_and_history_stops_at_the_year_before() {
    let d = day("2019-08-10");
    let past = vec![at(d, -200, 11000), at(day("2017-09-01"), -200, 11001)];
    let mut more = past.clone();
    more.push(at(d + 1, -200, 11001));
    more.push(at(day("2019-03-01"), -200, 11001));
    more.push(at(day("2020-03-01"), -200, 11001));
    let features = |v: &[Detection]| {
        let rows = Fires::build(v).rows(d, &Calm).unwrap();
        rows.iter().map(|r| r.x.to_vec()).collect::<Vec<_>>()
    };
    assert_eq!(features(&past), features(&more));
    let rows = Fires::build(&past).rows(d, &Calm).unwrap();
    let east = rows
        .iter()
        .find(|r| r.candidate.x == 11001 && r.candidate.y == -200)
        .unwrap();
    assert!(value(&east.candidate, &east.x, "history_cell") > 0.0);
}

#[test]
fn downwind_is_positive_and_upwind_negative() {
    let d = day("2019-08-10"); // an even or odd day decides the direction
    let fires = Fires::build(&[at(d, -200, 11000)]);
    let rows = fires.rows(d, &Calm).unwrap();
    let toward = if d % 2 == 0 { 1.0 } else { -1.0 };
    for (x, expected) in [(11002, toward), (10998, -toward)] {
        let r = rows
            .iter()
            .find(|r| r.candidate.y == -200 && r.candidate.x == x)
            .unwrap();
        assert!((value(&r.candidate, &r.x, "downwind") - expected).abs() < 1e-9);
    }
}

#[test]
fn days_without_the_satellite_are_not_used() {
    let d = day("2019-08-10");
    let mut fires = Fires::build(&[at(d - 30, -200, 11000), at(d + 30, -200, 11000)]);
    let mut seen: Vec<i64> = (d - 30..=d + 30).collect();
    fires.set_observed(seen.clone());
    assert!(fires.usable(d));
    seen.retain(|&v| !(d + 1..d + 7).contains(&v));
    fires.set_observed(seen);
    assert!(!fires.usable(d), "tomorrow was not observed");
    assert!(
        !fires.usable(d + 8),
        "part of the last five days was not observed"
    );
    assert!(fires.usable(d + 11));
}

/// Each season, fires start at random and move one cell downwind most days.
fn drifting(years: std::ops::RangeInclusive<i32>) -> Vec<Detection> {
    let mut rng = SplitMix64(5);
    let mut out = Vec::new();
    for year in years {
        let first = day(&format!("{year}-07-01"));
        for d in day(&format!("{year}-01-01"))..=day(&format!("{year}-12-31")) {
            out.push(at(d, 0, 9000)); // the satellite looked
            if d < first - 1 || d > first + 160 {
                continue;
            }
            for k in 0..6 {
                if rng.next_f64() < 0.5 {
                    let y = -200 - 20 * k;
                    let x = 11000 + (rng.next_u64() % 40) as i32 * 10;
                    out.push(at(d, y, x));
                    if rng.next_f64() < 0.7 {
                        let east = if d % 2 == 0 { 1 } else { -1 };
                        out.push(at(d + 1, y, x + east));
                    }
                }
            }
        }
    }
    out
}

fn splits() -> Splits {
    Splits {
        fit: 2015..=2016,
        validation: 2017..=2017,
        test: 2018..=2019,
    }
}

#[test]
fn backtest_learns_that_fire_moves_downwind() {
    let fires = Fires::build(&drifting(2012..=2019));
    let r = backtest(&fires, &Calm, &splits(), 1).unwrap();
    let names: Vec<&str> = r.levels.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["distance", "nearby", "history", "peat", "wind"]);
    assert_eq!(r.levels[0].skill, 0.0);
    assert!(r.levels[4].skill > 0.2, "{:?}", r.levels[4]);
    assert!(r.levels[4].skill > r.levels[3].skill + 0.1);
    assert!(r.levels[4].captured > r.levels[0].captured);
    assert!(r.reach > 0.0 && r.reach <= 1.0);
    // Sampling the quiet rows for fitting is corrected for.
    let (mean, seen) = r.mean_forecast_and_rate;
    assert!((mean / seen - 1.0).abs() < 0.1, "{mean} {seen}");
    let again = backtest(&fires, &Calm, &splits(), 1).unwrap();
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        serde_json::to_string(&again).unwrap()
    );
}

#[test]
fn forecast_applies_the_report_and_refuses_the_years_it_learned_from() {
    let fires = Fires::build(&drifting(2012..=2019));
    let r = backtest(&fires, &Calm, &splits(), 1).unwrap();
    let d = day("2019-08-10");
    let p = forecast(&fires, &Calm, &r, d).unwrap();
    assert_eq!(p.len(), fires.candidates(d).len());
    assert!(p.iter().all(|(_, v)| *v > 0.0 && *v < 1.0));
    let e = forecast(&fires, &Calm, &r, day("2017-08-10"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("2018"), "{e}");
    let e = forecast(&fires, &Calm, &r, day("2020-02-01"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("data"), "{e}");
}

#[test]
fn backtest_refuses_data_that_stops_before_the_season_ends() {
    let d: Vec<Detection> = drifting(2012..=2019)
        .into_iter()
        .filter(|v| v.time.day() < day("2019-08-01"))
        .collect();
    let e = backtest(&Fires::build(&d), &Calm, &splits(), 1)
        .unwrap_err()
        .to_string();
    assert!(e.contains("without data"), "{e}");
}

#[test]
fn a_single_day_without_any_detection_is_missing_not_quiet() {
    let d = day("2019-08-10");
    let mut fires = Fires::build(&[at(d, -200, 11000)]);
    let mut seen: Vec<i64> = (d - 30..=d + 30).collect();
    seen.retain(|&v| v != d + 1);
    fires.set_observed(seen);
    assert!(!fires.usable(d), "tomorrow was not observed");
    assert!(
        !fires.usable(d + 3),
        "one of the five days was not observed"
    );
    assert!(fires.usable(d + 6));
}

#[test]
fn forecast_refuses_a_day_whose_data_stops_before_midnight() {
    let all = drifting(2012..=2019);
    let r = backtest(&Fires::build(&all), &Calm, &splits(), 1).unwrap();
    let d = day("2019-08-10");
    // Everything up to the early afternoon of the forecast day, and no later.
    let cut: Vec<Detection> = all
        .into_iter()
        .filter(|v| v.time.0 <= d * 1440 + 6 * 60)
        .collect();
    let e = forecast(&Fires::build(&cut), &Calm, &r, d)
        .unwrap_err()
        .to_string();
    assert!(e.contains("midnight"), "{e}");
}

#[test]
fn forecast_refuses_history_that_differs_from_the_backtest() {
    let all = drifting(2012..=2019);
    let r = backtest(&Fires::build(&all), &Calm, &splits(), 1).unwrap();
    // Most of one past year's fires are missing, though no day is empty.
    let cut: Vec<Detection> = all
        .into_iter()
        .filter(|v| {
            v.lat > 0.0 || v.time.day() < day("2013-01-01") || v.time.day() >= day("2014-01-01")
        })
        .collect();
    let e = forecast(&Fires::build(&cut), &Calm, &r, day("2019-08-10"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("2013"), "{e}");
}
