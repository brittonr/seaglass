use super::limits::*;
use super::model::*;
use super::table::*;
use calamine::Reader;
use polars::prelude::*;

/// Reads an Excel file from the given path and returns its contents as a `DataFrame`.
/// Optionally allows specifying a sheet name.
pub fn read_excel_to_dataframe(
    path: &str,
    sheet_name: Option<&str>,
) -> Result<DataFrame, PolarsError> {
    read_excel_to_dataframe_with_limits(path, sheet_name, ExcelImportLimits::default())
}

/// Reads an Excel file with explicit workbook/materialization budgets.
pub fn read_excel_to_dataframe_with_limits(
    path: &str,
    sheet_name: Option<&str>,
    limits: ExcelImportLimits,
) -> Result<DataFrame, PolarsError> {
    let sheet_name = sheet_name.unwrap_or(DEFAULT_SHEET_NAME);
    debug_assert!(!path.is_empty(), "Excel path should not be empty");
    debug_assert!(
        !sheet_name.is_empty(),
        "Excel sheet name should not be empty"
    );

    let rows = parse_excel_worksheet(ExcelWorksheetRequest {
        path,
        sheet_name,
        limits,
    })?;

    // If there's no data, return an error.
    if rows.is_empty() {
        return Err(PolarsError::ComputeError("Empty Excel sheet".into()));
    }

    // Infer the type (Int, Float, or String) for each column.
    let column_count = rows[0].len();
    let inferred_types = infer_column_types(&rows);
    debug_assert_eq!(
        inferred_types.len(),
        column_count,
        "inferred type count should match header width"
    );

    // Build the `DataFrame` column by column.
    let headers = &rows[0]; // assume first row is "headers"
    let data_rows = &rows[HEADER_ROW_COUNT..];
    let mut columns = Vec::with_capacity(column_count);

    for (column_index, header_cell) in headers.iter().enumerate() {
        let series = create_polars_series(
            data_rows,
            column_index,
            header_cell,
            inferred_types[column_index],
        )?;
        columns.push(series);
    }

    let height = data_rows.len();
    let column_objects: Vec<Column> = columns.into_iter().map(|s| s.into()).collect();
    let dataframe = DataFrame::new(height, column_objects)?;
    debug_assert_eq!(
        dataframe.height(),
        height,
        "DataFrame height should match Excel rows"
    );
    debug_assert_eq!(
        dataframe.width(),
        column_count,
        "DataFrame width should match Excel headers"
    );
    Ok(dataframe)
}

/// Opens an Excel workbook and returns its rows as a 2D `Vec<Vec<calamine::Data>>`.
fn parse_excel_worksheet(
    request: ExcelWorksheetRequest<'_>,
) -> Result<Vec<Vec<calamine::Data>>, PolarsError> {
    debug_assert!(!request.path.is_empty(), "Excel path should not be empty");
    debug_assert!(
        !request.sheet_name.is_empty(),
        "Excel sheet name should not be empty"
    );

    validate_workbook_bytes(
        std::fs::metadata(request.path)
            .map_err(|e| {
                PolarsError::ComputeError(format!("Failed to stat Excel file: {e}").into())
            })?
            .len(),
        request.limits,
    )?;

    let mut workbook = calamine::open_workbook_auto(request.path)
        .map_err(|e| PolarsError::ComputeError(format!("Failed to open Excel file: {e}").into()))?;

    validate_sheet_count(workbook.sheet_names().len(), request.limits)?;

    let range = workbook.worksheet_range(request.sheet_name).map_err(|_| {
        PolarsError::ComputeError(format!("Sheet '{}' not found", request.sheet_name).into())
    })?;

    let rows = materialize_bounded_rows(&range, request.limits)?;
    Ok(rows)
}
