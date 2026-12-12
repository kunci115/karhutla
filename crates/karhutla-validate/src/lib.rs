//! Compare fire events with reference data.
mod reference;
mod report;
mod segmentation;
mod spatial;

pub use reference::{read_reference, RefPixel};
pub use report::{build_report, read_points, Point, Points, Report, ReportInput, Segmentation};
pub use segmentation::{
    best, match_detections, score_segmentation, sweep, SegmentationScore, SweepRow,
};
pub use spatial::{burned_fraction, patches, score_spatial, size_class, SpatialScore};

#[derive(Debug, thiserror::Error)]
pub enum ValidateError {
    #[error("{path}: {message}")]
    File { path: String, message: String },
    #[error(transparent)]
    Io(#[from] karhutla_io::IoError),
}
