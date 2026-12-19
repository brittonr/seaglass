use polars::prelude::*;

const HEADER_ROW_INDEX: u32 = 0;
const DATA_ROW_OFFSET_COUNT: usize = 1;
const MAX_EXACT_XLSX_INTEGER: i64 = 9_007_199_254_740_991;
const INEXACT_INTEGER_MESSAGE: &str = "XLSX cannot preserve this integer exactly (Excel stores 15 significant digits); convert the column to text with ToString first";

/// Preserve raw strings for both materialized and scalar-backed columns.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "worksheet mutation and Polars value formatting are runtime adapter operations"
    )
)]
fn write_cell_value(
    worksheet: &mut rust_xlsxwriter::Worksheet,
    row: u32,
    column: u16,
    value: AnyValue,
    temporal: &super::ExcelTemporalFormats,
) -> Result<(), super::FileExportError> {
    if temporal
        .write(worksheet, (row, column), &value)
        .map_err(|error| super::FileExportError::Export(error.to_string()))?
    {
        return Ok(());
    }
    match value {
        AnyValue::Null => Ok(()),
        AnyValue::Boolean(value) => worksheet.write_boolean(row, column, value).map(|_| ()),
        AnyValue::Int8(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::Int16(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::Int32(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::Int64(value)
            if (-MAX_EXACT_XLSX_INTEGER..=MAX_EXACT_XLSX_INTEGER).contains(&value) =>
        {
            worksheet.write_number(row, column, value as f64).map(|_| ())
        }
        AnyValue::Int64(_) => {
            return Err(super::FileExportError::Export(
                INEXACT_INTEGER_MESSAGE.to_string(),
            ));
        }
        AnyValue::UInt8(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::UInt16(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::UInt32(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::UInt64(value) if value <= MAX_EXACT_XLSX_INTEGER as u64 =>
            worksheet.write_number(row, column, value as f64).map(|_| ()),
        AnyValue::UInt64(_) => {
            return Err(super::FileExportError::Export(
                INEXACT_INTEGER_MESSAGE.to_string(),
            ));
        }
        AnyValue::Float32(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::Float64(value) => worksheet.write_number(row, column, value).map(|_| ()),
        AnyValue::String(value) => worksheet.write_string(row, column, value).map(|_| ()),
        AnyValue::StringOwned(value) => worksheet
            .write_string(row, column, value.as_str())
            .map(|_| ()),
        // Temporal values Excel cannot display as dates (timezone-aware, outside the
        // 1900 date system) read as calendar text, never as their raw encoding.
        other => worksheet
            .write_string(row, column, other.to_string())
            .map(|_| ()),
    }
    .map_err(|error| super::FileExportError::Export(error.to_string()))
}

/// Name the column whose cell could not be written.
fn in_column(error: super::FileExportError, column: &str) -> super::FileExportError {
    let super::FileExportError::Export(message) = error else {
        return error;
    };
    super::FileExportError::Export(format!("column '{column}': {message}"))
}

/// Write `dataframe` as one worksheet: a header row, then a row per frame row.
///
/// Numbers, booleans, strings, and dates stay typed cells. A value a sheet cannot
/// hold exactly (an integer beyond 2^53) fails naming its column instead of being
/// rounded; Excel callers publish nothing when this returns an error.
pub fn write_dataframe_to_worksheet(
    dataframe: &DataFrame,
    worksheet: &mut rust_xlsxwriter::Worksheet,
) -> Result<(), super::FileExportError> {
    let row_count = dataframe.height();
    debug_assert_eq!(row_count, dataframe.height());
    debug_assert_eq!(dataframe.width(), dataframe.columns().len());
    let temporal = super::ExcelTemporalFormats::default();

    for (column_index, column) in dataframe.columns().iter().enumerate() {
        let worksheet_column_index = u16::try_from(column_index).map_err(|_| {
            super::FileExportError::Export("Excel column index exceeds supported range".to_string())
        })?;
        worksheet
            .write_string(
                HEADER_ROW_INDEX,
                worksheet_column_index,
                column.name().as_str(),
            )
            .map_err(|error| super::FileExportError::Export(error.to_string()))?;
    }

    for row_index in 0..row_count {
        let worksheet_row_index = u32::try_from(row_index.saturating_add(DATA_ROW_OFFSET_COUNT))
            .map_err(|_| {
                super::FileExportError::Export(
                    "Excel row index exceeds supported range".to_string(),
                )
            })?;
        for (column_index, column) in dataframe.columns().iter().enumerate() {
            let worksheet_column_index = u16::try_from(column_index).map_err(|_| {
                super::FileExportError::Export(
                    "Excel column index exceeds supported range".to_string(),
                )
            })?;
            let cell_value = column
                .get(row_index)
                .map_err(|error| super::FileExportError::Export(error.to_string()))?;
            write_cell_value(
                worksheet,
                worksheet_row_index,
                worksheet_column_index,
                cell_value,
                &temporal,
            )
            .map_err(|error| in_column(error, column.name().as_str()))?;
        }
    }

    Ok(())
}
