use polars::prelude::*;
use std::borrow::Cow;

pub(super) fn dataframe_from_xml(xml: &str) -> Result<DataFrame, super::model::GeneratedXmlError> {
    let table = super::core::parse_generated_xml_table(xml)?;
    dataframe_from_table(&table)
}

pub(super) fn dataframe_to_xml(
    dataframe: &DataFrame,
) -> Result<String, super::model::GeneratedXmlError> {
    let columns = dataframe.columns();
    if columns.is_empty() {
        return Err(super::model::invalid_shape(super::model::NO_COLUMNS));
    }
    let mut writer = quick_xml::Writer::new(Vec::new());
    super::core::write_start(&mut writer, super::core::DATASET_ELEMENT)?;
    super::core::write_generated_xml_metadata(
        &mut writer,
        columns.iter().map(|column| column.name().as_str()),
        Some(dataframe.height()),
    )?;
    super::core::write_start(&mut writer, super::core::DATA_ELEMENT)?;
    for row_index in 0..dataframe.height() {
        super::core::write_start(&mut writer, super::core::ROW_ELEMENT)?;
        for column in columns {
            let value = column
                .get(row_index)
                .map_err(|error| super::model::GeneratedXmlError::DataFrame(error.to_string()))?;
            let text = format_generated_xml_value(&value);
            super::core::write_cell(&mut writer, column.name().as_str(), text.as_deref())?;
        }
        super::core::write_end(&mut writer, super::core::ROW_ELEMENT)?;
    }
    super::core::write_end(&mut writer, super::core::DATA_ELEMENT)?;
    super::core::write_end(&mut writer, super::core::DATASET_ELEMENT)?;
    String::from_utf8(writer.into_inner())
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))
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
            let values = table
                .rows()
                .iter()
                .map(|row| row.value_for(column_name).and_then(Option::as_deref));
            Column::from(
                StringChunked::from_iter_options(column_name.as_str().into(), values).into_series(),
            )
        })
        .collect();
    DataFrame::new(row_count, columns)
        .map_err(|error| super::model::GeneratedXmlError::DataFrame(error.to_string()))
}

/// Format one cell using the generated XML scalar policy.
/// Nulls return `None`; string values borrow their buffers, including owned scalars.
/// Other scalars format one at a time. Escape and validate the returned text with
/// [`super::write_generated_xml_text`] before publication.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "Polars values require runtime string materialization"
    )
)]
pub fn format_generated_xml_value<'a>(value: &'a AnyValue<'_>) -> Option<Cow<'a, str>> {
    match value {
        AnyValue::Null => None,
        AnyValue::Boolean(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::Int8(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::Int16(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::Int32(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::Int64(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::UInt8(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::UInt16(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::UInt32(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::UInt64(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::Float32(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::Float64(value) => Some(Cow::Owned(value.to_string())),
        AnyValue::String(value) => Some(Cow::Borrowed(value)),
        AnyValue::StringOwned(value) => Some(Cow::Borrowed(value.as_str())),
        // Dates and datetimes read as calendar text (`2024-01-05`), not as the days or
        // ticks since the Unix epoch that frames store.
        other => Some(Cow::Owned(other.to_string())),
    }
}
