//! Loss engine: events, exposure and damage curves in, an event loss table, a
//! year loss table, exceedance curves and the average annual loss out.
//! No file I/O lives here.
pub mod dist;
mod event;
mod exposure;
mod vulnerability;

pub use event::{event_loss, EventLoss};
pub use exposure::{Exposure, ExposureRow};
pub use vulnerability::{Curve, Vulnerability};

#[derive(Debug, thiserror::Error)]
pub enum LossError {
    #[error("{0}")]
    Data(String),
}
