//! Polars-backed tabular text export.

use crate::shared_df::SharedDataFrame;
use polars::prelude::{AnyValue, PolarsResult};

const ESTIMATED_CELL_BYTES: usize = 30;
const MAX_TSV_BUFFER_BYTES: usize = 1_000_000;
const MAX_TSV_ROWS: usize = 10_000;
const TSV_COLUMN_SEPARATOR: char = '\t';
const TSV_ROW_SEPARATOR: char = '\n';

/// Errors from dataframe TSV conversion.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum DataFrameTsvError {
    #[error("TSV column name contains a row or column separator: {column}")]
    UnsupportedColumnName { column: String },
    #[error("TSV value at row {row} in column '{column}' contains a row or column separator")]
    UnsupportedValue { row: u64, column: String },
    #[error("failed to read TSV value at row {row} in column '{column}': {reason}")]
    CellAccess {
        row: u64,
        column: String,
        reason: String,
    },
    #[error("TSV row index does not fit in u64: {value}")]
    RowIndexOverflow { value: String },
}

/// Convert a shared dataframe to bounded tab-separated clipboard text.
///
/// The output contains one header row and at most 10,000 data rows.
pub fn dataframe_to_tsv(dataframe: &SharedDataFrame) -> Result<String, DataFrameTsvError> {
    debug_assert!(MAX_TSV_ROWS > 0);
    debug_assert!(ESTIMATED_CELL_BYTES > 0);

    let column_names = dataframe.get_column_names();
    let columns = dataframe.columns();
    debug_assert_eq!(column_names.len(), columns.len());

    let height = dataframe.height().min(MAX_TSV_ROWS);
    let estimated_bytes = column_names
        .len()
        .saturating_mul(height)
        .saturating_mul(ESTIMATED_CELL_BYTES)
        .min(MAX_TSV_BUFFER_BYTES);
    let mut output = String::with_capacity(estimated_bytes);

    for (column_index, column_name) in column_names.iter().enumerate() {
        let name = column_name.as_str();
        if contains_tsv_separator(name) {
            return Err(DataFrameTsvError::UnsupportedColumnName {
                column: name.to_string(),
            });
        }
        if column_index > 0 {
            output.push(TSV_COLUMN_SEPARATOR);
        }
        output.push_str(name);
    }
    output.push(TSV_ROW_SEPARATOR);

    for row_index in 0..height {
        let row = u64::try_from(row_index).map_err(|_| DataFrameTsvError::RowIndexOverflow {
            value: row_index.to_string(),
        })?;
        for (column_index, (column, column_name)) in
            columns.iter().zip(column_names.iter()).enumerate()
        {
            if column_index > 0 {
                output.push(TSV_COLUMN_SEPARATOR);
            }
            let text = format_cell_result(column.get(row_index), row, column_name.as_str())?;
            output.push_str(&text);
        }
        output.push(TSV_ROW_SEPARATOR);
    }

    Ok(output)
}

fn format_cell_result(
    value: PolarsResult<AnyValue<'_>>,
    row: u64,
    column: &str,
) -> Result<String, DataFrameTsvError> {
    let value = value.map_err(|error| DataFrameTsvError::CellAccess {
        row,
        column: column.to_string(),
        reason: error.to_string(),
    })?;

    match value {
        AnyValue::String(text) => validate_tsv_text(TsvText { text, row, column }),
        AnyValue::StringOwned(text) => validate_tsv_text(TsvText {
            text: text.as_str(),
            row,
            column,
        }),
        other => Ok(format!("{other}")),
    }
}

struct TsvText<'a> {
    text: &'a str,
    row: u64,
    column: &'a str,
}

fn validate_tsv_text(cell: TsvText<'_>) -> Result<String, DataFrameTsvError> {
    if contains_tsv_separator(cell.text) {
        return Err(DataFrameTsvError::UnsupportedValue {
            row: cell.row,
            column: cell.column.to_string(),
        });
    }
    Ok(cell.text.to_string())
}

fn contains_tsv_separator(text: &str) -> bool {
    text.chars()
        .any(|character| matches!(character, '\t' | '\n' | '\r'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared_df::IntoSharedDataFrame;
    use polars::df;
    use polars::prelude::PolarsError;

    const EXPECTED_BOUNDED_LINE_COUNT: usize = 10_001;
    const INPUT_ROW_COUNT: u32 = 10_001;
    const SAMPLE_AGE: i32 = 36;
    const SAMPLE_SCORE: i32 = 85;

    #[test]
    fn dataframe_to_tsv_preserves_column_and_row_order() {
        let dataframe = df!(
            "name" => &["Ada", "Grace"],
            "score" => &[SAMPLE_AGE, SAMPLE_SCORE],
        )
        .expect("ordered dataframe fixture must build")
        .into_shared();

        let output = dataframe_to_tsv(&dataframe).expect("valid dataframe must export");

        assert_eq!(output, "name\tscore\nAda\t36\nGrace\t85\n");
    }

    #[test]
    fn dataframe_to_tsv_preserves_null_display() {
        let dataframe = df!("name" => &[Some("Ada"), None])
            .expect("nullable dataframe fixture must build")
            .into_shared();

        let output = dataframe_to_tsv(&dataframe).expect("nullable dataframe must export");

        assert_eq!(output, "name\nAda\nnull\n");
    }

    #[test]
    fn dataframe_to_tsv_bounds_rows() {
        let values: Vec<u32> = (0..INPUT_ROW_COUNT).collect();
        let dataframe = df!("value" => values)
            .expect("bounded dataframe fixture must build")
            .into_shared();

        let output = dataframe_to_tsv(&dataframe).expect("bounded dataframe must export");

        assert_eq!(output.lines().count(), EXPECTED_BOUNDED_LINE_COUNT);
    }

    #[test]
    fn dataframe_to_tsv_rejects_unescaped_separator_values() {
        let dataframe = df!("name" => &["invalid\tvalue"])
            .expect("separator dataframe fixture must build")
            .into_shared();

        let error = dataframe_to_tsv(&dataframe).expect_err("separator value must fail");

        assert!(matches!(
            error,
            DataFrameTsvError::UnsupportedValue { row: 0, column } if column == "name"
        ));
    }

    #[test]
    fn format_cell_result_maps_backend_access_failure() {
        let backend_error = PolarsError::ComputeError("fixture failure".into());

        let error = format_cell_result(Err(backend_error), 0, "name")
            .expect_err("backend cell failure must remain structured");

        assert!(matches!(
            error,
            DataFrameTsvError::CellAccess { row: 0, column, reason }
                if column == "name" && reason.contains("fixture failure")
        ));
    }
}
