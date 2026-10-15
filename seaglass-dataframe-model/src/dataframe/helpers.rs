//! Functional core: DataFrame column access helpers
//! DataFrame helper utilities to reduce column access duplication
//!
//! This module provides standardized DataFrame column access patterns to eliminate
//! the repetitive column access logic found across 15+ files in the codebase.

use polars::prelude::*;

/// Errors that can occur during DataFrame operations
#[derive(thiserror::Error, Debug)]
pub enum DataFrameError {
    #[error("Column '{name}' not found in DataFrame")]
    ColumnNotFound { name: String },

    #[error("Column '{name}' has wrong type. Expected {expected}, got {actual}")]
    WrongColumnType {
        name: String,
        expected: String,
        actual: String,
    },

    #[error("DataFrame is empty")]
    EmptyDataFrame,

    #[error("Column '{name}' contains null values")]
    NullValues { name: String },

    #[error("Polars operation failed: {0}")]
    Polars(#[from] PolarsError),
}

/// Extension trait for DataFrame to provide safe column access methods
pub trait DataFrameColumnExt {
    /// Safely get a column by name with detailed error information
    fn get_column_safe(&self, name: &str) -> Result<&Series, DataFrameError>;

    /// Get a numeric column (Int32, Int64, Float32, Float64)
    fn get_numeric_column(&self, name: &str) -> Result<&Series, DataFrameError>;

    /// Get a string column (Utf8)
    fn get_string_column(&self, name: &str) -> Result<&Series, DataFrameError>;

    /// Get a boolean column
    fn get_boolean_column(&self, name: &str) -> Result<&Series, DataFrameError>;

    /// Get column names as a vector of strings
    fn column_names_vec(&self) -> Vec<String>;

    /// Check if a column exists
    fn has_column(&self, name: &str) -> bool;

    /// Get column with type validation and conversion if needed
    fn get_column_as_type(
        &self,
        name: &str,
        expected_type: DataType,
    ) -> Result<Series, DataFrameError>;
}

impl DataFrameColumnExt for DataFrame {
    fn get_column_safe(&self, name: &str) -> Result<&Series, DataFrameError> {
        let column = self
            .column(name)
            .map_err(|_| DataFrameError::ColumnNotFound {
                name: name.to_string(),
            })?;
        Ok(column.as_materialized_series())
    }

    fn get_numeric_column(&self, name: &str) -> Result<&Series, DataFrameError> {
        let series = self.get_column_safe(name)?;

        match series.dtype() {
            DataType::Int8
            | DataType::Int16
            | DataType::Int32
            | DataType::Int64
            | DataType::Int128
            | DataType::UInt8
            | DataType::UInt16
            | DataType::UInt32
            | DataType::UInt64
            | DataType::UInt128
            | DataType::Float32
            | DataType::Float64 => Ok(series),
            actual => Err(DataFrameError::WrongColumnType {
                name: name.to_string(),
                expected: "numeric (int/float)".to_string(),
                actual: format!("{actual:?}"),
            }),
        }
    }

    fn get_string_column(&self, name: &str) -> Result<&Series, DataFrameError> {
        let series = self.get_column_safe(name)?;

        match series.dtype() {
            DataType::String => Ok(series),
            actual => Err(DataFrameError::WrongColumnType {
                name: name.to_string(),
                expected: "string (Utf8)".to_string(),
                actual: format!("{actual:?}"),
            }),
        }
    }

    fn get_boolean_column(&self, name: &str) -> Result<&Series, DataFrameError> {
        let series = self.get_column_safe(name)?;

        match series.dtype() {
            DataType::Boolean => Ok(series),
            actual => Err(DataFrameError::WrongColumnType {
                name: name.to_string(),
                expected: "boolean".to_string(),
                actual: format!("{actual:?}"),
            }),
        }
    }

    fn column_names_vec(&self) -> Vec<String> {
        self.get_column_names()
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn has_column(&self, name: &str) -> bool {
        self.get_column_names()
            .iter()
            .any(|column_name| column_name.as_str() == name)
    }

    fn get_column_as_type(
        &self,
        name: &str,
        expected_type: DataType,
    ) -> Result<Series, DataFrameError> {
        let series = self.get_column_safe(name)?;

        if series.dtype() == &expected_type {
            Ok(series.clone())
        } else {
            // Attempt type conversion
            series
                .cast(&expected_type)
                .map_err(|e| DataFrameError::WrongColumnType {
                    name: name.to_string(),
                    expected: format!("{expected_type:?}"),
                    actual: format!("{:?} (conversion failed: {})", series.dtype(), e),
                })
        }
    }
}

/// Validate that a column exists in a DataFrame schema.
pub fn validate_column_exists(column_name: &str, df: &DataFrame) -> Result<(), DataFrameError> {
    if df.has_column(column_name) {
        Ok(())
    } else {
        Err(DataFrameError::ColumnNotFound {
            name: column_name.to_string(),
        })
    }
}

/// Utility functions for common DataFrame operations
pub struct DataFrameUtils;

impl DataFrameUtils {
    /// Validate that all required columns exist in the DataFrame
    pub fn validate_required_columns(
        df: &DataFrame,
        required_columns: &[&str],
    ) -> Result<(), DataFrameError> {
        for &column_name in required_columns {
            df.get_column_safe(column_name)?;
        }
        Ok(())
    }

    /// Get column statistics for numeric columns
    pub fn get_numeric_column_stats(
        df: &DataFrame,
        column_name: &str,
    ) -> Result<ColumnStats, DataFrameError> {
        let series = df.get_numeric_column(column_name)?;

        let mean = series.mean().unwrap_or(f64::NAN);
        let std = series.std(1).unwrap_or(f64::NAN);
        let min = series
            .min::<f64>()
            .unwrap_or(Some(f64::NAN))
            .unwrap_or(f64::NAN);
        let max = series
            .max::<f64>()
            .unwrap_or(Some(f64::NAN))
            .unwrap_or(f64::NAN);
        let null_count = series.null_count();

        Ok(ColumnStats {
            column_name: column_name.to_string(),
            mean,
            std_dev: std,
            min,
            max,
            null_count: null_count as u32,
            total_count: series.len() as u32,
        })
    }

    /// Get unique value count for a column
    pub fn get_unique_count(df: &DataFrame, column_name: &str) -> Result<u32, DataFrameError> {
        let series = df.get_column_safe(column_name)?;
        series
            .n_unique()
            .map_err(DataFrameError::Polars)
            .map(|count| count as u32)
    }

    /// Check if a column has null values
    pub fn has_null_values(df: &DataFrame, column_name: &str) -> Result<bool, DataFrameError> {
        let series = df.get_column_safe(column_name)?;
        Ok(series.null_count() > 0)
    }

    /// Get column data type as string for UI display
    pub fn get_column_type_display(
        df: &DataFrame,
        column_name: &str,
    ) -> Result<String, DataFrameError> {
        let series = df.get_column_safe(column_name)?;
        Ok(match series.dtype() {
            DataType::Int8
            | DataType::Int16
            | DataType::Int32
            | DataType::Int64
            | DataType::Int128 => "Integer".to_string(),
            DataType::UInt8
            | DataType::UInt16
            | DataType::UInt32
            | DataType::UInt64
            | DataType::UInt128 => "Integer".to_string(),
            DataType::Float32 | DataType::Float64 => "Float".to_string(),
            DataType::Boolean => "Boolean".to_string(),
            DataType::String => "Text".to_string(),
            DataType::Date => "Date".to_string(),
            DataType::Datetime(_, _) => "DateTime".to_string(),
            other => format!("{other:?}"),
        })
    }
}

/// Column statistics structure
#[derive(Debug, Clone)]
pub struct ColumnStats {
    pub column_name: String,
    pub mean: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
    pub null_count: u32,
    pub total_count: u32,
}

impl ColumnStats {
    /// Get the percentage of null values
    pub fn null_percentage(&self) -> f64 {
        if self.total_count == 0 {
            0.0
        } else {
            (self.null_count as f64 / self.total_count as f64) * 100.0
        }
    }

    /// Check if the column has significant null values (>5%)
    pub fn has_significant_nulls(&self) -> bool {
        self.null_percentage() > 5.0
    }
}

#[cfg(test)]
mod tests {
    use super::{DataFrameError, validate_column_exists};
    use polars::df;

    #[test]
    fn validate_column_exists_accepts_present_column() {
        let dataframe = df!("name" => &["ada", "grace"]).unwrap();

        let result = validate_column_exists("name", &dataframe);

        assert!(result.is_ok());
    }

    #[test]
    fn validate_column_exists_rejects_missing_column() {
        let dataframe = df!("name" => &["ada", "grace"]).unwrap();

        let error = validate_column_exists("age", &dataframe).unwrap_err();

        assert!(matches!(
            error,
            DataFrameError::ColumnNotFound { name } if name == "age"
        ));
    }
}
