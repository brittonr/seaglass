#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_transformations::registry::{get_transformation, TransformationArgs};
use std::collections::HashMap;
use std::sync::Once;

static INIT: Once = Once::new();

fn ensure_registry() {
    INIT.call_once(|| {
        seaglass_transformations::init::init_builtin_transformations();
    });
}

fn apply_transform(
    name: &str,
    df: DataFrame,
    column: &str,
    params: HashMap<String, String>,
) -> Option<DataFrame> {
    ensure_registry();
    let transformation_result = get_transformation(name);
    assert!(
        transformation_result.is_ok(),
        "registry lookup should succeed for {name}"
    );
    let Ok(transformation_option) = transformation_result else {
        return None;
    };
    assert!(
        transformation_option.is_some(),
        "{name} should be registered"
    );
    let transformation = transformation_option?;
    let args = TransformationArgs {
        column: column.to_string(),
        params,
        where_clause: None,
    };
    let expression_result = transformation.execute(&args);
    assert!(expression_result.is_ok(), "{name} execute should succeed");
    let Ok(expression) = expression_result else {
        return None;
    };
    let collect_result = df.lazy().with_column(expression).collect();
    assert!(collect_result.is_ok(), "{name} collect should succeed");
    collect_result.ok()
}

fn dataframe_or_return(result: PolarsResult<DataFrame>) -> Option<DataFrame> {
    assert!(result.is_ok(), "test fixture should build");
    result.ok()
}

fn column_or_return<'a>(df: &'a DataFrame, column_name: &str) -> Option<&'a Column> {
    let column_result = df.column(column_name);
    assert!(column_result.is_ok(), "column {column_name} should exist");
    column_result.ok()
}

fn no_params() -> HashMap<String, String> {
    HashMap::new()
}

#[test]
fn to_int_from_string() {
    let Some(df) = dataframe_or_return(df! { "val" => &["1", "2", "3"] }) else {
        return;
    };
    let Some(result) = apply_transform("ToInt", df, "val", no_params()) else {
        return;
    };
    let Some(column) = column_or_return(&result, "val") else {
        return;
    };
    assert!(column.dtype().is_integer());
}

#[test]
fn to_int_from_float() {
    let Some(df) = dataframe_or_return(df! { "val" => &[1.5f64, 2.9, 3.0] }) else {
        return;
    };
    let Some(result) = apply_transform("ToInt", df, "val", no_params()) else {
        return;
    };
    let Some(column) = column_or_return(&result, "val") else {
        return;
    };
    assert!(column.dtype().is_integer());
}

#[test]
fn to_float_from_string() {
    let Some(df) = dataframe_or_return(df! { "val" => &["1.5", "2.7", "3.0"] }) else {
        return;
    };
    let Some(result) = apply_transform("ToFloat", df, "val", no_params()) else {
        return;
    };
    let Some(column) = column_or_return(&result, "val") else {
        return;
    };
    assert!(column.dtype().is_float());
}

#[test]
fn to_float_from_int() {
    let Some(df) = dataframe_or_return(df! { "val" => &[1i64, 2, 3] }) else {
        return;
    };
    let Some(result) = apply_transform("ToFloat", df, "val", no_params()) else {
        return;
    };
    let Some(column) = column_or_return(&result, "val") else {
        return;
    };
    assert!(column.dtype().is_float());
}

#[test]
fn to_string_from_int() {
    let Some(df) = dataframe_or_return(df! { "val" => &[42i64, 99] }) else {
        return;
    };
    let Some(result) = apply_transform("ToString", df, "val", no_params()) else {
        return;
    };
    let Some(column) = column_or_return(&result, "val") else {
        return;
    };
    assert_eq!(*column.dtype(), DataType::String);
}

#[test]
fn to_string_from_float() {
    let Some(df) = dataframe_or_return(df! { "val" => &[3.14f64, 2.71] }) else {
        return;
    };
    let Some(result) = apply_transform("ToString", df, "val", no_params()) else {
        return;
    };
    let Some(column) = column_or_return(&result, "val") else {
        return;
    };
    assert_eq!(*column.dtype(), DataType::String);
}

#[test]
fn to_string_from_bool() {
    let Some(df) = dataframe_or_return(df! { "val" => &[true, false] }) else {
        return;
    };
    let Some(result) = apply_transform("ToString", df, "val", no_params()) else {
        return;
    };
    let Some(column) = column_or_return(&result, "val") else {
        return;
    };
    assert_eq!(*column.dtype(), DataType::String);
}

#[test]
fn to_boolean_from_string() {
    let Some(df) = dataframe_or_return(df! { "val" => &["true", "false", "true"] }) else {
        return;
    };
    let Some(result) = apply_transform("ToBoolean", df, "val", no_params()) else {
        return;
    };
    assert_eq!(result.height(), 3);
}

#[test]
fn type_cast_preserves_row_count() {
    let Some(df) = dataframe_or_return(df! { "val" => &["1", "2", "3", "4", "5"] }) else {
        return;
    };
    for name in ["ToInt", "ToFloat"] {
        let Some(result) = apply_transform(name, df.clone(), "val", no_params()) else {
            return;
        };
        assert_eq!(result.height(), 5, "{name} should preserve row count");
    }
}
