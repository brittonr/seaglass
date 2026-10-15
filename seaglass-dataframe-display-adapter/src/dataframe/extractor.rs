#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "the public extractor name preserves the existing caller contract during services retirement"
    )
)]

//! DataFrame data extraction functionality
//!
//! Functional core: pure data extraction from DataFrames.

use polars::prelude::*;

/// Service for extracting data from DataFrames
pub struct DataFrameExtractor;

impl DataFrameExtractor {
    pub fn new() -> Self {
        Self
    }

    /// Extract a subset of rows and columns from a DataFrame
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "subset extraction uses direct DataFrame row counts and Vec-backed columns"
        )
    )]
    pub fn extract_subset(
        &self,
        df: &DataFrame,
        max_rows: usize,
        columns: Option<Vec<String>>,
    ) -> DataFrame {
        let mut result = df.clone();

        // Limit rows
        if df.height() > max_rows {
            result = result.head(Some(max_rows));
        }

        // Select specific columns if provided
        if let Some(cols) = columns {
            let selected_cols: Vec<_> = cols
                .iter()
                .filter_map(|name| df.column(name).ok())
                .cloned()
                .collect();

            if !selected_cols.is_empty() {
                let height = selected_cols.first().map(|col| col.len()).unwrap_or(0);
                result = DataFrame::new(height, selected_cols).unwrap_or(result);
            }
        }

        result
    }

    /// Get a single column as a Series
    pub fn get_column(&self, df: &DataFrame, column_name: &str) -> Option<Series> {
        df.column(column_name)
            .ok()
            .map(|col| col.as_materialized_series().clone())
    }

    /// Get a single row as a vector of values
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "row extraction indexes directly into the DataFrame row set"
        )
    )]
    pub fn get_row<'a>(&self, df: &'a DataFrame, row_index: usize) -> Option<Vec<AnyValue<'a>>> {
        if row_index >= df.height() {
            return None;
        }

        Some(
            df.columns()
                .iter()
                .filter_map(|col| col.get(row_index).ok())
                .collect(),
        )
    }

    /// Get a single cell value
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "cell lookup uses a direct DataFrame row index"
        )
    )]
    pub fn get_cell<'a>(
        &self,
        df: &'a DataFrame,
        row: usize,
        column: &str,
    ) -> Option<AnyValue<'a>> {
        df.column(column).ok().and_then(|col| col.get(row).ok())
    }

    /// Extract column names
    pub fn get_column_names(&self, df: &DataFrame) -> Vec<String> {
        df.get_column_names()
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    /// Extract data types for each column
    pub fn get_column_types(&self, df: &DataFrame) -> Vec<(String, DataType)> {
        df.columns()
            .iter()
            .map(|col| (col.name().to_string(), col.dtype().clone()))
            .collect()
    }

    /// Get DataFrame shape (rows, columns)
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "shape mirrors the DataFrame's native usize dimensions"
        )
    )]
    pub fn get_shape(&self, df: &DataFrame) -> (usize, usize) {
        df.shape()
    }

    /// Check if DataFrame is empty
    pub fn is_empty(&self, df: &DataFrame) -> bool {
        df.height() == 0
    }
}

impl Default for DataFrameExtractor {
    fn default() -> Self {
        Self::new()
    }
}
