//! Weekly empirical fire hazard: the probability that a 0.1 degree cell has at
//! least one vegetation hotspot in a given week. No file I/O lives here.
//!
//! Every quantity used to predict week `t` comes from data before week `t`.
mod climatology;
mod features;
mod logistic;
mod metrics;
mod model;
mod panel;
mod rain;

pub use climatology::{climatology, ClimConfig};
pub use features::{features, Covariate, FEATURES};
pub use logistic::{fit_logistic, predict};
pub use metrics::{
    bootstrap_skill, brier, log_loss, reliability, skill, ReliabilityBin, SplitMix64,
};
pub use model::{backtest, forecast, Report, Score, Splits};
pub use panel::{Cell, Panel, Week};
pub use rain::{rain_covariates, MonthlyRain};

#[derive(Debug, thiserror::Error)]
pub enum HazardError {
    #[error("{0}")]
    Data(String),
    #[error("the logistic fit failed: {0}")]
    Fit(String),
}
