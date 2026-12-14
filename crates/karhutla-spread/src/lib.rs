//! Next-day spread of hotspots: for every cell near a fire on day `d`, the
//! probability that it has a hotspot on day `d + 1`, learned from past
//! seasons. No file I/O lives here.
//!
//! Every feature comes from day `d` or earlier.
mod features;
mod fires;
mod model;

pub use features::{Environment, Row, FEATURES};
pub use fires::{local_day, Candidate, Fires};
pub use model::{backtest, forecast, Level, Report, Splits, YearScore};

#[derive(Debug, thiserror::Error)]
pub enum SpreadError {
    #[error("{0}")]
    Data(String),
    #[error("the logistic fit failed: {0}")]
    Fit(String),
}
