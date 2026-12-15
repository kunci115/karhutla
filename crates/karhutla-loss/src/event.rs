//! The loss of one event.
use crate::{Exposure, Vulnerability};
use karhutla_core::geo::Cell;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EventLoss {
    pub mean: f64,
    pub sd: f64,
    /// The exposed value in the footprint: the most this event could cost.
    pub max: f64,
}

/// Loss of an event with `footprint` (cell and intensity, sorted by cell).
///
/// Per cell and class the mean is `value × ratio` and the deviation is
/// `mean × cv`. Over the footprint the deviations combine as
/// `sd² = (1−rho)·Σ sd² + rho·(Σ sd)²`: `rho = 1` when the damage of all cells
/// moves together, `rho = 0` when it is independent.
pub fn event_loss(
    footprint: &[(Cell, f64)],
    exposure: &Exposure,
    v: &Vulnerability,
    rho: f64,
) -> EventLoss {
    let (mut mean, mut max, mut sum_sd, mut sum_var) = (0.0, 0.0, 0.0, 0.0);
    for &(cell, intensity) in footprint {
        for &(class, value) in exposure.at(cell) {
            let (ratio, cv) = v.at(class, intensity);
            let m = value * ratio;
            let sd = m * cv;
            mean += m;
            max += value;
            sum_sd += sd;
            sum_var += sd * sd;
        }
    }
    let rho = rho.clamp(0.0, 1.0);
    let variance = (1.0 - rho) * sum_var + rho * sum_sd * sum_sd;
    EventLoss {
        mean,
        sd: libm::sqrt(variance),
        max,
    }
}
