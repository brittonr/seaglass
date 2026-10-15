// src/utils/table_operations.rs
//! Functional core: data table operations (filtering, sorting, validation)
//! Extracted from UI components to enable unit testing

use polars::prelude::*;
use std::collections::HashMap;
use std::fmt::Display;

const NULL_OR_EMPTY_DISPLAY_VALUE: &str = "—";
const NULL_STRING_VALUE: &str = "null";
const FRACTIONAL_NUMBER_PRECISION: usize = 2;

#[derive(Debug, Clone)]
pub struct DataFrameInfo {
    pub rows: u32,
    pub columns: u32,
    pub column_names: Vec<String>,
    pub column_types: Vec<String>,
}

impl DataFrameInfo {
    /// Build backend-neutral DataFrame metadata from explicit facts.
    pub fn from_backend_neutral_facts(
        rows: u32,
        column_names: Vec<String>,
        column_types: Vec<String>,
    ) -> Result<Self, DataFrameError> {
        if column_names.is_empty() {
            return Err(DataFrameError::NoColumns);
        }
        if rows == 0 {
            return Err(DataFrameError::NoRows);
        }
        if column_names.len() != column_types.len() {
            return Err(DataFrameError::SchemaMismatch {
                column_names: column_names.len(),
                column_types: column_types.len(),
            });
        }

        Ok(Self {
            rows,
            columns: size_to_u32(column_names.len(), "column count"),
            column_names,
            column_types,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ColumnDataType {
    Text,
    Integer,
    Decimal,
    Boolean,
    Date,
    DateTime,
    Other(String),
}

impl ColumnDataType {
    pub fn from_polars(dtype: &DataType) -> Self {
        match dtype {
            DataType::String => Self::Text,
            DataType::Int8
            | DataType::Int16
            | DataType::Int32
            | DataType::Int64
            | DataType::Int128
            | DataType::UInt8
            | DataType::UInt16
            | DataType::UInt32
            | DataType::UInt64
            | DataType::UInt128 => Self::Integer,
            DataType::Float32 | DataType::Float64 => Self::Decimal,
            DataType::Boolean => Self::Boolean,
            DataType::Date => Self::Date,
            DataType::Datetime(_, _) => Self::DateTime,
            other => Self::Other(format!("{other:?}")),
        }
    }

    pub fn validation_name(&self) -> &str {
        match self {
            Self::Text => "String",
            Self::Integer => "Integer",
            Self::Decimal => "Decimal",
            Self::Boolean => "Boolean",
            Self::Date => "Date",
            Self::DateTime => "DateTime",
            Self::Other(name) => name.as_str(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum DataFrameError {
    NoRows,
    NoColumns,
    InvalidColumn(String),
    InvalidRowLimit {
        maximum_rows: usize,
        height: usize,
    },
    SchemaMismatch {
        column_names: usize,
        column_types: usize,
    },
}

impl Display for DataFrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DataFrameError::NoRows => write!(f, "DataFrame has no rows"),
            DataFrameError::NoColumns => write!(f, "DataFrame has no columns"),
            DataFrameError::InvalidColumn(col) => write!(f, "Invalid column: {col}"),
            DataFrameError::InvalidRowLimit {
                maximum_rows,
                height,
            } => {
                write!(
                    f,
                    "row maximum {maximum_rows} exceeds DataFrame height {height}"
                )
            }
            DataFrameError::SchemaMismatch {
                column_names,
                column_types,
            } => write!(
                f,
                "DataFrame schema mismatch: {column_names} column names for {column_types} column types"
            ),
        }
    }
}

impl std::error::Error for DataFrameError {}

/// Validates a DataFrame and returns its metadata
pub fn validate_dataframe(df: &DataFrame) -> Result<DataFrameInfo, DataFrameError> {
    let width = df.width();
    if width == 0 {
        return Err(DataFrameError::NoColumns);
    }

    let height = df.height();
    if height == 0 {
        return Err(DataFrameError::NoRows);
    }

    let column_names = df
        .get_column_names()
        .iter()
        .map(|&s| s.to_string())
        .collect::<Vec<_>>();
    let column_types = df
        .dtypes()
        .iter()
        .map(|dt| format!("{dt:?}"))
        .collect::<Vec<_>>();

    debug_assert_eq!(
        column_names.len(),
        width,
        "column names should match dataframe width"
    );
    debug_assert_eq!(
        column_types.len(),
        width,
        "column types should match dataframe width"
    );

    DataFrameInfo::from_backend_neutral_facts(
        size_to_u32(height, "row count"),
        column_names,
        column_types,
    )
}

/// Adapter-owned conversion from a DataFrame schema to backend-neutral column type DTOs.
pub fn dataframe_column_type_map(df: &DataFrame) -> HashMap<String, ColumnDataType> {
    df.columns()
        .iter()
        .map(|column| {
            (
                column.name().to_string(),
                ColumnDataType::from_polars(column.dtype()),
            )
        })
        .collect()
}

/// Selects which DataFrame to display (prefers output over input)
pub fn select_display_dataframe<'a>(
    output_df: Option<&'a DataFrame>,
    input_df: Option<&'a DataFrame>,
) -> Option<&'a DataFrame> {
    output_df.or(input_df)
}

/// Formats a cell value based on its type
pub fn format_cell_value(value: &str, column_type: Option<&DataType>) -> String {
    debug_assert!(
        !value.contains('\0'),
        "cell values should not contain NUL bytes"
    );

    if value == NULL_STRING_VALUE || value.is_empty() {
        return NULL_OR_EMPTY_DISPLAY_VALUE.to_string();
    }

    match column_type {
        Some(DataType::Float32) | Some(DataType::Float64) => {
            if let Ok(numeric_value) = value.parse::<f64>() {
                if numeric_value.fract() == 0.0 {
                    format!("{numeric_value:.0}")
                } else {
                    format!(
                        "{numeric_value:.precision$}",
                        precision = FRACTIONAL_NUMBER_PRECISION
                    )
                }
            } else {
                value.to_string()
            }
        }
        Some(DataType::Boolean) => match value {
            "true" => "✓".to_string(),
            "false" => "✗".to_string(),
            _ => value.to_string(),
        },
        Some(DataType::Date) | Some(DataType::Datetime(_, _)) => value.to_string(),
        None | Some(_) => value.to_string(),
    }
}

/// Gets a sample of rows from a DataFrame for preview
pub fn get_dataframe_sample(
    df: &DataFrame,
    max_rows_count: u32,
) -> Result<Vec<Vec<String>>, DataFrameError> {
    if df.height() == 0 {
        return Err(DataFrameError::NoRows);
    }

    let max_sample_rows = match usize::try_from(max_rows_count) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    };
    let sample_row_count = df.height().min(max_sample_rows);
    debug_assert!(
        sample_row_count <= df.height(),
        "sample size should not exceed dataframe height"
    );

    let mut rows = Vec::with_capacity(sample_row_count);
    for row_index in 0..sample_row_count {
        let mut row = Vec::with_capacity(df.width());
        for column in df.columns() {
            let value = column
                .get(row_index)
                .map(|cell_value| cleaned_cell_string(cell_value.to_string()))
                .unwrap_or_else(|_| NULL_STRING_VALUE.to_string());
            row.push(value);
        }
        rows.push(row);
    }

    debug_assert_eq!(
        rows.len(),
        sample_row_count,
        "sample output should match sample size"
    );
    Ok(rows)
}

/// Adapter-owned conversion from a DataFrame to display-ready column values.
pub fn dataframe_column_display_values(df: &DataFrame) -> Vec<Vec<String>> {
    match dataframe_column_display_values_for_rows(df, df.height()) {
        Ok(values) => values,
        Err(error) => {
            debug_assert!(
                false,
                "dataframe height should be a valid row limit: {error}"
            );
            Vec::new()
        }
    }
}

/// Adapter-owned conversion from a DataFrame to display-ready column values for a row limit.
pub fn dataframe_column_display_values_for_rows(
    df: &DataFrame,
    maximum_rows: usize,
) -> Result<Vec<Vec<String>>, DataFrameError> {
    if maximum_rows > df.height() {
        return Err(DataFrameError::InvalidRowLimit {
            maximum_rows,
            height: df.height(),
        });
    }

    let mut columns = Vec::with_capacity(df.width());
    for column in df.columns() {
        let mut values = Vec::with_capacity(maximum_rows);
        for row_index in 0..maximum_rows {
            let value = column
                .get(row_index)
                .map(|cell_value| cleaned_cell_string(cell_value.to_string()))
                .unwrap_or_else(|_| NULL_STRING_VALUE.to_string());
            values.push(value);
        }
        columns.push(values);
    }
    debug_assert_eq!(columns.len(), df.width());
    Ok(columns)
}

/// Calculates summary statistics for numeric columns
pub fn get_numeric_summary(df: &DataFrame) -> Vec<(String, f64, f64, f64)> {
    let mut summaries = Vec::with_capacity(df.width());

    for column in df.columns() {
        let dtype = column.dtype();
        if dtype.is_numeric() {
            if let Ok(numeric) = column.cast(&DataType::Float64) {
                if let Ok(series) = numeric.f64() {
                    let min = series.min().unwrap_or(0.0);
                    let max = series.max().unwrap_or(0.0);
                    let mean = series.mean().unwrap_or(0.0);
                    summaries.push((column.name().to_string(), min, max, mean));
                }
            }
        }
    }

    summaries
}

include!("operations/filter.rs");

/// Explicit owner exports for table filter and sort operations.
///
/// The parent `table_operations` module remains the compatibility surface used
/// by existing callers. New internal callers that need to name table filtering
/// as its own responsibility can import through this owner module.
pub mod filter_owner {
    pub use super::{FilterCondition, filter_dataframe, get_unique_values, sort_dataframe};
}

#[cfg(test)]
mod tests {
    use super::{
        ColumnDataType, DataFrameError, DataFrameInfo, dataframe_column_display_values,
        dataframe_column_display_values_for_rows, dataframe_column_type_map, validate_dataframe,
    };
    use polars::prelude::{Column, DataFrame, DataType};

    const FIRST_COLUMN_INDEX: usize = 0;
    const SECOND_COLUMN_INDEX: usize = 1;
    const FIRST_ROW_INDEX: usize = 0;
    const SECOND_ROW_INDEX: usize = 1;
    const ROW_COUNT: usize = 2;
    const COLUMN_COUNT: usize = 2;
    const SINGLE_COLUMN_TYPE_COUNT: usize = 1;
    const EMPTY_ROW_COUNT: usize = 0;
    const INVALID_ROW_LIMIT: usize = 3;
    const NAME_COLUMN: &str = "name";
    const SCORE_COLUMN: &str = "score";
    const FIRST_NAME: &str = "Alice";
    const SECOND_NAME: &str = "Bob";
    const FIRST_SCORE: i64 = 7;
    const SECOND_SCORE: i64 = 11;
    const STRING_COLUMN_TYPE: &str = "String";
    const INTEGER_COLUMN_TYPE: &str = "Int64";
    const UNKNOWN_COLUMN_TYPE: &str = "Null";

    fn table_fixture() -> DataFrame {
        DataFrame::new(
            ROW_COUNT,
            vec![
                Column::new(NAME_COLUMN.into(), &[FIRST_NAME, SECOND_NAME]),
                Column::new(SCORE_COLUMN.into(), &[FIRST_SCORE, SECOND_SCORE]),
            ],
        )
        .expect("table fixture should be valid")
    }

    fn empty_rows_fixture() -> DataFrame {
        DataFrame::new(
            EMPTY_ROW_COUNT,
            vec![Column::new(NAME_COLUMN.into(), Vec::<&str>::new())],
        )
        .expect("empty-row fixture should keep its schema")
    }

    #[test]
    fn column_data_type_maps_polars_text_dtype() {
        let result = ColumnDataType::from_polars(&DataType::String);

        assert_eq!(result, ColumnDataType::Text);
        assert_eq!(result.validation_name(), STRING_COLUMN_TYPE);
    }

    #[test]
    fn column_data_type_maps_wide_integer_dtypes() {
        assert_eq!(
            ColumnDataType::from_polars(&DataType::Int128),
            ColumnDataType::Integer
        );
        assert_eq!(
            ColumnDataType::from_polars(&DataType::UInt128),
            ColumnDataType::Integer
        );
    }

    #[test]
    fn column_data_type_preserves_unknown_dtype_name() {
        let result = ColumnDataType::from_polars(&DataType::Null);

        assert_eq!(
            result,
            ColumnDataType::Other(UNKNOWN_COLUMN_TYPE.to_string())
        );
        assert_eq!(result.validation_name(), UNKNOWN_COLUMN_TYPE);
    }

    #[test]
    fn dataframe_column_type_map_accepts_valid_schema() {
        let frame = table_fixture();

        let result = dataframe_column_type_map(&frame);

        assert_eq!(result.len(), COLUMN_COUNT);
        assert_eq!(result.get(NAME_COLUMN), Some(&ColumnDataType::Text));
        assert_eq!(result.get(SCORE_COLUMN), Some(&ColumnDataType::Integer));
    }

    #[test]
    fn dataframe_column_type_map_accepts_empty_schema() {
        let frame = DataFrame::empty();

        let result = dataframe_column_type_map(&frame);

        assert!(result.is_empty());
    }

    #[test]
    fn dataframe_info_from_backend_neutral_facts_reports_counts_without_polars() {
        let info = DataFrameInfo::from_backend_neutral_facts(
            u32::try_from(ROW_COUNT).expect("row count fits u32"),
            vec![NAME_COLUMN.to_string(), SCORE_COLUMN.to_string()],
            vec![
                STRING_COLUMN_TYPE.to_string(),
                INTEGER_COLUMN_TYPE.to_string(),
            ],
        )
        .expect("backend-neutral facts are valid");

        assert_eq!(
            info.rows,
            u32::try_from(ROW_COUNT).expect("row count fits u32")
        );
        assert_eq!(
            info.columns,
            u32::try_from(COLUMN_COUNT).expect("column count fits u32")
        );
        assert_eq!(info.column_names, vec![NAME_COLUMN, SCORE_COLUMN]);
        assert_eq!(info.column_types.len(), COLUMN_COUNT);
    }

    #[test]
    fn dataframe_info_from_backend_neutral_facts_rejects_empty_rows_without_polars() {
        let error = DataFrameInfo::from_backend_neutral_facts(
            u32::try_from(EMPTY_ROW_COUNT).expect("empty row count fits u32"),
            vec![NAME_COLUMN.to_string()],
            vec![STRING_COLUMN_TYPE.to_string()],
        )
        .expect_err("empty rows should fail");

        assert_eq!(error, DataFrameError::NoRows);
    }

    #[test]
    fn dataframe_info_from_backend_neutral_facts_rejects_schema_mismatch_without_polars() {
        let error = DataFrameInfo::from_backend_neutral_facts(
            u32::try_from(ROW_COUNT).expect("row count fits u32"),
            vec![NAME_COLUMN.to_string(), SCORE_COLUMN.to_string()],
            vec![STRING_COLUMN_TYPE.to_string()],
        )
        .expect_err("schema mismatch should fail");

        assert_eq!(
            error,
            DataFrameError::SchemaMismatch {
                column_names: COLUMN_COUNT,
                column_types: SINGLE_COLUMN_TYPE_COUNT,
            },
        );
    }

    #[test]
    fn validate_dataframe_reports_backend_neutral_info() {
        let dataframe = table_fixture();

        let info = validate_dataframe(&dataframe).expect("fixture has rows and columns");

        assert_eq!(
            info.rows,
            u32::try_from(ROW_COUNT).expect("row count fits u32")
        );
        assert_eq!(
            info.columns,
            u32::try_from(COLUMN_COUNT).expect("column count fits u32")
        );
        assert_eq!(info.column_names, vec![NAME_COLUMN, SCORE_COLUMN]);
        assert_eq!(info.column_types.len(), COLUMN_COUNT);
    }

    #[test]
    fn validate_dataframe_rejects_empty_rows_with_schema() {
        let dataframe = empty_rows_fixture();

        let error = validate_dataframe(&dataframe).expect_err("empty rows should fail");

        assert_eq!(error, DataFrameError::NoRows);
    }

    #[test]
    fn dataframe_column_display_values_strips_string_quotes() {
        let dataframe = table_fixture();

        let columns = dataframe_column_display_values(&dataframe);

        assert_eq!(columns.len(), COLUMN_COUNT);
        assert_eq!(columns[FIRST_COLUMN_INDEX][FIRST_ROW_INDEX], FIRST_NAME);
        assert_eq!(columns[FIRST_COLUMN_INDEX][SECOND_ROW_INDEX], SECOND_NAME);
        assert_eq!(
            columns[SECOND_COLUMN_INDEX][FIRST_ROW_INDEX],
            FIRST_SCORE.to_string()
        );
        assert_eq!(
            columns[SECOND_COLUMN_INDEX][SECOND_ROW_INDEX],
            SECOND_SCORE.to_string()
        );
    }

    #[test]
    fn dataframe_column_display_values_handles_empty_dataframe() {
        let dataframe = DataFrame::empty();

        let columns = dataframe_column_display_values(&dataframe);

        assert!(columns.is_empty());
    }

    #[test]
    fn dataframe_column_display_values_rejects_out_of_bounds_row_limit() {
        let dataframe = table_fixture();

        let error = dataframe_column_display_values_for_rows(&dataframe, INVALID_ROW_LIMIT)
            .expect_err("row limits beyond dataframe height should fail");

        assert_eq!(
            error,
            DataFrameError::InvalidRowLimit {
                maximum_rows: INVALID_ROW_LIMIT,
                height: ROW_COUNT,
            },
        );
    }
}
