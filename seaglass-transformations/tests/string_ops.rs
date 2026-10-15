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

fn string_values_or_return<'a>(df: &'a DataFrame, column_name: &str) -> Option<Vec<&'a str>> {
    let column = column_or_return(df, column_name)?;
    let string_result = column.str();
    assert!(
        string_result.is_ok(),
        "column {column_name} should be string"
    );
    let Ok(string_column) = string_result else {
        return None;
    };
    Some(string_column.iter().flatten().collect())
}

#[test]
fn uppercase_transform() {
    let Some(df) = dataframe_or_return(df! { "name" => &["alice", "bob"] }) else {
        return;
    };
    let Some(result) = apply_transform("UpperCase", df, "name", HashMap::new()) else {
        return;
    };
    let Some(values) = string_values_or_return(&result, "name") else {
        return;
    };
    assert_eq!(values, vec!["ALICE", "BOB"]);
}

#[test]
fn lowercase_transform() {
    let Some(df) = dataframe_or_return(df! { "name" => &["ALICE", "BOB"] }) else {
        return;
    };
    let Some(result) = apply_transform("LowerCase", df, "name", HashMap::new()) else {
        return;
    };
    let Some(values) = string_values_or_return(&result, "name") else {
        return;
    };
    assert_eq!(values, vec!["alice", "bob"]);
}

#[test]
fn trim_transform() {
    let Some(df) = dataframe_or_return(df! { "val" => &["  hi  ", " lo "] }) else {
        return;
    };
    let Some(result) = apply_transform("Trim", df, "val", HashMap::new()) else {
        return;
    };
    let Some(values) = string_values_or_return(&result, "val") else {
        return;
    };
    assert_eq!(values, vec!["hi", "lo"]);
}

#[test]
fn replace_transform() {
    let mut params = HashMap::new();
    params.insert("from".into(), "foo".into());
    params.insert("to".into(), "bar".into());
    let Some(df) = dataframe_or_return(df! { "val" => &["foo baz", "foo foo"] }) else {
        return;
    };
    let Some(result) = apply_transform("Replace", df, "val", params) else {
        return;
    };
    let Some(values) = string_values_or_return(&result, "val") else {
        return;
    };
    assert_eq!(values, vec!["bar baz", "bar bar"]);
}

#[test]
fn column_count_preserved() {
    let Some(df) = dataframe_or_return(df! {
        "name" => &["alice"],
        "age" => &[30i32],
    }) else {
        return;
    };
    let Some(result) = apply_transform("UpperCase", df, "name", HashMap::new()) else {
        return;
    };
    assert_eq!(result.width(), 2);
}

#[test]
fn non_target_column_unchanged() {
    let Some(df) = dataframe_or_return(df! {
        "name" => &["alice"],
        "age" => &[30i32],
    }) else {
        return;
    };
    let Some(result) = apply_transform("UpperCase", df, "name", HashMap::new()) else {
        return;
    };
    let Some(age_column) = column_or_return(&result, "age") else {
        return;
    };
    let age_result = age_column.i32();
    assert!(age_result.is_ok(), "age column should be i32");
    let Ok(age_values) = age_result else {
        return;
    };
    assert_eq!(age_values.get(0), Some(30));
}

#[test]
fn uppercase_empty_dataframe() {
    let Some(df) = dataframe_or_return(df! { "name" => Vec::<&str>::new() }) else {
        return;
    };
    let Some(result) = apply_transform("UpperCase", df, "name", HashMap::new()) else {
        return;
    };
    assert_eq!(result.height(), 0);
}
