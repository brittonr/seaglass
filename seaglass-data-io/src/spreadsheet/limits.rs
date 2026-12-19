use super::model::*;
use polars::prelude::*;

fn excel_budget_error(message: impl Into<String>) -> PolarsError {
    PolarsError::ComputeError(message.into().into())
}

pub(super) fn validate_workbook_bytes(
    size_bytes: u64,
    limits: ExcelImportLimits,
) -> Result<(), PolarsError> {
    let max_bytes = limits.max_workbook_mib.saturating_mul(BYTES_PER_MEBIBYTE);
    if size_bytes > max_bytes {
        return Err(excel_budget_error(format!(
            "Excel workbook byte budget exceeded: {size_bytes} bytes > {max_bytes} bytes"
        )));
    }
    Ok(())
}

pub(super) fn validate_xls_signature(bytes: &[u8]) -> Result<(), PolarsError> {
    if bytes.starts_with(&XLS_COMPOUND_FILE_SIGNATURE) {
        Ok(())
    } else {
        Err(excel_budget_error("legacy .xls requires a BIFF compound-file signature"))
    }
}

/// Render worksheet names for a missing-sheet diagnostic.
pub(super) fn format_sheet_choices(sheet_names: &[String]) -> String {
    if sheet_names.is_empty() {
        return "none".to_string();
    }
    sheet_names
        .iter()
        .map(|name| format!("'{name}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn validate_sheet_count(
    sheet_count: usize,
    limits: ExcelImportLimits,
) -> Result<(), PolarsError> {
    if sheet_count > limits.max_sheets {
        return Err(excel_budget_error(format!(
            "Excel sheet budget exceeded: {sheet_count} sheets > {} sheets",
            limits.max_sheets
        )));
    }
    Ok(())
}

pub(super) fn validate_cell_size(
    cell: &calamine::Data,
    limits: ExcelImportLimits,
) -> Result<(), PolarsError> {
    let cell_bytes = match cell {
        calamine::Data::String(value) => value.len(),
        calamine::Data::DateTimeIso(value) | calamine::Data::DurationIso(value) => value.len(),
        other => other.to_string().len(),
    };
    if cell_bytes > limits.max_cell_bytes {
        return Err(excel_budget_error(format!(
            "Excel cell byte budget exceeded: {cell_bytes} bytes > {} bytes",
            limits.max_cell_bytes
        )));
    }
    Ok(())
}

pub(super) fn materialize_bounded_rows(
    range: &calamine::Range<calamine::Data>,
    limits: ExcelImportLimits,
) -> Result<Vec<Vec<calamine::Data>>, PolarsError> {
    let mut rows = Vec::new();
    let mut total_cells: usize = 0;

    for row in range.rows() {
        if rows.len() >= limits.max_rows {
            return Err(excel_budget_error(format!(
                "Excel row budget exceeded: more than {} rows",
                limits.max_rows
            )));
        }
        if row.len() > limits.max_columns {
            return Err(excel_budget_error(format!(
                "Excel column budget exceeded: {} columns > {} columns",
                row.len(),
                limits.max_columns
            )));
        }
        total_cells = total_cells.saturating_add(row.len());
        if total_cells > limits.max_cells {
            return Err(excel_budget_error(format!(
                "Excel cell materialization budget exceeded: {total_cells} cells > {} cells",
                limits.max_cells
            )));
        }

        let mut bounded_row = Vec::with_capacity(row.len());
        for cell in row {
            validate_cell_size(cell, limits)?;
            bounded_row.push(cell.clone());
        }
        rows.push(bounded_row);
    }

    Ok(rows)
}
