//! DataFrame display, extraction, and formatting services.

pub mod display;
pub mod extractor;
pub mod formatter;
mod polars_format_adapter;
pub mod profile;

pub use display::{DataFrameDisplayService, DisplayConfig};
pub use extractor::DataFrameExtractor;
pub use formatter::DataFrameFormatter;
pub use profile::{
    column_profiles_from_dataframe, column_profiles_from_runtime_table, DataFrameProfileError,
};
