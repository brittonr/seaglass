#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        tigerstyle::excessive_file_length,
        tigerstyle::non_trait_imports,
        tigerstyle::numeric_units,
        tigerstyle::path_segment_repetition,
        reason = "this adapter preserves the existing dataframe display API while isolating Polars from the pure display owner"
    )
)]

//! DataFrame display compatibility wrapper.
//!
//! Imperative shell: extracts Polars rows/columns and delegates display policy.

use crate::dataframe::polars_format_adapter::{
    UnsupportedValuePolicy, column_kind_from_dtype, display_value_from_any_value,
};
use polars::prelude::*;
use seaglass_display_model::dataframe_format::{
    DEFAULT_DATE_FORMAT, DEFAULT_DATETIME_FORMAT, DEFAULT_MAX_STRING_LENGTH,
    DEFAULT_NULL_REPRESENTATION, DEFAULT_PRECISION, DisplayFormatConfig, ValueFormatStyle,
    column_kind_label, format_value_lossy, plan_page_slice, plan_viewport_slice,
};
use serde::{Deserialize, Serialize};

const DEFAULT_DISPLAY_MAX_ROWS: usize = 100;
const DEFAULT_DISPLAY_MAX_COLS: usize = 20;

fn display_column_type(dtype: &DataType) -> &'static str {
    column_kind_label(column_kind_from_dtype(dtype))
}

fn display_format_config(config: &DisplayConfig) -> DisplayFormatConfig {
    DisplayFormatConfig {
        precision: config.precision,
        null_representation: DEFAULT_NULL_REPRESENTATION.to_string(),
        date_format: DEFAULT_DATE_FORMAT.to_string(),
        datetime_format: DEFAULT_DATETIME_FORMAT.to_string(),
        truncate_strings: config.truncate_strings,
        max_string_length: config.max_string_length,
    }
}

fn cached_table_format_config() -> DisplayFormatConfig {
    DisplayFormatConfig {
        precision: DEFAULT_PRECISION,
        null_representation: DEFAULT_NULL_REPRESENTATION.to_string(),
        date_format: DEFAULT_DATE_FORMAT.to_string(),
        datetime_format: DEFAULT_DATETIME_FORMAT.to_string(),
        truncate_strings: false,
        max_string_length: DEFAULT_MAX_STRING_LENGTH,
    }
}

fn format_cached_table_value(value: &AnyValue<'_>) -> String {
    let display_value = display_value_from_any_value(value, UnsupportedValuePolicy::Display);
    format_value_lossy(
        &display_value,
        &cached_table_format_config(),
        ValueFormatStyle::CachedTableCell,
    )
}

#[cfg(test)]
mod tests {
    use super::display_column_type;
    use polars::prelude::{DataType, TimeUnit};

    #[test]
    fn display_column_type_names_common_and_nested_dtypes() {
        let cases = [
            (DataType::String, "Text"),
            (DataType::Int64, "Integer"),
            (DataType::Int128, "Integer"),
            (DataType::UInt128, "Integer"),
            (DataType::Float64, "Decimal"),
            (DataType::Date, "Date"),
            (DataType::Datetime(TimeUnit::Microseconds, None), "DateTime"),
            (DataType::Duration(TimeUnit::Milliseconds), "Duration"),
            (DataType::Time, "Time"),
            (DataType::Boolean, "Boolean"),
            (DataType::Binary, "Binary"),
            (DataType::List(Box::new(DataType::String)), "List"),
            (DataType::Array(Box::new(DataType::String), 2), "Array"),
            (DataType::Null, "Null"),
        ];

        for (dtype, expected) in cases {
            assert_eq!(display_column_type(&dtype), expected);
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TableData {
    pub rows: Vec<Vec<String>>,
    pub column_names: Vec<String>,
    pub total_rows: usize,
    pub column_types: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ViewportData {
    pub rows: Vec<Vec<String>>,
    pub column_names: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DisplayConfig {
    pub max_rows: usize,
    pub max_cols: usize,
    pub truncate_strings: bool,
    pub max_string_length: usize,
    pub show_index: bool,
    pub precision: usize,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            max_rows: DEFAULT_DISPLAY_MAX_ROWS,
            max_cols: DEFAULT_DISPLAY_MAX_COLS,
            truncate_strings: true,
            max_string_length: DEFAULT_MAX_STRING_LENGTH,
            show_index: true,
            precision: DEFAULT_PRECISION,
        }
    }
}

/// Service for displaying DataFrames in various formats
pub struct DataFrameDisplayService {
    config: DisplayConfig,
}

impl DataFrameDisplayService {
    pub fn new() -> Self {
        Self {
            config: DisplayConfig::default(),
        }
    }

    pub fn with_config(config: DisplayConfig) -> Self {
        Self { config }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "page and page_size index directly into DataFrame row storage"
        )
    )]
    pub fn extract_table_data_cached(df: &DataFrame, page: usize, page_size: usize) -> TableData {
        let plan = plan_page_slice(df.height(), page, page_size);
        let headers = df
            .get_column_names()
            .iter()
            .map(|s| s.to_string())
            .collect();

        // Tiger Style: Pre-allocate with known capacity to avoid reallocations
        let mut rows = Vec::with_capacity(plan.end_row.saturating_sub(plan.start_row));
        let column_count = df.width();
        for row_index in plan.start_row..plan.end_row {
            let mut row = Vec::with_capacity(column_count);
            for col in df.columns() {
                if let Ok(value) = col.get(row_index) {
                    row.push(format_cached_table_value(&value));
                } else {
                    row.push("".to_string());
                }
            }
            rows.push(row);
        }

        TableData {
            rows,
            column_names: headers,
            total_rows: df.height(),
            column_types: df
                .columns()
                .iter()
                .map(|col| display_column_type(col.dtype()).to_string())
                .collect(),
        }
    }

    /// Extract viewport data with caching support
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "viewport bounds are direct DataFrame row and column indices"
        )
    )]
    pub fn extract_viewport_data_cached(
        df: &DataFrame,
        start_row: usize,
        end_row: usize,
        start_col: usize,
        end_col: usize,
    ) -> ViewportData {
        let plan = plan_viewport_slice(
            df.height(),
            df.width(),
            start_row,
            end_row,
            start_col,
            end_col,
        );
        let columns = df.columns();
        let headers = columns
            .iter()
            .skip(plan.start_col)
            .take(plan.end_col.saturating_sub(plan.start_col))
            .map(|col| col.name().to_string())
            .collect();

        // Tiger Style: Pre-allocate with known capacity to avoid reallocations
        let mut rows = Vec::with_capacity(plan.end_row.saturating_sub(plan.start_row));
        let col_count = plan.end_col.saturating_sub(plan.start_col);
        for row_index in plan.start_row..plan.end_row {
            let mut row = Vec::with_capacity(col_count);
            for column_index in plan.start_col..plan.end_col {
                if let Some(col) = columns.get(column_index) {
                    if let Ok(value) = col.get(row_index) {
                        row.push(format_cached_table_value(&value));
                    } else {
                        row.push("".to_string());
                    }
                } else {
                    row.push("".to_string());
                }
            }
            rows.push(row);
        }

        ViewportData {
            rows,
            column_names: headers,
        }
    }

    pub fn format_dataframe(&self, df: &DataFrame, config: &DisplayConfig) -> String {
        let mut output = String::new();
        let core_config = display_format_config(config);

        // Get dimensions
        let (n_rows, n_cols) = df.shape();
        let display_rows = n_rows.min(config.max_rows);
        let display_cols = n_cols.min(config.max_cols);

        // Add header
        if config.show_index {
            output.push_str("idx\t");
        }

        for (i, col) in df.columns().iter().take(display_cols).enumerate() {
            if i > 0 {
                output.push('\t');
            }
            output.push_str(col.name());
        }
        output.push('\n');

        // Add rows
        for row_index in 0..display_rows {
            if config.show_index {
                output.push_str(&format!("{row_index}\t"));
            }

            for (column_index, col) in df.columns().iter().take(display_cols).enumerate() {
                if column_index > 0 {
                    output.push('\t');
                }

                if let Ok(value) = col.get(row_index) {
                    let formatted = self.format_value(&value, &core_config);
                    output.push_str(&formatted);
                }
            }
            output.push('\n');
        }

        // Add footer if truncated
        if n_rows > config.max_rows || n_cols > config.max_cols {
            output.push_str(&format!("\n... {n_rows} rows × {n_cols} columns\n"));
        }

        output
    }

    fn format_value(&self, value: &AnyValue, config: &DisplayFormatConfig) -> String {
        let display_value = display_value_from_any_value(value, UnsupportedValuePolicy::Display);
        format_value_lossy(&display_value, config, ValueFormatStyle::DisplayCell)
    }

    pub fn to_html(&self, df: &DataFrame) -> String {
        let mut html = String::from("<table class='dataframe'><thead><tr>");
        let core_config = display_format_config(&self.config);

        // Headers
        for col in df.columns() {
            html.push_str(&format!("<th>{}</th>", col.name()));
        }
        html.push_str("</tr></thead><tbody>");

        // Rows
        let n_rows = df.height().min(self.config.max_rows);
        for i in 0..n_rows {
            html.push_str("<tr>");
            for col in df.columns() {
                if let Ok(value) = col.get(i) {
                    html.push_str(&format!(
                        "<td>{}</td>",
                        self.format_value(&value, &core_config)
                    ));
                }
            }
            html.push_str("</tr>");
        }

        html.push_str("</tbody></table>");
        html
    }
}

impl Default for DataFrameDisplayService {
    fn default() -> Self {
        Self::new()
    }
}
