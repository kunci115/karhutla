//! Core types for karhutla. No file I/O lives here.
mod catalog;
mod detection;
pub mod geo;
mod time;

pub use catalog::{Catalog, CellSampler, DailyShift, Event, FilterReport, StaticFilter};
pub use detection::{canonical_cmp, BBox, Confidence, DayNight, Detection, Satellite};
pub use time::UtcMinutes;
