#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_types::table_operations::*;

const SORTED_VALUE_COUNT: usize = 3;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "capturing closure construction is not const-compatible on the pinned compiler"
    )
)]
fn data_type_contains(expected_fragment: &str) -> impl Fn(&String) -> bool + '_ {
    move |value| value.contains(expected_fragment)
}

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T>
where
    E: std::fmt::Debug,
{
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "generic Option extraction with formatted assertion context is not const-compatible"
    )
)]
fn some_or_return<T>(value: Option<T>, context: &str) -> Option<T> {
    match value {
        Some(value) => Some(value),
        None => {
            assert!(false, "{context}");
            None
        }
    }
}

fn dataframe_or_return(result: PolarsResult<DataFrame>, context: &str) -> Option<DataFrame> {
    ok_or_return(result, context)
}

struct CellRead<'a> {
    column_name: &'a str,
    row_index: usize,
    context: &'a str,
}

fn column_string_value_or_return(dataframe: &DataFrame, input: CellRead<'_>) -> Option<String> {
    let column = ok_or_return(dataframe.column(input.column_name), input.context)?;
    let strings = ok_or_return(column.str(), input.context)?;
    let value = some_or_return(strings.get(input.row_index), input.context)?;
    Some(value.to_string())
}

fn column_i32_value_or_return(dataframe: &DataFrame, input: CellRead<'_>) -> Option<i32> {
    let column = ok_or_return(dataframe.column(input.column_name), input.context)?;
    let ints = ok_or_return(column.i32(), input.context)?;
    some_or_return(ints.get(input.row_index), input.context)
}

struct ColumnValuesRead<'a> {
    column_name: &'a str,
    context: &'a str,
}

fn column_i32_values_or_return(
    dataframe: &DataFrame,
    input: ColumnValuesRead<'_>,
) -> Option<Vec<i32>> {
    let column = ok_or_return(dataframe.column(input.column_name), input.context)?;
    let ints = ok_or_return(column.i32(), input.context)?;
    Some(ints.into_no_null_iter().collect())
}

// --- validate_dataframe ---

#[test]
fn validate_nonempty_dataframe() {
    const EXPECTED_ROWS: u32 = 2;
    const EXPECTED_COLUMNS: u32 = 2;
    const EXPECTED_COLUMN_TYPE_COUNT: usize = 2;

    let Some(dataframe) = dataframe_or_return(
        df! {
            "name" => &["Alice", "Bob"],
            "age" => &[30i32, 25],
        },
        "build nonempty dataframe",
    ) else {
        return;
    };
    let Some(info) = ok_or_return(
        validate_dataframe(&dataframe),
        "validate nonempty dataframe",
    ) else {
        return;
    };
    assert_eq!(info.rows, EXPECTED_ROWS);
    assert_eq!(info.columns, EXPECTED_COLUMNS);
    assert_eq!(info.column_names, vec!["name", "age"]);
    assert_eq!(info.column_types.len(), EXPECTED_COLUMN_TYPE_COUNT);
    assert!(info.column_types.iter().any(data_type_contains("String")));
}

#[test]
fn validate_empty_columns_error() {
    let dataframe = DataFrame::empty();
    assert!(matches!(
        validate_dataframe(&dataframe),
        Err(DataFrameError::NoColumns)
    ));
}

#[test]
fn validate_zero_rows_error() {
    let values: Vec<&str> = vec![];
    let Some(dataframe) = dataframe_or_return(df! { "col" => &values }, "build zero-row dataframe")
    else {
        return;
    };
    assert!(matches!(
        validate_dataframe(&dataframe),
        Err(DataFrameError::NoRows)
    ));
}

// --- select_display_dataframe ---

#[test]
fn select_prefers_output_over_input() {
    let Some(input) = dataframe_or_return(df! { "a" => &[1i32] }, "build input dataframe") else {
        return;
    };
    let Some(output) = dataframe_or_return(df! { "b" => &[2i32] }, "build output dataframe") else {
        return;
    };
    let Some(selected) = select_display_dataframe(Some(&output), Some(&input)) else {
        assert!(false, "select display dataframe should prefer output");
        return;
    };
    assert_eq!(selected.get_column_names(), &["b"]);
    assert_eq!(selected.height(), 1);
    assert!(selected.column("a").is_err());
}

#[test]
fn select_falls_back_to_input() {
    let Some(input) = dataframe_or_return(df! { "a" => &[1i32] }, "build fallback input dataframe")
    else {
        return;
    };
    let Some(selected) = select_display_dataframe(None, Some(&input)) else {
        assert!(false, "select display dataframe should fall back to input");
        return;
    };
    assert_eq!(selected.get_column_names(), &["a"]);
}

#[test]
fn select_none_when_both_absent() {
    assert!(select_display_dataframe(None, None).is_none());
}

// --- format_cell_value ---

#[test]
fn format_null_as_em_dash() {
    assert_eq!(format_cell_value("null", None), "—");
    assert_eq!(format_cell_value("", None), "—");
}

#[test]
fn format_float_precision() {
    assert_eq!(
        format_cell_value("3.14159", Some(&DataType::Float64)),
        "3.14"
    );
    assert_eq!(format_cell_value("5.0", Some(&DataType::Float64)), "5");
}

#[test]
fn format_boolean_checkmarks() {
    assert_eq!(format_cell_value("true", Some(&DataType::Boolean)), "✓");
    assert_eq!(format_cell_value("false", Some(&DataType::Boolean)), "✗");
}

#[test]
fn format_string_passthrough() {
    assert_eq!(format_cell_value("hello", None), "hello");
}

// --- get_dataframe_sample ---

#[test]
fn sample_respects_max_rows() {
    let Some(dataframe) =
        dataframe_or_return(df! { "x" => &[1i32, 2, 3, 4, 5] }, "build sample dataframe")
    else {
        return;
    };
    let Some(sample) = ok_or_return(
        get_dataframe_sample(&dataframe, 3),
        "sample first three rows",
    ) else {
        return;
    };
    assert_eq!(sample.len(), 3);
    assert_eq!(sample[0], vec!["1"]);
    assert_eq!(sample[2], vec!["3"]);
}

#[test]
fn sample_returns_all_when_small() {
    let Some(dataframe) =
        dataframe_or_return(df! { "x" => &[1i32, 2] }, "build short sample dataframe")
    else {
        return;
    };
    let Some(sample) = ok_or_return(get_dataframe_sample(&dataframe, 10), "sample all rows") else {
        return;
    };
    assert_eq!(sample.len(), 2);
}

#[test]
fn sample_empty_df_error() {
    let Some(dataframe) = dataframe_or_return(
        df! { "x" => Vec::<i32>::new() },
        "build empty sample dataframe",
    ) else {
        return;
    };
    assert!(get_dataframe_sample(&dataframe, 5).is_err());
}

#[path = "tableoperations/cases.rs"]
mod cases;
