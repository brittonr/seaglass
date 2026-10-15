use polars::prelude::*;

pub(super) fn dataframe_from_xml(xml: &str) -> Result<DataFrame, super::model::GeneratedXmlError> {
    let table = super::core::parse_generated_xml_table(xml)?;
    dataframe_from_table(&table)
}

pub(super) fn dataframe_to_xml(
    dataframe: &DataFrame,
) -> Result<String, super::model::GeneratedXmlError> {
    let table = table_from_dataframe(dataframe)?;
    super::core::render_generated_xml_table(&table)
}

fn dataframe_from_table(
    table: &super::model::GeneratedXmlTable,
) -> Result<DataFrame, super::model::GeneratedXmlError> {
    super::model::validate_table(table)?;

    let row_count = table.rows().len();
    debug_assert_eq!(row_count, table.rows().len());
    debug_assert!(table.columns().iter().all(|column| !column.is_empty()));
    let columns = table
        .columns()
        .iter()
        .map(|column_name| {
            let values: Vec<Option<String>> = table
                .rows()
                .iter()
                .map(|row| row.value_for(column_name).cloned().unwrap_or(None))
                .collect();
            Column::from(Series::new(column_name.as_str().into(), values))
        })
        .collect();
    DataFrame::new(row_count, columns)
        .map_err(|error| super::model::GeneratedXmlError::DataFrame(error.to_string()))
}

fn table_from_dataframe(
    dataframe: &DataFrame,
) -> Result<super::model::GeneratedXmlTable, super::model::GeneratedXmlError> {
    let column_names = dataframe
        .columns()
        .iter()
        .map(|column| column.name().as_str().to_string())
        .collect::<Vec<_>>();
    let mut rows = Vec::with_capacity(dataframe.height());
    for row_index in 0..dataframe.height() {
        rows.push(row_from_dataframe(dataframe.columns(), row_index)?);
    }
    super::model::GeneratedXmlTable::new(column_names, rows)
}

fn row_from_dataframe(
    columns: &[Column],
    row_index: usize,
) -> Result<super::model::GeneratedXmlRow, super::model::GeneratedXmlError> {
    let mut cells = Vec::with_capacity(columns.len());
    for column in columns {
        cells.push(cell_from_dataframe(column, row_index)?);
    }
    Ok(super::model::GeneratedXmlRow::new(cells))
}

fn cell_from_dataframe(
    column: &Column,
    row_index: usize,
) -> Result<super::model::GeneratedXmlCell, super::model::GeneratedXmlError> {
    debug_assert!(
        row_index < column.len(),
        "row index should be within column"
    );
    let value = column
        .get(row_index)
        .map_err(|error| super::model::GeneratedXmlError::DataFrame(error.to_string()))?;
    Ok(super::model::GeneratedXmlCell::new(
        column.name().as_str(),
        generated_value(value),
    ))
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "Polars values require runtime string materialization"
    )
)]
fn generated_value(value: AnyValue<'_>) -> Option<String> {
    match value {
        AnyValue::Null => None,
        AnyValue::Boolean(value) => Some(value.to_string()),
        AnyValue::Int8(value) => Some(value.to_string()),
        AnyValue::Int16(value) => Some(value.to_string()),
        AnyValue::Int32(value) => Some(value.to_string()),
        AnyValue::Int64(value) => Some(value.to_string()),
        AnyValue::UInt8(value) => Some(value.to_string()),
        AnyValue::UInt16(value) => Some(value.to_string()),
        AnyValue::UInt32(value) => Some(value.to_string()),
        AnyValue::UInt64(value) => Some(value.to_string()),
        AnyValue::Float32(value) => Some(value.to_string()),
        AnyValue::Float64(value) => Some(value.to_string()),
        AnyValue::String(value) => Some(value.to_string()),
        AnyValue::Date(value) => Some(value.to_string()),
        AnyValue::Datetime(value, _, _) => Some(value.to_string()),
        other => Some(other.to_string()),
    }
}
