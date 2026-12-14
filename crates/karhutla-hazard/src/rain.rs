//! Rainfall covariates from monthly totals. A week only sees months that had
//! ended before it started, and "normal" means the same months of earlier years.
use crate::{Covariate, HazardError, Week};
use karhutla_core::UtcMinutes;
use std::collections::BTreeMap;

/// One month of rainfall, in millimetres per domain cell; NaN where unknown.
pub struct MonthlyRain {
    pub year: i32,
    pub month: u32,
    pub mm: Vec<f32>,
}

/// Earlier years needed before an anomaly means anything.
const MIN_HISTORY: usize = 3;
/// Millimetres added before the ratio, so dry normals stay finite.
const PAD_MONTH: f64 = 20.0;

/// Months since year 0.
fn index(year: i32, month: u32) -> i32 {
    year * 12 + month as i32 - 1
}

/// The last month that had ended when `week` started.
fn month_before(week: Week) -> i32 {
    let first = UtcMinutes::parse(&format!("{:04}-01-01", week.year()), "0000").map_or(0, |t| t.0);
    let start = UtcMinutes(first + i64::from(week.of_year()) * 7 * 1440);
    let (year, month, ..) = start.parts();
    index(year as i32, month as u32) - 1
}

/// Rain over the `length` months ending at `end`, or `None` if one is absent.
fn total(months: &BTreeMap<i32, &[f32]>, c: usize, end: i32, length: i32) -> Option<f64> {
    (0..length).try_fold(0.0, |sum, back| {
        months.get(&(end - back)).map(|mm| sum + f64::from(mm[c]))
    })
}

/// Anomaly of the last `length` months against the same months of earlier years.
fn anomaly(months: &BTreeMap<i32, &[f32]>, c: usize, end: i32, length: i32) -> f64 {
    let Some(now) = total(months, c, end, length).filter(|v| v.is_finite()) else {
        return 0.0;
    };
    let (mut sum, mut years) = (0.0, 0);
    let mut earlier = end - 12;
    while let Some(v) = total(months, c, earlier, length) {
        if v.is_finite() {
            sum += v;
            years += 1;
        }
        earlier -= 12;
    }
    if years < MIN_HISTORY {
        return 0.0;
    }
    let pad = PAD_MONTH * f64::from(length);
    libm::log((now + pad) / (sum / years as f64 + pad))
}

/// Weekly covariates over `cells` cells, from the start of `first_year` up to
/// the week `until`. Later weeks are not computed.
pub fn rain_covariates(
    monthly: &[MonthlyRain],
    cells: usize,
    first_year: i32,
    until: Week,
) -> Result<Vec<Covariate>, HazardError> {
    let mut months = BTreeMap::new();
    for m in monthly {
        if m.mm.len() != cells {
            return Err(HazardError::Data(
                "rainfall does not match the cells".into(),
            ));
        }
        months.insert(index(m.year, m.month), m.mm.as_slice());
    }
    let origin = Week::new(first_year, 0);
    let weeks = (until.0 - origin.0 + 1).max(0) as usize;
    let names = ["rain_anomaly_1m", "rain_anomaly_3m", "rain_log_3m"];
    let mut values = vec![vec![0.0f32; cells * weeks]; names.len()];
    for t in 0..weeks {
        let end = month_before(Week(origin.0 + t as i32));
        if let Some(missing) = (end - 2..=end).find(|m| !months.contains_key(m)) {
            return Err(HazardError::Data(format!(
                "rainfall for {:04}-{:02} is missing",
                missing.div_euclid(12),
                missing.rem_euclid(12) + 1
            )));
        }
        for c in 0..cells {
            let level = total(&months, c, end, 3).filter(|v| v.is_finite());
            let at = c * weeks + t;
            values[0][at] = anomaly(&months, c, end, 1) as f32;
            values[1][at] = anomaly(&months, c, end, 3) as f32;
            values[2][at] = level.map_or(0.0, |v| libm::log1p(v) as f32);
        }
    }
    Ok(names
        .iter()
        .zip(values)
        .map(|(name, values)| Covariate {
            name: (*name).into(),
            origin,
            weeks,
            values,
        })
        .collect())
}
