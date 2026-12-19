//! Pure-core semantic table diff engine with canonical BLAKE3 receipts.

mod align;
mod engine;
mod io;
pub(crate) mod receipt;
mod types;
mod values;

pub use types::{
    CellChangeKind, ColumnTypeChange, TableDiffCellChange, TableDiffError, TableDiffOptions,
    TableDiffReport, DEFAULT_MAX_SAMPLE_CHANGES, MAX_CELL_PREVIEW_CHARS, MAX_SAMPLE_CHANGES_LIMIT,
    TABLE_DIFF_SCHEMA_VERSION,
};

/// Compare two in-memory `RuntimeTable`s deterministically.
pub fn diff_runtime_tables(
    left: &crate::RuntimeTable,
    right: &crate::RuntimeTable,
    options: &TableDiffOptions,
) -> Result<TableDiffReport, TableDiffError> {
    engine::execute_table_comparison(left, right, options)
}

/// Compare two UTF-8 CSV byte payloads deterministically without touching disk.
pub fn diff_csv_bytes(
    left: &[u8],
    right: &[u8],
    options: &TableDiffOptions,
) -> Result<TableDiffReport, TableDiffError> {
    let left_table = io::load_csv_table(left, io::left_side_label())?;
    let right_table = io::load_csv_table(right, io::right_side_label())?;
    engine::execute_table_comparison(&left_table, &right_table, options)
}

/// Compare two JSON array or NDJSON byte payloads deterministically without touching disk.
pub fn diff_json_rows(
    left: &[u8],
    right: &[u8],
    options: &TableDiffOptions,
) -> Result<TableDiffReport, TableDiffError> {
    let left_table = io::load_json_table(left, io::left_side_label())?;
    let right_table = io::load_json_table(right, io::right_side_label())?;
    engine::execute_table_comparison(&left_table, &right_table, options)
}

/// Compare two tabular files on disk (CSV, TSV, JSON, NDJSON, Parquet, or Arrow IPC).
#[cfg(not(target_arch = "wasm32"))]
pub fn diff_tabular_files(
    left: &std::path::Path,
    right: &std::path::Path,
    options: &TableDiffOptions,
) -> Result<TableDiffReport, TableDiffError> {
    let left_table = io::load_tabular_file(left, io::left_side_label())?;
    let right_table = io::load_tabular_file(right, io::right_side_label())?;
    engine::execute_table_comparison(&left_table, &right_table, options)
}

#[cfg(test)]
mod tests;
