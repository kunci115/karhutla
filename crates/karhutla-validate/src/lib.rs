//! Compare fire events with reference data.
mod reference;
mod segmentation;

pub use reference::{read_reference, RefPixel};
pub use segmentation::{
    best, match_detections, score_segmentation, sweep, SegmentationScore, SweepRow,
};

#[derive(Debug, thiserror::Error)]
pub enum ValidateError {
    #[error("{path}: {message}")]
    File { path: String, message: String },
    #[error(transparent)]
    Io(#[from] karhutla_io::IoError),
}
