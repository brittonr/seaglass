use polars::prelude::*;

const HEADER_ROW_INDEX: u32 = 0;
const DATA_ROW_OFFSET_COUNT: usize = 1;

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
) -> Result<(), super::FileExportError> {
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
        AnyValue::Int64(value) => worksheet
            .write_number(row, column, value as f64)
            .map(|_| ()),
        AnyValue::UInt8(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::UInt16(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::UInt32(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::UInt64(value) => worksheet
            .write_number(row, column, value as f64)
            .map(|_| ()),
        AnyValue::Float32(value) => worksheet
            .write_number(row, column, f64::from(value))
            .map(|_| ()),
        AnyValue::Float64(value) => worksheet.write_number(row, column, value).map(|_| ()),
        AnyValue::String(value) => worksheet.write_string(row, column, value).map(|_| ()),
        AnyValue::Date(value) => worksheet
            .write_string(row, column, value.to_string())
            .map(|_| ()),
        AnyValue::Datetime(value, _, _) => worksheet
            .write_string(row, column, value.to_string())
            .map(|_| ()),
        other => worksheet
            .write_string(row, column, other.to_string())
            .map(|_| ()),
    }
    .map_err(|error| super::FileExportError::Export(error.to_string()))
}

pub(super) fn write_dataframe(
    dataframe: &mut DataFrame,
    worksheet: &mut rust_xlsxwriter::Worksheet,
) -> Result<(), super::FileExportError> {
    let row_count = dataframe.height();
    debug_assert_eq!(row_count, dataframe.height());
    debug_assert_eq!(dataframe.width(), dataframe.columns().len());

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
            )?;
        }
    }

    Ok(())
}
