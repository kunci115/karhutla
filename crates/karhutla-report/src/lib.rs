//! Fire history of one area: a polygon and an event catalog in, one report out.
//! No file I/O and no threads live here, so the crate also builds for the web.
//!
//! The report is the contract for interfaces: serialise [`AreaReport`] to JSON
//! and check its `schema` field.
mod area;
mod report;

pub use area::Area;
pub use report::{
    area_report, burn_years, data_gaps, peat_info, return_value, AreaInfo, AreaReport, BurnedInfo,
    CellYears, DataGap, EventRow, PeatInfo, Record, ReturnPeriod, Summary, YearRow, SCHEMA,
};

#[derive(Debug, thiserror::Error)]
pub enum ReportError {
    #[error("{0}")]
    Data(String),
}
