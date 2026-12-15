//! Weekly empirical fire hazard: the probability that a 0.1 degree cell has at
//! least one vegetation hotspot in a given week. No file I/O lives here.
//!
//! Every quantity used to predict week `t` comes from data before week `t`.
mod climatology;
mod features;
mod logistic;
mod metrics;
mod model;
mod monthly;
mod panel;

pub use climatology::{climatology, ClimConfig};
pub use features::{features, Covariate, FEATURES};
pub use logistic::{fit_logistic, predict};
pub use metrics::{
    bootstrap_skill, brier, log_loss, reliability, skill, ReliabilityBin, SplitMix64,
};
pub use model::{backtest, backtest_until_data_end, forecast, Report, Score, Splits};
pub use monthly::{rain_covariates, weather_covariates, Monthly};
pub use panel::{Cell, Panel, Week};

#[derive(Debug, thiserror::Error)]
pub enum HazardError {
    #[error("{0}")]
    Data(String),
    #[error("the logistic fit failed: {0}")]
    Fit(String),
}
