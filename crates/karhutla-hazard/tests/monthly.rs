use karhutla_hazard::{rain_covariates, weather_covariates, Monthly, Week};

/// One cell, every month 100 mm except where `change` says otherwise.
fn months(years: std::ops::RangeInclusive<i32>, change: &[(i32, u32, f32)]) -> Vec<Monthly> {
    years
        .flat_map(|year| (1..=12).map(move |month| (year, month)))
        .map(|(year, month)| Monthly {
            year,
            month,
            values: vec![change
                .iter()
                .find(|c| (c.0, c.1) == (year, month))
                .map_or(100.0, |c| c.2)],
        })
        .collect()
}

fn value(m: &[Monthly], name: &str, week: Week) -> f64 {
    let all = rain_covariates(m, 1, 2012, Week::new(2019, 51)).unwrap();
    all.iter().find(|c| c.name == name).unwrap().value(0, week)
}

#[test]
fn a_week_sees_only_months_that_ended_before_it_starts() {
    let dry_june = months(2008..=2019, &[(2019, 6, 0.0)]);
    // Week 25 of 2019 starts on 25 June; week 26 on 2 July.
    assert_eq!(
        value(&dry_june, "rain_anomaly_1m", Week::new(2019, 25)),
        0.0
    );
    let after = value(&dry_june, "rain_anomaly_1m", Week::new(2019, 26));
    assert!((after - libm::log(20.0 / 120.0)).abs() < 1e-6, "{after}");
}

#[test]
fn normals_come_from_earlier_years_only() {
    let wet_later = months(2008..=2019, &[(2018, 3, 900.0)]);
    let base = months(2008..=2019, &[]);
    let week = Week::new(2017, 15);
    for name in ["rain_anomaly_1m", "rain_anomaly_3m", "rain_log_3m"] {
        assert_eq!(value(&wet_later, name, week), value(&base, name, week));
    }
}

#[test]
fn three_months_add_up() {
    let dry = months(
        2008..=2019,
        &[(2019, 6, 0.0), (2019, 7, 0.0), (2019, 8, 0.0)],
    );
    let v = value(&dry, "rain_anomaly_3m", Week::new(2019, 36));
    assert!((v - libm::log(60.0 / 360.0)).abs() < 1e-6, "{v}");
    let level = value(&dry, "rain_log_3m", Week::new(2019, 36));
    assert_eq!(level, 0.0);
}

#[test]
fn a_missing_month_is_reported() {
    let mut m = months(2008..=2019, &[]);
    m.retain(|r| (r.year, r.month) != (2015, 4));
    let e = rain_covariates(&m, 1, 2012, Week::new(2019, 51))
        .unwrap_err()
        .to_string();
    assert!(e.contains("2015-04"), "{e}");
}

#[test]
fn a_cell_without_rain_data_takes_the_mean_of_the_others() {
    let m: Vec<Monthly> = months(2008..=2019, &[(2019, 6, 0.0)])
        .into_iter()
        .map(|r| Monthly {
            values: vec![r.values[0], r.values[0], f32::NAN],
            ..r
        })
        .collect();
    let all = rain_covariates(&m, 3, 2012, Week::new(2019, 51)).unwrap();
    for c in &all {
        let week = Week::new(2019, 30);
        assert_eq!(c.value(2, week), c.value(0, week), "{}", c.name);
    }
}

#[test]
fn a_month_that_is_mostly_empty_is_an_error() {
    let mut m = months(2008..=2019, &[]);
    m.iter_mut()
        .filter(|r| (r.year, r.month) == (2015, 4))
        .for_each(|r| r.values[0] = f32::NAN);
    let e = rain_covariates(&m, 1, 2012, Week::new(2019, 51))
        .unwrap_err()
        .to_string();
    assert!(e.contains("2015-04"), "{e}");
}

#[test]
fn weather_anomaly_is_the_difference_from_earlier_years() {
    let hot_june = months(2008..=2019, &[(2019, 6, 103.0)]);
    let all = weather_covariates("vpd", &hot_june, 1, 2012, Week::new(2019, 51)).unwrap();
    let names: Vec<&str> = all.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["vpd_anomaly_1m", "vpd_mean_1m"]);
    let week = Week::new(2019, 26);
    assert_eq!(all[0].value(0, week), 3.0);
    assert_eq!(all[1].value(0, week), 103.0);
    assert_eq!(
        all[0].value(0, Week::new(2019, 25)),
        0.0,
        "June has not ended"
    );
}
