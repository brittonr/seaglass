use super::limits::*;
use super::model::*;
use super::table::*;
use calamine::Reader;
use polars::prelude::*;

/// Reads Excel data from a byte buffer (e.g., an in-memory file)
/// rather than from disk. Returns a `DataFrame`.
pub fn read_excel_from_buffer(buffer: &[u8]) -> Result<DataFrame, PolarsError> {
    read_excel_from_buffer_with_limits(buffer, ExcelImportLimits::default())
}

/// Reads Excel data from a byte buffer with explicit workbook/materialization budgets.
pub fn read_excel_from_buffer_with_limits(
    buffer: &[u8],
    limits: ExcelImportLimits,
) -> Result<DataFrame, PolarsError> {
    validate_workbook_bytes(buffer.len() as u64, limits)?;
    let rows = read_excel_from_buffer_parse_sheet(buffer, limits)?;
    let table_rows = read_excel_from_buffer_find_table_start(&rows)?;
    read_excel_from_buffer_build_dataframe(table_rows)
}

/// Helper: Parse Excel buffer into 2D data rows
fn read_excel_from_buffer_parse_sheet(
    buffer: &[u8],
    limits: ExcelImportLimits,
) -> Result<Vec<Vec<calamine::Data>>, PolarsError> {
    let cursor = std::io::Cursor::new(buffer);
    let mut workbook: calamine::Xlsx<_> = calamine::Xlsx::new(cursor)
        .map_err(|e| PolarsError::ComputeError(format!("Failed to open Excel file: {e}").into()))?;

    let sheet_names = workbook.sheet_names();
    validate_sheet_count(sheet_names.len(), limits)?;

    // Attempt to get the first sheet name in the workbook.
    let sheet_name = sheet_names
        .first()
        .ok_or_else(|| PolarsError::ComputeError("No sheets found in Excel file".into()))?
        .clone();

    debug_assert!(!sheet_name.is_empty(), "sheet name should not be empty");

    // Parse the chosen sheet into a 2D vector of `calamine::Data`.
    let range = workbook
        .worksheet_range(&sheet_name)
        .map_err(|_| PolarsError::ComputeError(format!("Sheet '{sheet_name}' not found").into()))?;

    let rows = materialize_bounded_rows(&range, limits)?;

    debug_assert!(!rows.is_empty(), "parsed rows should not be empty");
    Ok(rows)
}

/// Helper: Find table start position and validate table structure
fn read_excel_from_buffer_find_table_start(
    rows: &[Vec<calamine::Data>],
) -> Result<&[Vec<calamine::Data>], PolarsError> {
    debug_assert!(!rows.is_empty(), "rows should not be empty");

    // If there's no data at all, return an error.
    if rows.is_empty() {
        return Err(PolarsError::ComputeError("Empty Excel sheet".into()));
    }

    // Find the table start row by checking for:
    //  1) at least 2 non-empty cells in that row,
    //  2) uniqueness among those cells (treated as column names).
    let table_start = rows
        .iter()
        .position(|row| read_excel_from_buffer_is_valid_header_row(row))
        .ok_or_else(|| PolarsError::ComputeError("Could not find valid table headers".into()))?;

    // Use only rows from the identified header row onward.
    let table_rows = &rows[table_start..];

    // If there's no data after that header row, return an error.
    if table_rows.is_empty() {
        return Err(PolarsError::ComputeError(
            "No data found after headers".into(),
        ));
    }

    // If there are no actual data rows, return an error.
    if table_rows.len() <= HEADER_ROW_COUNT {
        return Err(PolarsError::ComputeError("No data rows found".into()));
    }

    debug_assert!(
        table_rows.len() > HEADER_ROW_COUNT,
        "table should have headers + data rows"
    );
    Ok(table_rows)
}

/// Helper: Check if a row qualifies as a valid header row
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "header validation allocates normalized runtime cell values"
    )
)]
fn read_excel_from_buffer_is_valid_header_row(row: &[calamine::Data]) -> bool {
    debug_assert!(
        !row.is_empty(),
        "row should not be empty when checking headers"
    );

    // Filter out empty cells
    let non_empty_cells: Vec<String> = row
        .iter()
        .map(|cell| cell.to_string().trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    // At least 2 columns
    if non_empty_cells.len() < MIN_HEADER_CELL_COUNT {
        return false;
    }

    // Uniqueness check: if the set is smaller, duplicates exist
    let unique_cells: std::collections::HashSet<_> = non_empty_cells.iter().collect();
    let is_unique = unique_cells.len() == non_empty_cells.len();

    debug_assert!(
        non_empty_cells.len() >= MIN_HEADER_CELL_COUNT,
        "validated at least 2 non-empty cells"
    );
    is_unique
}
