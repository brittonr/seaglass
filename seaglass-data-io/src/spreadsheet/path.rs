use super::archive;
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
    read_excel_to_dataframe_with_report(path, sheet_name, limits)
        .map(|(dataframe, _report)| dataframe)
}

/// Reads an Excel file and reports the error cells loaded as nulls.
pub fn read_excel_to_dataframe_with_report(
    path: &str,
    sheet_name: Option<&str>,
    limits: ExcelImportLimits,
) -> Result<(DataFrame, ExcelImportReport), PolarsError> {
    if path.is_empty() || sheet_name.is_some_and(str::is_empty) {
        return Err(PolarsError::ComputeError(
            "Excel path and explicit sheet name must not be empty".into(),
        ));
    }

    let rows = parse_excel_worksheet(ExcelWorksheetRequest {
        path,
        sheet_name,
        limits,
    })?;
    let table_rows = super::memory::find_table_start(&rows)?;
    build_dataframe(table_rows)
}

/// Opens an Excel workbook and returns its rows as a 2D `Vec<Vec<calamine::Data>>`.
fn parse_excel_worksheet(
    request: ExcelWorksheetRequest<'_>,
) -> Result<Vec<Vec<calamine::Data>>, PolarsError> {
    use std::io::{Read, Seek};
    let extension = std::path::Path::new(request.path)
        .extension()
        .and_then(|extension| extension.to_str());
    let is_legacy_xls = extension.is_some_and(|extension| extension.eq_ignore_ascii_case("xls"));
    if !is_legacy_xls && !extension.is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx")) {
        return Err(PolarsError::ComputeError(
            "only .xls and .xlsx workbook sources are supported".into(),
        ));
    }
    let mut file = std::fs::File::open(request.path)
        .map_err(|error| PolarsError::ComputeError(format!("Failed to open Excel file: {error}").into()))?;
    let file_bytes = file.metadata().map_err(|error| {
        PolarsError::ComputeError(format!("Failed to stat Excel file: {error}").into())
    })?.len();
    if is_legacy_xls {
        let mut legacy_limits = request.limits;
        legacy_limits.max_workbook_mib =
            legacy_limits.max_workbook_mib.min(MAX_LEGACY_XLS_WORKBOOK_MIB);
        validate_workbook_bytes(file_bytes, legacy_limits)?;
        let mut buffer = Vec::with_capacity(usize::try_from(file_bytes).unwrap_or(0));
        file.read_to_end(&mut buffer)
            .map_err(|error| PolarsError::ComputeError(format!("Failed to read XLS workbook: {error}").into()))?;
        return super::memory::read_legacy_xls_sheet(&buffer, request.sheet_name, legacy_limits);
    }

    let workbook_limits = archive::xlsx_limits(request.limits);
    validate_workbook_bytes(file_bytes, workbook_limits)?;
    archive::preflight_xlsx_archive(&mut file)?;
    file.rewind().map_err(|error| PolarsError::ComputeError(format!("Failed to rewind XLSX workbook: {error}").into()))?;
    let mut workbook = calamine::Xlsx::new(file)
        .map_err(|error| PolarsError::ComputeError(format!("Failed to open XLSX workbook: {error}").into()))?;

    let sheets = workbook.sheet_names();
    validate_sheet_count(sheets.len(), request.limits)?;
    let sheet_name = match request.sheet_name {
        Some(requested) => sheets
            .iter()
            .find(|sheet| sheet.eq_ignore_ascii_case(requested))
            .cloned()
            .ok_or_else(|| {
                PolarsError::ComputeError(
                    format!(
                        "Worksheet '{requested}' not found; available sheets: {}",
                        super::limits::format_sheet_choices(&sheets)
                    )
                    .into(),
                )
            })?,
        None => sheets
            .first()
            .cloned()
            .ok_or_else(|| PolarsError::ComputeError("Excel workbook has no sheets".into()))?,
    };
    let range = workbook.worksheet_range(&sheet_name).map_err(|error| {
        PolarsError::ComputeError(format!("Failed to read sheet '{sheet_name}': {error}").into())
    })?;

    let rows = materialize_bounded_rows(&range, request.limits)?;
    Ok(rows)
}
