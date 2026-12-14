use karhutla_hazard::{rain_covariates, MonthlyRain, Week};

/// One cell, every month 100 mm except where `change` says otherwise.
fn months(years: std::ops::RangeInclusive<i32>, change: &[(i32, u32, f32)]) -> Vec<MonthlyRain> {
    years
        .flat_map(|year| (1..=12).map(move |month| (year, month)))
        .map(|(year, month)| MonthlyRain {
            year,
            month,
            mm: vec![change
                .iter()
                .find(|c| (c.0, c.1) == (year, month))
                .map_or(100.0, |c| c.2)],
        })
        .collect()
}

fn value(m: &[MonthlyRain], name: &str, week: Week) -> f64 {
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
fn a_cell_without_rain_data_has_no_anomaly() {
    let mut m = months(2008..=2019, &[]);
    m.iter_mut().for_each(|r| r.mm[0] = f32::NAN);
    assert_eq!(value(&m, "rain_anomaly_3m", Week::new(2019, 30)), 0.0);
    assert_eq!(value(&m, "rain_log_3m", Week::new(2019, 30)), 0.0);
}
