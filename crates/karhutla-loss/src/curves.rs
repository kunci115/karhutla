//! Exceedance curves and the average annual loss.
use crate::{Ylt, CHUNK};
use rayon::prelude::*;

/// Loss at one return period, from the largest event of each year (`oep`) and
/// from the total of each year (`aep`). `beyond_record` is true when the
/// period is longer than the record the model was built from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    pub period: f64,
    pub oep: f64,
    pub aep: f64,
    pub beyond_record: bool,
}

/// The exceedance probability of the `k`-th largest of `Y` values is
/// `k / (Y + 1)`. The value at period `R` is read at rank `(Y + 1) / R` by
/// linear interpolation, and is the largest or smallest value outside `1..=Y`.
pub(crate) fn at_period(descending: &[f64], period: f64) -> f64 {
    let n = descending.len();
    if n == 0 {
        return 0.0;
    }
    let rank = ((n as f64 + 1.0) / period).clamp(1.0, n as f64);
    let lower = libm::floor(rank);
    let upper = libm::ceil(rank);
    let (a, b) = (
        descending[lower as usize - 1],
        descending[upper as usize - 1],
    );
    a + (rank - lower) * (b - a)
}

pub(crate) fn sorted_descending(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = values.collect();
    v.par_sort_unstable_by(|a, b| b.total_cmp(a));
    v
}

pub fn curves(ylt: &Ylt, periods: &[f64], record_years: usize) -> Vec<CurvePoint> {
    let oep = sorted_descending(ylt.years.iter().map(|y| y.max_event));
    let aep = sorted_descending(ylt.years.iter().map(|y| y.total));
    periods
        .iter()
        .map(|&period| CurvePoint {
            period,
            oep: at_period(&oep, period),
            aep: at_period(&aep, period),
            beyond_record: period > record_years as f64,
        })
        .collect()
}

/// Mean annual total, summed per fixed chunk and then in order.
pub fn aal(ylt: &Ylt) -> f64 {
    if ylt.years.is_empty() {
        return 0.0;
    }
    let sum: f64 = ylt
        .years
        .chunks(CHUNK)
        .map(|c| c.iter().map(|y| y.total).sum::<f64>())
        .sum();
    sum / ylt.years.len() as f64
}
