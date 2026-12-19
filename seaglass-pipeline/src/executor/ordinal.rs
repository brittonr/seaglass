//! Pure original-row-index column helpers and in-memory CSV parsing.

use polars::prelude::NamedFrom;
use polars_io::SerReader;

type ExecError = super::ExecutorError;
type Frame = polars::prelude::DataFrame;

const ORIGINAL_ROW_INDEX_COLUMN: &str = "_original_row_index";

/// Functional core: add original row indices to DataFrame if not already present.
pub fn ensure_original_indices(df: &Frame) -> Result<Frame, ExecError> {
    if df.column(ORIGINAL_ROW_INDEX_COLUMN).is_ok() {
        return Ok(df.clone());
    }
    let height_i32 = i32::try_from(df.height()).map_err(|_| {
        ExecError::DataAccess("DataFrame height exceeds i32 original row index range".to_string())
    })?;
    let indices: Vec<i32> = (0..height_i32).collect();
    let idx_series = polars::prelude::Series::new(ORIGINAL_ROW_INDEX_COLUMN.into(), indices);
    let mut temp_df = df.clone();
    temp_df
        .with_column(idx_series.into())
        .map_err(|e| ExecError::DataAccess(format!("Failed to add index column: {e}")))?;
    Ok(temp_df)
}

/// Functional core: remove original row indices from DataFrame if present.
pub fn remove_original_indices(df: Frame) -> Result<Frame, ExecError> {
    if df.column(ORIGINAL_ROW_INDEX_COLUMN).is_ok() {
        df.drop(ORIGINAL_ROW_INDEX_COLUMN)
            .map_err(|e| ExecError::DataAccess(format!("Failed to drop index column: {e}")))
    } else {
        Ok(df)
    }
}

/// Functional core: extract original row index from a DataFrame row.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "Polars row access API indexes rows with usize"
    )
)]
pub fn extract_original_row_index(df: &Frame, row_index: usize) -> Option<usize> {
    let col = df.column(ORIGINAL_ROW_INDEX_COLUMN).ok()?;
    let value = col.get(row_index).ok()?;
    if let polars::prelude::AnyValue::Int32(raw_idx) = value {
        return normalize_original_row_index_i32(raw_idx);
    }
    if let polars::prelude::AnyValue::Int64(raw_idx) = value {
        return normalize_original_row_index_i64(raw_idx);
    }
    None
}

pub(super) fn normalize_original_row_index_i32(raw_idx: i32) -> Option<usize> {
    if raw_idx < 0 {
        return None;
    }
    usize::try_from(raw_idx).ok()
}

pub(super) fn normalize_original_row_index_i64(raw_idx: i64) -> Option<usize> {
    if raw_idx < 0 {
        return None;
    }
    usize::try_from(raw_idx).ok()
}

/// Functional core: create a DataFrame from CSV data (in-memory, no file I/O).
pub fn csv_to_dataframe(csv_data: &str) -> Result<Frame, ExecError> {
    let bytes = csv_data.as_bytes();
    super::sniff::reject_unsupported_csv_prefix(bytes)?;
    let cursor = std::io::Cursor::new(bytes);
    polars::prelude::CsvReader::new(cursor)
        .finish()
        .map_err(|e| ExecError::DataLoading(format!("Failed to parse CSV: {e}")))
}
