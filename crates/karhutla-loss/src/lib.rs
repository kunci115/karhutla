//! Loss engine: events, exposure and damage curves in, an event loss table, a
//! year loss table, exceedance curves and the average annual loss out.
//! No file I/O lives here.
mod curves;
pub mod dist;
mod elt;
mod event;
mod exposure;
mod interval;
mod parametric;
mod run;
mod simulate;
mod vulnerability;

pub use curves::{aal, curves, CurvePoint};
pub use elt::{Elt, EltRow};
pub use event::{event_loss, EventLoss};
pub use exposure::{Exposure, ExposureRow, ExposureStats};
pub use interval::{parametric_interval, season_interval, Interval};
pub use parametric::{fit_frequency, fit_tail, simulate_parametric, Frequency, Parametric, Tail};
pub use run::{run, Model, Outcome, Settings};
pub use simulate::{simulate_resample, YearRow, Ylt, CHUNK};
pub use vulnerability::{Curve, Vulnerability};

#[derive(Debug, thiserror::Error)]
pub enum LossError {
    #[error("{0}")]
    Data(String),
}
