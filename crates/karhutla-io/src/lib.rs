//! File readers and writers for karhutla.
mod firms;
#[cfg(feature = "flatgeobuf")]
mod flatgeobuf;
mod geotiff;
#[cfg(feature = "parquet")]
mod parquet;
mod write;

pub use firms::{read_firms, read_firms_from};
#[cfg(feature = "flatgeobuf")]
pub use flatgeobuf::write_footprints_flatgeobuf;
pub use geotiff::{burned_hectares, visit_window, FloatRaster, Raster};
#[cfg(feature = "parquet")]
pub use parquet::write_footprints_parquet;
pub use write::{write_catalog, InputHash, Manifest};

/// Errors carry the file name only, never the full path.
#[derive(Debug, thiserror::Error)]
pub enum IoError {
    #[error("{path}: {message}")]
    Io { path: String, message: String },
    #[error("{path}: missing column `{column}`")]
    MissingColumn { path: String, column: String },
    #[error("{path}: line {line}, column `{column}`: {message}")]
    Row {
        path: String,
        line: u64,
        column: String,
        message: String,
    },
    #[error("{path}: {message}")]
    Raster { path: String, message: String },
}

pub(crate) fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
