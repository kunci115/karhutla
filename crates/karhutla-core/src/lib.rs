//! Core types for karhutla. No file I/O lives here.
mod detection;
mod time;

pub use detection::{canonical_cmp, BBox, Confidence, DayNight, Detection, Satellite};
pub use time::UtcMinutes;
