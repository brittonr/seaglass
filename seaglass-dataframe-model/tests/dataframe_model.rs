#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::numeric_units,
        reason = "dataframe integration tests import concrete Polars facade types and fixture counts"
    )
)]
use polars::prelude::*;
use seaglass_dataframe_model::dataframe_conversions::{
    BatchConverter, DataFrameConversionError, DataFrameConversions, PageRequest,
};
use seaglass_dataframe_model::dataframe_helpers::{DataFrameColumnExt, DataFrameUtils};
use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};
use seaglass_dataframe_model::table_operations::{
    filter_dataframe, filter_owner, format_cell_value, validate_dataframe,
    DataFrameError as TableDataFrameError, FilterCondition,
};

const FIRST_VALUE: i32 = 1;
const SECOND_VALUE: i32 = 2;
const THIRD_VALUE: i32 = 3;
const SAMPLE_ROW_COUNT: usize = 3;
const SAMPLE_COLUMN_COUNT: usize = 2;
const OUT_OF_RANGE_PAGE: usize = 10;
const PAGE_SIZE: usize = 2;
const ID_COLUMN: &str = "id";
const NAME_COLUMN: &str = "name";
const MISSING_COLUMN: &str = "missing";
const FILTER_EQUALS: &str = "==";
const FILTER_GREATER_THAN: &str = ">";
const FILTER_UNSUPPORTED_OPERATOR: &str = "contains";
const FILTER_NAME_VALUE: &str = "beta";
const FILTER_INVALID_NUMERIC_VALUE: &str = "not-a-number";
const EXPECTED_FILTERED_ROW_COUNT: usize = 1;
const EXPECTED_UNIQUE_NAME_COUNT: usize = 3;

fn sample_dataframe() -> PolarsResult<DataFrame> {
    df!(
        ID_COLUMN => &[FIRST_VALUE, SECOND_VALUE, THIRD_VALUE],
        NAME_COLUMN => &["alpha", "beta", "gamma"]
    )
}

fn name_equals_filter() -> FilterCondition<'static> {
    FilterCondition {
        column_name: NAME_COLUMN,
        operator: FILTER_EQUALS,
        value: FILTER_NAME_VALUE,
    }
}

#[test]
fn shared_dataframe_wraps_dataframe() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let shared: SharedDataFrame = frame.into_shared();

    assert_eq!(shared.height(), SAMPLE_ROW_COUNT);
    assert_eq!(shared.width(), SAMPLE_COLUMN_COUNT);
    Ok(())
}

#[test]
fn dataframe_helpers_find_existing_column() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let column = frame.get_column_safe(ID_COLUMN)?;

    assert_eq!(column.len(), SAMPLE_ROW_COUNT);
    assert!(DataFrameUtils::validate_required_columns(&frame, &[ID_COLUMN, NAME_COLUMN]).is_ok());
    Ok(())
}

#[test]
fn dataframe_helpers_reject_missing_column() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let error = frame.get_column_safe(MISSING_COLUMN).unwrap_err();

    assert!(error.to_string().contains(MISSING_COLUMN));
    Ok(())
}

#[test]
fn dataframe_helpers_reject_wrong_column_type() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let error = frame.get_string_column(ID_COLUMN).unwrap_err();
    assert!(error.to_string().contains("wrong type"));
    Ok(())
}

#[test]
fn table_validation_reports_dimensions() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let info = validate_dataframe(&frame)?;

    assert_eq!(usize::try_from(info.rows).ok(), Some(SAMPLE_ROW_COUNT));
    assert_eq!(
        usize::try_from(info.columns).ok(),
        Some(SAMPLE_COLUMN_COUNT)
    );
    assert_eq!(
        info.column_names,
        [ID_COLUMN.to_string(), NAME_COLUMN.to_string()]
    );
    Ok(())
}

#[test]
fn table_validation_rejects_empty_frame() {
    let frame = DataFrame::empty();
    let error = validate_dataframe(&frame).unwrap_err();

    assert_eq!(error, TableDataFrameError::NoColumns);
}

#[test]
fn format_cell_value_handles_null_and_boolean_values() {
    assert_eq!(format_cell_value("null", None), "—");
    assert_eq!(format_cell_value("true", Some(&DataType::Boolean)), "✓");
    assert_eq!(format_cell_value("false", Some(&DataType::Boolean)), "✗");
}

#[test]
fn table_filter_owner_filters_rows_and_preserves_compatibility_path(
) -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let compatibility_filtered = filter_dataframe(&frame, name_equals_filter())?;
    let owner_filtered = filter_owner::filter_dataframe(&frame, name_equals_filter())?;
    let unique_names = filter_owner::get_unique_values(&frame, NAME_COLUMN)?;

    assert_eq!(compatibility_filtered.height(), EXPECTED_FILTERED_ROW_COUNT);
    assert_eq!(owner_filtered.height(), EXPECTED_FILTERED_ROW_COUNT);
    assert_eq!(unique_names.len(), EXPECTED_UNIQUE_NAME_COUNT);
    Ok(())
}

#[test]
fn table_filter_owner_rejects_invalid_filter_facts() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;

    let missing_column_error = filter_owner::filter_dataframe(
        &frame,
        FilterCondition {
            column_name: MISSING_COLUMN,
            operator: FILTER_EQUALS,
            value: FILTER_NAME_VALUE,
        },
    )
    .unwrap_err();
    assert_eq!(
        missing_column_error,
        TableDataFrameError::InvalidColumn(MISSING_COLUMN.to_string())
    );

    let unsupported_operator_error = filter_owner::filter_dataframe(
        &frame,
        FilterCondition {
            column_name: NAME_COLUMN,
            operator: FILTER_UNSUPPORTED_OPERATOR,
            value: FILTER_NAME_VALUE,
        },
    )
    .unwrap_err();
    assert!(unsupported_operator_error
        .to_string()
        .contains(FILTER_UNSUPPORTED_OPERATOR));

    let invalid_numeric_error = filter_owner::filter_dataframe(
        &frame,
        FilterCondition {
            column_name: ID_COLUMN,
            operator: FILTER_GREATER_THAN,
            value: FILTER_INVALID_NUMERIC_VALUE,
        },
    )
    .unwrap_err();
    assert!(invalid_numeric_error
        .to_string()
        .contains(FILTER_INVALID_NUMERIC_VALUE));
    Ok(())
}

#[test]
fn dataframe_conversions_build_row_maps() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let rows = frame.to_row_maps()?;

    assert_eq!(rows.len(), SAMPLE_ROW_COUNT);
    assert_eq!(rows[0].get("id"), Some(&serde_json::json!(FIRST_VALUE)));
    assert_eq!(rows[1].get("name"), Some(&serde_json::json!("beta")));
    let serialized = serde_json::to_string(&rows[0])?;
    assert_eq!(serialized, r#"{"id":1,"name":"alpha"}"#);
    Ok(())
}

#[test]
fn dataframe_row_maps_serialize_in_column_order() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!(
        "zeta" => &[1_i64],
        "alpha" => &["first"],
        "middle" => &[true]
    )?;
    let rows = frame.to_row_maps()?;

    assert_eq!(rows.len(), 1);
    let serialized = serde_json::to_string(&rows[0])?;
    assert_eq!(serialized, r#"{"zeta":1,"alpha":"first","middle":true}"#);
    Ok(())
}

#[test]
fn dataframe_conversions_build_table_rows() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let rows = frame.to_table_rows()?;

    assert_eq!(rows[0], vec![FIRST_VALUE.to_string(), "alpha".to_string()]);
    assert_eq!(rows.len(), SAMPLE_ROW_COUNT);
    Ok(())
}

#[test]
fn dataframe_conversions_reject_out_of_range_page() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let error = frame
        .get_page(PageRequest {
            page_index: OUT_OF_RANGE_PAGE,
            rows_per_page: PAGE_SIZE,
        })
        .unwrap_err();

    assert!(matches!(error, DataFrameConversionError::PageOutOfRange(_)));
    assert!(error.to_string().contains("out of range"));
    Ok(())
}

#[test]
fn batch_converter_rejects_schema_mismatch() -> Result<(), Box<dyn std::error::Error>> {
    let frame = sample_dataframe()?;
    let mismatched = df!("other" => &["delta"])?;
    let frames = vec![frame, mismatched];

    let error = BatchConverter::validate_schemas(&frames).unwrap_err();

    assert!(matches!(error, DataFrameConversionError::SchemaMismatch(_)));
    assert!(error.to_string().contains("different schema"));
    Ok(())
}
