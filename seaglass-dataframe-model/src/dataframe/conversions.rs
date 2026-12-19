//! DataFrame format conversion utilities.
//!
//! This module owns Polars-backed conversions that are shared by callers which
//! explicitly opt into the DataFrame model crate.

use polars::prelude::*;
use polars_io::SerWriter;
use seaglass_platform_core::download::payload::{CsvFormulaPolicy, Exported};

const DEFAULT_CSV_DELIMITER: u8 = b',';
const NAN_DISPLAY_VALUE: &str = "NaN";
const POSITIVE_INFINITY_DISPLAY_VALUE: &str = "Inf";
const NEGATIVE_INFINITY_DISPLAY_VALUE: &str = "-Inf";
const NULL_DISPLAY_VALUE: &str = "null";
const SECONDS_PER_MILLISECOND: i64 = 1_000;
const SECONDS_PER_MICROSECOND: i64 = 1_000_000;
const SECONDS_PER_NANOSECOND: i64 = 1_000_000_000;
const SUBSECOND_NANOS_ZERO: u32 = 0;

/// Errors produced by DataFrame conversion helpers.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum DataFrameConversionError {
    #[error("DataFrame type mismatch: {0}")]
    TypeMismatch(String),
    #[error("DataFrame transformation failed: {0}")]
    Transformation(String),
    #[error("DataFrame page out of range: {0}")]
    PageOutOfRange(String),
    #[error("DataFrame schema mismatch: {0}")]
    SchemaMismatch(String),
    #[error("DataFrame serialization failed: {0}")]
    Serialization(String),
}

/// Standard result type for DataFrame conversion helpers.
pub type DataFrameConversionResult<T> = Result<T, DataFrameConversionError>;

/// Row object with deterministic insertion-order JSON serialization.
pub type RowMap = serde_json::Map<String, serde_json::Value>;

/// Common DataFrame conversion trait.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "pagination mirrors Polars/DataFrame row indexes and legacy facade API"
    )
)]
/// Explicit pagination facts for DataFrame slicing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub page_index: usize,
    pub rows_per_page: usize,
}

pub trait DataFrameConversions {
    /// Convert DataFrame to a vector of row maps for JSON serialization.
    ///
    /// Keys are inserted in DataFrame column order so serde_json emits stable
    /// sample-row objects for agent/MCP artifacts.
    fn to_row_maps(&self) -> DataFrameConversionResult<Vec<RowMap>>;

    /// Convert DataFrame to a simple row/column structure.
    fn to_table_rows(&self) -> DataFrameConversionResult<Vec<Vec<String>>>;

    /// Extract column names with their data types.
    fn column_info(&self) -> Vec<(String, DataType)>;

    /// Get a paginated subset of the DataFrame.
    fn get_page(&self, request: PageRequest) -> DataFrameConversionResult<DataFrame>;

    /// Serialize CSV with a custom delimiter and return its formula policy.
    fn to_csv_export(&self, separator_ascii: u8) -> DataFrameConversionResult<Exported<String>>;
}

impl DataFrameConversions for DataFrame {
    fn to_row_maps(&self) -> DataFrameConversionResult<Vec<RowMap>> {
        let mut rows = Vec::with_capacity(self.height());
        let columns = self.columns();
        let column_names = self.get_column_names();

        for row_index in 0..self.height() {
            let mut row_map = RowMap::with_capacity(column_names.len());

            for (column, column_name) in columns.iter().zip(column_names.iter()) {
                let value = column_value_to_json(column, row_index)?;
                row_map.insert(column_name.to_string(), value);
            }

            rows.push(row_map);
        }

        Ok(rows)
    }

    fn to_table_rows(&self) -> DataFrameConversionResult<Vec<Vec<String>>> {
        let mut rows = Vec::with_capacity(self.height());

        for row_index in 0..self.height() {
            let mut row = Vec::with_capacity(self.width());

            for column in self.columns() {
                let value = column.get(row_index).map_err(|e| {
                    DataFrameConversionError::Transformation(format!(
                        "Failed to get cell value: {e}"
                    ))
                })?;

                row.push(format_any_value(&value));
            }

            rows.push(row);
        }

        Ok(rows)
    }

    fn column_info(&self) -> Vec<(String, DataType)> {
        self.columns()
            .iter()
            .zip(self.get_column_names())
            .map(|(col, name)| (name.to_string(), col.dtype().clone()))
            .collect()
    }

    fn get_page(&self, request: PageRequest) -> DataFrameConversionResult<DataFrame> {
        if self.height() == 0 {
            return Ok(self.clone());
        }

        let total_rows = self.height();
        let Some(start_row) = request.page_index.checked_mul(request.rows_per_page) else {
            return Err(DataFrameConversionError::PageOutOfRange(format!(
                "Page {} offset overflowed (total rows: {total_rows})",
                request.page_index
            )));
        };

        if start_row >= total_rows {
            return Err(DataFrameConversionError::PageOutOfRange(format!(
                "Page {} is out of range (total rows: {total_rows})",
                request.page_index
            )));
        }

        let end_row = start_row
            .saturating_add(request.rows_per_page)
            .min(total_rows);
        debug_assert!(end_row >= start_row, "clamped end must be >= start");
        let slice_row_count = end_row.saturating_sub(start_row);
        let page_start_row = i64::try_from(start_row).map_err(|e| {
            DataFrameConversionError::Transformation(format!(
                "Page start index does not fit Polars slice offset: {e}"
            ))
        })?;

        Ok(self.slice(page_start_row, slice_row_count))
    }

    fn to_csv_export(&self, separator_ascii: u8) -> DataFrameConversionResult<Exported<String>> {
        let mut buffer = Vec::new();
        let mut write_df =
            crate::csv_formula::apply_csv_formula_policy(self, CsvFormulaPolicy::Escape)
                .map_err(|error| DataFrameConversionError::Serialization(error.to_string()))?;
        let mut writer =
            polars_io::csv::write::CsvWriter::new(&mut buffer).with_separator(separator_ascii);
        writer.finish(&mut write_df).map_err(|e| {
            DataFrameConversionError::Serialization(format!("CSV serialization failed: {e}"))
        })?;

        String::from_utf8(buffer)
            .map(|content| Exported::csv(content, CsvFormulaPolicy::Escape))
            .map_err(|e| {
                DataFrameConversionError::Transformation(format!(
                    "Failed to convert CSV to string: {e}"
                ))
            })
    }
}

fn column_value_to_json(
    column: &Column,
    row_index: usize,
) -> DataFrameConversionResult<serde_json::Value> {
    debug_assert!(
        row_index < column.len(),
        "row_index must be within column bounds"
    );
    let value = match column.dtype() {
        DataType::Boolean => column
            .bool()
            .map_err(type_mismatch)?
            .get(row_index)
            .map(serde_json::Value::Bool)
            .unwrap_or(serde_json::Value::Null),
        DataType::Int32 => column
            .i32()
            .map_err(type_mismatch)?
            .get(row_index)
            .map(|value| serde_json::Value::Number(value.into()))
            .unwrap_or(serde_json::Value::Null),
        DataType::Int64 => column
            .i64()
            .map_err(type_mismatch)?
            .get(row_index)
            .map(|value| serde_json::Value::Number(value.into()))
            .unwrap_or(serde_json::Value::Null),
        DataType::Float32 => {
            return float_to_json(
                column
                    .f32()
                    .map_err(type_mismatch)?
                    .get(row_index)
                    .map(f64::from),
            );
        }
        DataType::Float64 => {
            return float_to_json(column.f64().map_err(type_mismatch)?.get(row_index));
        }
        DataType::String => column
            .str()
            .map_err(type_mismatch)?
            .get(row_index)
            .map(|value| serde_json::Value::String(value.to_string()))
            .unwrap_or(serde_json::Value::Null),
        _ => {
            return column
                .get(row_index)
                .map(|value| serde_json::Value::String(format!("{value:?}")))
                .map_err(|e| {
                    DataFrameConversionError::TypeMismatch(format!("Failed to get value: {e}"))
                });
        }
    };
    Ok(value)
}

fn float_to_json(value: Option<f64>) -> DataFrameConversionResult<serde_json::Value> {
    Ok(value
        .and_then(serde_json::Number::from_f64)
        .map(serde_json::Value::Number)
        .unwrap_or(serde_json::Value::Null))
}

fn type_mismatch(error: PolarsError) -> DataFrameConversionError {
    DataFrameConversionError::TypeMismatch(error.to_string())
}

/// Format any Polars value to a display string.
fn format_any_value(value: &AnyValue<'_>) -> String {
    match value {
        AnyValue::Null => NULL_DISPLAY_VALUE.to_string(),
        AnyValue::Boolean(value) => value.to_string(),
        AnyValue::String(value) => value.to_string(),
        AnyValue::Int8(value) => value.to_string(),
        AnyValue::Int16(value) => value.to_string(),
        AnyValue::Int32(value) => value.to_string(),
        AnyValue::Int64(value) => value.to_string(),
        AnyValue::UInt8(value) => value.to_string(),
        AnyValue::UInt16(value) => value.to_string(),
        AnyValue::UInt32(value) => value.to_string(),
        AnyValue::UInt64(value) => value.to_string(),
        AnyValue::Float32(value) => format_float(f64::from(*value)),
        AnyValue::Float64(value) => format_float(*value),
        AnyValue::Date(days_from_ce) => format_date(*days_from_ce),
        AnyValue::Datetime(timestamp, unit, _) => format_datetime(*timestamp, *unit),
        _ => format!("{value:?}"),
    }
}

fn format_date(days_from_ce: i32) -> String {
    let epoch_date = chrono::DateTime::<chrono::Utc>::UNIX_EPOCH.date_naive();
    let date = chrono::NaiveDate::from_num_days_from_ce_opt(days_from_ce).unwrap_or(epoch_date);
    date.format("%Y-%m-%d").to_string()
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "Chrono timestamp conversion and formatting are runtime-only APIs"
    )
)]
fn format_datetime(timestamp: i64, unit: TimeUnit) -> String {
    let timestamp_seconds = match unit {
        TimeUnit::Nanoseconds => timestamp / SECONDS_PER_NANOSECOND,
        TimeUnit::Microseconds => timestamp / SECONDS_PER_MICROSECOND,
        TimeUnit::Milliseconds => timestamp / SECONDS_PER_MILLISECOND,
    };
    let epoch_datetime = chrono::DateTime::<chrono::Utc>::UNIX_EPOCH.naive_utc();
    let datetime = chrono::DateTime::from_timestamp(timestamp_seconds, SUBSECOND_NANOS_ZERO)
        .map(|datetime| datetime.naive_utc())
        .unwrap_or(epoch_datetime);
    datetime.format("%Y-%m-%d %H:%M:%S").to_string()
}

fn format_float(value: f64) -> String {
    if value.is_nan() {
        return NAN_DISPLAY_VALUE.to_string();
    }

    if !value.is_infinite() {
        return value.to_string();
    }

    if value.is_sign_positive() {
        return POSITIVE_INFINITY_DISPLAY_VALUE.to_string();
    }

    NEGATIVE_INFINITY_DISPLAY_VALUE.to_string()
}

include!("conversions/batch.rs");

#[cfg(test)]
mod csv_export_tests {
    use super::*;
    use polars::df;
    use polars_io::{
        SerReader,
        csv::read::{CsvParseOptions, CsvReadOptions},
    };

    #[test]
    fn public_csv_conversion_escapes_formulas_without_changing_typed_negatives() {
        let source = df!(
            "name" => ["=SUM(1,2)", "plain"],
            "number" => [-3_i64, 4_i64],
        )
        .expect("source frame");
        let csv = source.to_csv_export(b';').expect("CSV export");
        assert_eq!(csv.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
        let decoded = CsvReadOptions::default()
            .with_parse_options(CsvParseOptions::default().with_separator(b';'))
            .into_reader_with_file_handle(std::io::Cursor::new(csv.content))
            .finish()
            .expect("CSV should parse");
        assert_eq!(
            decoded
                .column("name")
                .expect("name")
                .str()
                .expect("text")
                .get(0),
            Some("'=SUM(1,2)"),
        );
        assert_eq!(
            decoded
                .column("name")
                .expect("name")
                .str()
                .expect("text")
                .get(1),
            Some("plain"),
        );
        assert_eq!(
            decoded
                .column("number")
                .expect("number")
                .i64()
                .expect("numeric")
                .get(0),
            Some(-3),
        );
        assert_eq!(
            source
                .column("name")
                .expect("source name")
                .str()
                .expect("text")
                .get(0),
            Some("=SUM(1,2)"),
        );
    }

    #[test]
    fn batch_csv_exports_keep_policy_and_data_per_frame() {
        let first = df!("name" => ["@lookup"]).expect("first frame");
        let second = df!("name" => ["plain"]).expect("second frame");
        let exports = BatchConverter::new()
            .to_csv_exports(&[first, second])
            .expect("batch CSV exports");
        let decoded = exports
            .into_iter()
            .map(|export| {
                assert_eq!(export.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
                CsvReadOptions::default()
                    .into_reader_with_file_handle(std::io::Cursor::new(export.content))
                    .finish()
                    .expect("CSV frame should decode")
            })
            .collect::<Vec<_>>();
        assert_eq!(
            decoded[0]
                .column("name")
                .expect("name")
                .str()
                .expect("text")
                .get(0),
            Some("'@lookup")
        );
        assert_eq!(
            decoded[1]
                .column("name")
                .expect("name")
                .str()
                .expect("text")
                .get(0),
            Some("plain")
        );
    }
}
