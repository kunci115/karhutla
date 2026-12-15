//! Loss engine: events, exposure and damage curves in, an event loss table, a
//! year loss table, exceedance curves and the average annual loss out.
//! No file I/O lives here.
//!
//! The pipeline is footprints × exposure × damage curves → event loss table
//! ([`Elt`]) → year loss table ([`Ylt`]) → OEP/AEP curves and the average annual
//! loss. Two methods: `resample` replays whole historical seasons, `parametric`
//! fits a negative binomial frequency and a Pareto tail and can go past the
//! record. With few seasons the curves are a staircase, and every curve row says
//! whether its return period is beyond the record.
//!
//! ```
//! use karhutla_loss::{run, Elt, EventLoss, Model, Settings};
//!
//! // Three seasons of events with a mean loss, a deviation and a maximum.
//! let mut events = Vec::new();
//! for (season, year) in (2020..=2022).enumerate() {
//!     for i in 0..50 {
//!         let mean = 100.0 * (season + 1) as f64 + i as f64;
//!         events.push((
//!             format!("{year}-{i}"),
//!             year,
//!             EventLoss { mean, sd: 0.3 * mean, max: 5.0 * mean },
//!         ));
//!     }
//! }
//! let elt = Elt::build(events, 2020..=2022, 20).unwrap();
//! let settings = Settings {
//!     years: 3000,
//!     seed: 1,
//!     model: Model::Resample,
//!     periods: vec![2.0, 10.0],
//!     reps: 100,
//!     years_b: 1000,
//! };
//! let outcome = run(elt, &settings);
//! assert!(outcome.aal > 0.0);
//! // 10 years is longer than the 3-season record.
//! assert!(outcome.curves[1].beyond_record);
//! ```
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
