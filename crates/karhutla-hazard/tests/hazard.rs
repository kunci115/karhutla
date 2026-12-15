use karhutla_core::{Confidence, DayNight, Detection, Satellite, UtcMinutes};
use karhutla_hazard::*;

fn det(date: &str, lat: f64, lon: f64) -> Detection {
    Detection {
        lat,
        lon,
        scan_km: 0.4,
        track_km: 0.4,
        time: UtcMinutes::parse(date, "0600").unwrap(),
        satellite: Satellite::SNpp,
        confidence: Confidence::Nominal,
        frp_mw: 1.0,
        day_night: DayNight::Day,
        kind: Some(0),
    }
}

/// Fires come in runs of several weeks, at a different time each year, so last
/// week's state says more than the calendar does.
fn persistent(years: std::ops::RangeInclusive<i32>) -> Vec<Detection> {
    let mut out = Vec::new();
    let mut state = SplitMix64(7);
    for year in years {
        for cell in 0..30 {
            let mut burning = false;
            for week in 0..52 {
                let u = state.next_f64();
                burning = if burning { u < 0.8 } else { u < 0.04 };
                if burning {
                    let day = week * 7;
                    let (month, dom) = month_day(day);
                    let date = format!("{year}-{month:02}-{dom:02}");
                    out.push(det(&date, -2.05, 110.05 + 0.1 * f64::from(cell)));
                }
            }
        }
    }
    out
}

fn month_day(mut doy: i32) -> (i32, i32) {
    for (i, len) in [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        .into_iter()
        .enumerate()
    {
        if doy < len {
            return (i as i32 + 1, doy + 1);
        }
        doy -= len;
    }
    (12, 31)
}

fn week_of(date: &str) -> Week {
    Week::from_time(UtcMinutes::parse(date, "0000").unwrap())
}

#[test]
fn weeks_count_from_the_first_of_january_and_the_last_takes_the_rest() {
    assert_eq!(week_of("2019-01-01"), Week::new(2019, 0));
    assert_eq!(week_of("2019-01-07"), Week::new(2019, 0));
    assert_eq!(week_of("2019-01-08"), Week::new(2019, 1));
    assert_eq!(week_of("2019-12-31"), Week::new(2019, 51));
    assert_eq!(week_of("2020-12-31"), Week::new(2020, 51));
}

#[test]
fn domain_comes_from_the_domain_years_only() {
    let d = vec![
        det("2012-03-01", -2.05, 110.05),
        det("2019-03-01", -2.05, 110.05),
        det("2019-03-02", -2.05, 110.05),
        det("2019-03-01", 1.05, 101.05),
    ];
    let p = Panel::build(&d, 2012..=2018, 2012, 2019);
    assert_eq!(p.cells().len(), 1);
    assert_eq!(p.outside_domain(), 1);
    assert_eq!(p.count(0, week_of("2019-03-01")), 2);
    assert_eq!(p.count(0, week_of("2019-04-01")), 0);
    assert_eq!(p.start(), week_of("2012-03-01"));
}

#[test]
fn climatology_uses_earlier_years_only() {
    let base = persistent(2012..=2016);
    let mut later = base.clone();
    later.extend(persistent(2017..=2018));
    let cfg = ClimConfig {
        half_window: 1,
        strength: 3.0,
    };
    let a = climatology(&Panel::build(&base, 2012..=2016, 2012, 2018), cfg, 2017);
    let b = climatology(&Panel::build(&later, 2012..=2016, 2012, 2018), cfg, 2017);
    assert_eq!(a, b);
    assert!(a.iter().all(|p| *p > 0.0 && *p < 1.0));
}

#[test]
fn climatology_with_no_shrinkage_is_the_past_frequency() {
    // One cell, week 10 (from 12 March) burns in 2 of 4 years.
    let d = vec![
        det("2012-01-01", -2.05, 110.05),
        det("2013-03-13", -2.05, 110.05),
        det("2014-03-13", -2.05, 110.05),
        // The data runs to the end of 2015, so 2015 counts as observed.
        det("2015-12-31", -2.05, 110.05),
    ];
    let p = Panel::build(&d, 2012..=2015, 2012, 2016);
    let cfg = ClimConfig {
        half_window: 0,
        strength: 0.0,
    };
    let c = climatology(&p, cfg, 2016);
    assert_eq!(c[10], 0.5);
}

#[test]
fn features_do_not_see_the_target_week_or_later() {
    let all = persistent(2012..=2016);
    let t = Week::new(2016, 20);
    let past: Vec<Detection> = all
        .iter()
        .filter(|d| Week::from_time(d.time) < t)
        .cloned()
        .collect();
    let cfg = ClimConfig {
        half_window: 1,
        strength: 3.0,
    };
    let row = |d: &[Detection]| {
        let p = Panel::build(d, 2012..=2015, 2012, 2016);
        let clim = climatology(&p, cfg, 2016);
        (0..p.cells().len())
            .map(|c| features(&p, &clim, &[], c, t))
            .collect::<Vec<_>>()
    };
    assert_eq!(row(&all), row(&past));
}

#[test]
fn neighbour_feature_is_the_share_of_the_eight_cells_that_burned_last_week() {
    let d = vec![
        det("2012-01-01", -2.05, 110.05),
        det("2012-01-01", -2.05, 110.15),
        det("2012-01-01", -1.95, 110.05),
    ];
    let p = Panel::build(&d, 2012..=2012, 2012, 2013);
    let clim = climatology(
        &p,
        ClimConfig {
            half_window: 0,
            strength: 1.0,
        },
        2013,
    );
    let centre = p
        .cells()
        .iter()
        .position(|c| p.centre(*c) == p.centre(p.cell_at(-2.05, 110.05)))
        .unwrap();
    let f = features(&p, &clim, &[], centre, Week::new(2012, 1));
    let at = FEATURES
        .iter()
        .position(|n| *n == "neighbours_prev")
        .unwrap();
    assert_eq!(f[at], 0.25);
}

#[test]
fn logistic_fit_recovers_known_coefficients_on_any_thread_count() {
    // y ~ Bernoulli(sigmoid(-1 + 2x)), encoded as exact frequencies.
    let mut x = Vec::new();
    let mut y = Vec::new();
    for step in 0..400 {
        let v = f64::from(step % 9) / 4.0 - 1.0;
        let p = 1.0 / (1.0 + libm::exp(1.0 - 2.0 * v));
        for k in 0..100 {
            x.extend([1.0, v]);
            y.push(f64::from(k) < (p * 100.0).round());
        }
    }
    let run = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| fit_logistic(&x, &y, 2, 1e-9))
            .unwrap()
    };
    let one = run(1);
    assert!((one[0] + 1.0).abs() < 0.05, "{one:?}");
    assert!((one[1] - 2.0).abs() < 0.05, "{one:?}");
    assert_eq!(one, run(7));
}

#[test]
fn brier_and_skill_by_hand() {
    let y = [true, false, false, true];
    let p = [0.8, 0.1, 0.3, 0.6];
    let b = brier(&p, &y);
    assert!((b - (0.04 + 0.01 + 0.09 + 0.16) / 4.0).abs() < 1e-12);
    assert!((skill(b, 0.25) - (1.0 - 0.075 / 0.25)).abs() < 1e-12);
}

#[test]
fn bootstrap_interval_depends_only_on_the_seed() {
    let weeks: Vec<(f64, f64)> = (0..52).map(|i| (f64::from(i % 5), 4.0)).collect();
    let a = bootstrap_skill(&weeks, 4, 500, 11);
    assert_eq!(a, bootstrap_skill(&weeks, 4, 500, 11));
    assert!(a.0 <= a.1);
}

#[test]
fn backtest_beats_climatology_when_fire_persists() {
    let d = persistent(2012..=2021);
    let mut p = Panel::build(&d, 2012..=2016, 2012, 2021);
    p.set_observed(days("2012-01-01", "2021-12-31"));
    let splits = Splits {
        fit: 2015..=2017,
        validation: 2018..=2019,
        test: 2020..=2021,
    };
    let r = backtest(&p, &[], &splits, 1).unwrap();
    assert!(r.overall.skill > 0.1, "{:?}", r.overall);
    assert_eq!(r.years.len(), 2);
    assert_eq!(r.overall.rows, 30 * 52 * 2);
    assert!(r.skill_interval.0 <= r.overall.skill && r.overall.skill <= r.skill_interval.1);
    let again = backtest(&p, &[], &splits, 1).unwrap();
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        serde_json::to_string(&again).unwrap()
    );
}

#[test]
fn forecast_refuses_weeks_beyond_the_data() {
    let d = persistent(2012..=2018);
    let p = Panel::build(&d, 2012..=2016, 2012, 2019);
    let cfg = ClimConfig {
        half_window: 1,
        strength: 3.0,
    };
    let mut p = p;
    p.set_observed(days("2012-01-01", "2018-12-31"));
    let next = week_of("2019-01-01");
    let out = forecast(&p, &[], cfg, 0.01, 2015, next).unwrap();
    assert_eq!(out.len(), p.cells().len());
    assert!(out.iter().all(|v| *v > 0.0 && *v < 1.0));
    assert!(forecast(&p, &[], cfg, 0.01, 2015, Week(next.0 + 1)).is_err());
}

fn day(date: &str) -> i64 {
    UtcMinutes::parse(date, "0000").unwrap().day()
}

fn days(from: &str, to: &str) -> Vec<i64> {
    (day(from)..=day(to)).collect()
}

fn splits() -> Splits {
    Splits {
        fit: 2015..=2017,
        validation: 2018..=2019,
        test: 2020..=2021,
    }
}

#[test]
fn backtest_refuses_data_that_stops_inside_the_last_test_year() {
    let d: Vec<Detection> = persistent(2012..=2021)
        .into_iter()
        .filter(|d| d.time.day() < day("2021-01-20"))
        .collect();
    let p = Panel::build(&d, 2012..=2016, 2012, 2021);
    let e = backtest(&p, &[], &splits(), 1).unwrap_err().to_string();
    assert!(e.contains("without data"), "{e}");
}

#[test]
fn backtest_refuses_a_long_stretch_without_data() {
    let mut p = Panel::build(&persistent(2012..=2021), 2012..=2016, 2012, 2021);
    let mut seen = days("2012-01-01", "2021-12-31");
    seen.retain(|&v| !(day("2016-03-01")..day("2016-04-10")).contains(&v));
    p.set_observed(seen);
    let e = backtest(&p, &[], &splits(), 1).unwrap_err().to_string();
    assert!(e.contains("without data"), "{e}");
}

#[test]
fn weeks_the_satellite_missed_are_not_scored() {
    let mut p = Panel::build(&persistent(2012..=2021), 2012..=2016, 2012, 2021);
    let mut seen = days("2012-01-01", "2021-12-31");
    // Weeks 30 and 31 of 2020 (day of year 211 to 224).
    seen.retain(|&v| !(day("2020-07-29")..day("2020-08-12")).contains(&v));
    p.set_observed(seen);
    assert!(!p.observed(Week::new(2020, 30)));
    assert!(!p.observed(Week::new(2020, 31)));
    assert!(p.observed(Week::new(2020, 29)));
    let r = backtest(&p, &[], &splits(), 1).unwrap();
    assert_eq!(r.overall.rows, 30 * (52 * 2 - 2));
    assert_eq!(r.unobserved_weeks, 2);
    assert_eq!(r.first_year, 2012);
}

#[test]
fn forecast_needs_data_up_to_the_end_of_the_week_before() {
    let mut p = Panel::build(&persistent(2012..=2019), 2012..=2016, 2012, 2019);
    let cfg = ClimConfig {
        half_window: 1,
        strength: 3.0,
    };
    let target = week_of("2019-09-17");
    p.set_observed(days("2012-01-01", "2019-09-11"));
    assert!(forecast(&p, &[], cfg, 0.01, 2015, target).is_err());
    p.set_observed(days("2012-01-01", "2019-09-16"));
    assert!(forecast(&p, &[], cfg, 0.01, 2015, target).is_ok());
}

#[test]
fn forecast_refuses_years_that_chose_the_cells_or_history_that_is_too_short() {
    let p = Panel::build(&persistent(2012..=2019), 2012..=2016, 2012, 2019);
    let cfg = ClimConfig {
        half_window: 1,
        strength: 3.0,
    };
    assert!(forecast(&p, &[], cfg, 0.01, 2015, week_of("2016-09-01")).is_err());
    let short = Panel::build(&persistent(2016..=2019), 2016..=2016, 2016, 2019);
    assert!(forecast(&short, &[], cfg, 0.01, 2015, week_of("2018-09-01")).is_err());
}

#[test]
fn a_partial_last_test_year_is_scored_only_where_there_is_data() {
    let d: Vec<Detection> = persistent(2012..=2021)
        .into_iter()
        .filter(|d| d.time.day() <= day("2021-09-30"))
        .collect();
    let mut p = Panel::build(&d, 2012..=2016, 2012, 2021);
    p.set_observed(days("2012-01-01", "2021-09-30"));
    // The strict backtest still refuses data that stops inside the year.
    assert!(backtest(&p, &[], &splits(), 1).is_err());
    let r = backtest_until_data_end(&p, &[], &splits(), 1).unwrap();
    // 2020 has 52 weeks; 2021 has weeks 0 to 38 (up to 30 September).
    assert_eq!(r.overall.rows, 30 * (52 + 39));
    assert_eq!(r.test_data_end.as_deref(), Some("2021-09-30"));
    assert!(r.unobserved_weeks >= 13);
    assert!(r.overall.skill > 0.0, "{:?}", r.overall);
    // A complete record says nothing about an early end.
    let mut full = Panel::build(&persistent(2012..=2021), 2012..=2016, 2012, 2021);
    full.set_observed(days("2012-01-01", "2021-12-31"));
    assert_eq!(
        backtest_until_data_end(&full, &[], &splits(), 1)
            .unwrap()
            .test_data_end,
        None
    );
    assert_eq!(
        backtest(&full, &[], &splits(), 1).unwrap().test_data_end,
        None
    );
}

#[test]
fn a_partial_year_still_refuses_data_that_end_before_it_begins() {
    let d: Vec<Detection> = persistent(2012..=2021)
        .into_iter()
        .filter(|d| d.time.day() <= day("2020-12-31"))
        .collect();
    let mut p = Panel::build(&d, 2012..=2016, 2012, 2021);
    p.set_observed(days("2012-01-01", "2020-12-31"));
    let e = backtest_until_data_end(&p, &[], &splits(), 1)
        .unwrap_err()
        .to_string();
    assert!(e.contains("last test year"), "{e}");
    // A hole in the middle is refused as before.
    let mut p = Panel::build(&persistent(2012..=2021), 2012..=2016, 2012, 2021);
    let mut seen = days("2012-01-01", "2021-09-30");
    seen.retain(|&v| !(day("2016-03-01")..day("2016-04-10")).contains(&v));
    p.set_observed(seen);
    assert!(backtest_until_data_end(&p, &[], &splits(), 1)
        .unwrap_err()
        .to_string()
        .contains("without data"));
}
