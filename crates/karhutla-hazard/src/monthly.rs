//! Covariates from monthly rainfall and weather. A week only sees months that
//! had ended before it started, and "normal" means the same months of earlier
//! years.
use crate::{Covariate, HazardError, Week};
use karhutla_core::UtcMinutes;
use std::collections::BTreeMap;

/// One month of one quantity per domain cell; NaN where unknown.
pub struct Monthly {
    pub year: i32,
    pub month: u32,
    pub values: Vec<f32>,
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

/// Mean over earlier years of the total of the same `length` months.
fn normal(months: &BTreeMap<i32, &[f32]>, c: usize, end: i32, length: i32) -> Option<f64> {
    let (mut sum, mut years) = (0.0, 0);
    let mut earlier = end - 12;
    while let Some(v) = total(months, c, earlier, length) {
        if v.is_finite() {
            sum += v;
            years += 1;
        }
        earlier -= 12;
    }
    (years >= MIN_HISTORY).then(|| sum / years as f64)
}

/// Log ratio of the last `length` months of rain to their normal.
fn rain_ratio(months: &BTreeMap<i32, &[f32]>, c: usize, end: i32, length: i32) -> f64 {
    let now = total(months, c, end, length).filter(|v| v.is_finite());
    let pad = PAD_MONTH * f64::from(length);
    match (now, normal(months, c, end, length)) {
        (Some(now), Some(normal)) => libm::log((now + pad) / (normal + pad)),
        _ => 0.0,
    }
}

/// Cells without data, such as a small island, take the mean of the others.
fn filled(m: &Monthly, name: &str) -> Result<Vec<f32>, HazardError> {
    let known = m.values.iter().filter(|v| v.is_finite());
    let (sum, n) = known.fold((0.0f64, 0usize), |(s, n), &v| (s + f64::from(v), n + 1));
    if n * 2 < m.values.len() || n == 0 {
        return Err(HazardError::Data(format!(
            "{name} for {:04}-{:02} has no data for most cells",
            m.year, m.month
        )));
    }
    let mean = (sum / n as f64) as f32;
    Ok(m.values
        .iter()
        .map(|&v| if v.is_finite() { v } else { mean })
        .collect())
}

/// Check the months, then fill one covariate per name, week by week. `needed`
/// is how many months back from the last complete one each week reads.
fn weekly<const N: usize>(
    names: [String; N],
    monthly: &[Monthly],
    cells: usize,
    first_year: i32,
    until: Week,
    needed: i32,
    value: impl Fn(&BTreeMap<i32, &[f32]>, usize, i32) -> [f64; N],
) -> Result<Vec<Covariate>, HazardError> {
    let mut months = BTreeMap::new();
    for m in monthly {
        if m.values.len() != cells {
            return Err(HazardError::Data(
                "monthly data does not match the cells".into(),
            ));
        }
        months.insert(index(m.year, m.month), filled(m, &names[0])?);
    }
    let months: BTreeMap<i32, &[f32]> = months.iter().map(|(&k, v)| (k, v.as_slice())).collect();
    let origin = Week::new(first_year, 0);
    let weeks = (until.0 - origin.0 + 1).max(0) as usize;
    let mut values = vec![vec![0.0f32; cells * weeks]; N];
    for t in 0..weeks {
        let end = month_before(Week(origin.0 + t as i32));
        if let Some(missing) = (end - needed + 1..=end).find(|m| !months.contains_key(m)) {
            return Err(HazardError::Data(format!(
                "{} for {:04}-{:02} is missing",
                names[0],
                missing.div_euclid(12),
                missing.rem_euclid(12) + 1
            )));
        }
        for c in 0..cells {
            for (out, v) in values.iter_mut().zip(value(&months, c, end)) {
                out[c * weeks + t] = v as f32;
            }
        }
    }
    Ok(names
        .into_iter()
        .zip(values)
        .map(|(name, values)| Covariate {
            name,
            origin,
            weeks,
            values,
        })
        .collect())
}

/// Rainfall in millimetres: anomaly of one and three months, and the amount of
/// the last three. Weeks after `until` are not computed.
pub fn rain_covariates(
    monthly: &[Monthly],
    cells: usize,
    first_year: i32,
    until: Week,
) -> Result<Vec<Covariate>, HazardError> {
    let names = ["rain_anomaly_1m", "rain_anomaly_3m", "rain_log_3m"].map(String::from);
    weekly(
        names,
        monthly,
        cells,
        first_year,
        until,
        3,
        |months, c, end| {
            let level = total(months, c, end, 3).filter(|v| v.is_finite());
            [
                rain_ratio(months, c, end, 1),
                rain_ratio(months, c, end, 3),
                level.map_or(0.0, libm::log1p),
            ]
        },
    )
}

/// A weather quantity such as vapour pressure deficit: last month's difference
/// from its normal, and last month's value.
pub fn weather_covariates(
    name: &str,
    monthly: &[Monthly],
    cells: usize,
    first_year: i32,
    until: Week,
) -> Result<Vec<Covariate>, HazardError> {
    let names = [format!("{name}_anomaly_1m"), format!("{name}_mean_1m")];
    weekly(
        names,
        monthly,
        cells,
        first_year,
        until,
        1,
        |months, c, end| {
            let now = total(months, c, end, 1).filter(|v| v.is_finite());
            let anomaly = match (now, normal(months, c, end, 1)) {
                (Some(now), Some(normal)) => now - normal,
                _ => 0.0,
            };
            [anomaly, now.unwrap_or(0.0)]
        },
    )
}
