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

fn params(kv: &[(&str, &str)]) -> HashMap<String, String> {
    kv.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn fill_null_string_column() {
    let series = Series::new("val".into(), &[Some("a"), None, Some("c")]);
    let Some(df) = dataframe_or_return(DataFrame::new(3, vec![series.into()])) else {
        return;
    };
    let Some(result) = apply_transform("FillNull", df, "val", params(&[("value", "MISSING")]))
    else {
        return;
    };
    let Some(column) = column_or_return(&result, "val") else {
        return;
    };
    assert_eq!(column.null_count(), 0);
}

#[test]
fn fill_null_numeric_column() {
    let series = Series::new("val".into(), &[Some(1i64), None, Some(3)]);
    let Some(df) = dataframe_or_return(DataFrame::new(3, vec![series.into()])) else {
        return;
    };
    let Some(result) = apply_transform("FillNull", df, "val", params(&[("value", "0")])) else {
        return;
    };
    assert_eq!(result.height(), 3);
}

#[test]
fn replace_string_values() {
    let Some(df) = dataframe_or_return(df! { "val" => &["hello world", "hello there", "goodbye"] })
    else {
        return;
    };
    let Some(result) = apply_transform(
        "Replace",
        df,
        "val",
        params(&[("from", "hello"), ("to", "hi")]),
    ) else {
        return;
    };
    let Some(column) = column_or_return(&result, "val") else {
        return;
    };
    let string_result = column.str();
    assert!(string_result.is_ok(), "val column should be string");
    let Ok(values) = string_result else {
        return;
    };
    assert_eq!(values.get(0), Some("hi world"));
    assert_eq!(values.get(1), Some("hi there"));
    assert_eq!(values.get(2), Some("goodbye"));
}

#[test]
fn replace_preserves_row_count() {
    let Some(df) = dataframe_or_return(df! { "val" => &["a", "b", "c", "d"] }) else {
        return;
    };
    let Some(result) = apply_transform("Replace", df, "val", params(&[("from", "a"), ("to", "x")]))
    else {
        return;
    };
    assert_eq!(result.height(), 4);
}
