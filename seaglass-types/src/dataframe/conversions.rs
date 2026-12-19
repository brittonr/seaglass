//! Compatibility facade for DataFrame conversion utilities.
//!
//! The Polars-backed conversion core lives in `seaglass-dataframe-model`.
//! This module preserves the legacy `seaglass-types` import path and maps the
//! model crate's focused conversion errors into `CommonError`.
//!
//! Retirement status: staged compatibility facade. New production callers should
//! import `seaglass_dataframe_model::dataframe_conversions` directly unless they
//! explicitly need the legacy `CommonError` mapping.
//! Removal gate: keep this facade until downstream callers no longer depend on
//! the `seaglass_types::dataframe_conversions` path or its `CommonError` surface.

use crate::common_errors::{CommonError, DataError, FieldValidationError};
use polars::prelude::{DataFrame, DataType};
use seaglass_dataframe_model::dataframe_conversions as core;
use seaglass_platform_core::download::payload::Exported;

pub use core::{DataFrameConversionError, DataFrameConversionResult, RowMap};

/// Common DataFrame conversion trait using the legacy `CommonError` surface.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "compatibility facade keeps the legacy pagination index API"
    )
)]
pub trait DataFrameConversions {
    /// Convert DataFrame to a vector of row maps for JSON serialization.
    ///
    /// Keys follow DataFrame column order for deterministic artifact JSON.
    fn to_row_maps(&self) -> Result<Vec<RowMap>, CommonError>;

    /// Convert DataFrame to a simple row/column structure.
    fn to_table_rows(&self) -> Result<Vec<Vec<String>>, CommonError>;

    /// Extract column names with their data types.
    fn column_info(&self) -> Vec<(String, DataType)>;

    /// Get a paginated subset of the DataFrame.
    fn get_page(&self, page: usize, page_size: usize) -> Result<DataFrame, CommonError>;

    /// Serialize CSV with a custom delimiter and return its formula policy.
    fn to_csv_export(&self, delimiter: u8) -> Result<Exported<String>, CommonError>;
}

impl DataFrameConversions for DataFrame {
    fn to_row_maps(&self) -> Result<Vec<RowMap>, CommonError> {
        core::DataFrameConversions::to_row_maps(self).map_err(CommonError::from)
    }

    fn to_table_rows(&self) -> Result<Vec<Vec<String>>, CommonError> {
        core::DataFrameConversions::to_table_rows(self).map_err(CommonError::from)
    }

    fn column_info(&self) -> Vec<(String, DataType)> {
        core::DataFrameConversions::column_info(self)
    }

    fn get_page(&self, page: usize, page_size: usize) -> Result<DataFrame, CommonError> {
        core::DataFrameConversions::get_page(
            self,
            core::PageRequest {
                page_index: page,
                rows_per_page: page_size,
            },
        )
        .map_err(CommonError::from)
    }

    fn to_csv_export(&self, delimiter: u8) -> Result<Exported<String>, CommonError> {
        core::DataFrameConversions::to_csv_export(self, delimiter).map_err(CommonError::from)
    }
}

impl From<DataFrameConversionError> for CommonError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Rust trait implementations cannot be declared const on the pinned compiler"
        )
    )]
    fn from(error: DataFrameConversionError) -> Self {
        match error {
            DataFrameConversionError::TypeMismatch(message) => {
                Self::Data(DataError::TypeMismatch(message))
            }
            DataFrameConversionError::Transformation(message) => {
                Self::Data(DataError::TransformationError(message))
            }
            DataFrameConversionError::PageOutOfRange(message) => {
                Self::Validation(FieldValidationError::OutOfRange(message))
            }
            DataFrameConversionError::SchemaMismatch(message) => {
                Self::Data(DataError::ValidationError(message))
            }
            DataFrameConversionError::Serialization(message) => Self::Serialization(message),
        }
    }
}

/// Batch convert multiple DataFrames with the same schema.
pub struct BatchConverter {
    inner: core::BatchConverter,
}

impl Default for BatchConverter {
    fn default() -> Self {
        Self::new()
    }
}

impl BatchConverter {
    pub const fn new() -> Self {
        Self {
            inner: core::BatchConverter::new(),
        }
    }

    pub const fn with_delimiter(mut self, delimiter: u8) -> Self {
        self.inner = self.inner.with_delimiter(delimiter);
        self
    }

    /// Convert multiple DataFrames to CSV exports with formula-policy metadata.
    pub fn to_csv_exports(
        &self,
        dataframes: &[DataFrame],
    ) -> Result<Vec<Exported<String>>, CommonError> {
        self.inner
            .to_csv_exports(dataframes)
            .map_err(CommonError::from)
    }

    /// Validate that all DataFrames have the same schema.
    pub fn validate_schemas(dataframes: &[DataFrame]) -> Result<(), CommonError> {
        core::BatchConverter::validate_schemas(dataframes).map_err(CommonError::from)
    }
}
