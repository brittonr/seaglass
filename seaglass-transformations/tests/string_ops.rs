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

fn execute_error(name: &str, params: HashMap<String, String>) -> Option<String> {
    ensure_registry();
    let lookup = get_transformation(name);
    assert!(lookup.is_ok(), "registry lookup should succeed for {name}");
    let Ok(Some(transformation)) = lookup else {
        return None;
    };
    let args = TransformationArgs {
        column: "name".to_string(),
        params,
        where_clause: None,
    };
    transformation
        .execute(&args)
        .err()
        .map(|error| error.to_string())
}

fn params(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[test]
fn substring_refuses_a_length_that_is_not_a_non_negative_integer() {
    // A length that did not parse used to be read as "no length" and the rest of the string
    // came back, with a successful run.
    for length in ["abc", "-1", "1.5", "", " 2"] {
        assert_eq!(
            execute_error("Substring", params(&[("start", "1"), ("length", length)])).as_deref(),
            Some(
                format!(
                    "Invalid parameter value '{length}' for length: must be a non-negative integer"
                )
                .as_str()
            ),
            "length = {length:?}"
        );
    }
}

#[test]
fn substring_without_a_length_runs_to_the_end_of_the_text() {
    let Some(df) = dataframe_or_return(df! { "name" => &["abcdef"] }) else {
        return;
    };
    let Some(result) = apply_transform("Substring", df, "name", params(&[("start", "2")])) else {
        return;
    };
    assert_eq!(string_values_or_return(&result, "name"), Some(vec!["cdef"]));
}

#[test]
fn split_refuses_an_index_that_is_not_a_non_negative_integer() {
    // An index that did not parse used to be read as "no index", so the column became a list
    // of every part and a CSV write failed with "CSV format does not support nested data".
    for index in ["abc", "-1", "1.5", "", " 1"] {
        assert_eq!(
            execute_error("Split", params(&[("delimiter", "-"), ("index", index)])).as_deref(),
            Some(
                format!(
                    "Invalid parameter value '{index}' for index: must be a non-negative integer"
                )
                .as_str()
            ),
            "index = {index:?}"
        );
    }
}

#[test]
fn split_with_an_index_selects_that_part() {
    let Some(df) = dataframe_or_return(df! { "name" => &["a-b-c"] }) else {
        return;
    };
    let Some(result) = apply_transform(
        "Split",
        df,
        "name",
        params(&[("delimiter", "-"), ("index", "2")]),
    ) else {
        return;
    };
    assert_eq!(string_values_or_return(&result, "name"), Some(vec!["c"]));
}

#[test]
fn replace_refuses_an_empty_search_text() {
    // An empty `from` matched between every pair of characters, so `ab` became `XaXbX`.
    let given = params(&[("from", ""), ("to", "X")]);
    assert_eq!(
        execute_error("Replace", given.clone()).as_deref(),
        Some(
            "Invalid parameter value '' for from: must not be empty; an empty search text would \
             insert the replacement between every character"
        )
    );

    ensure_registry();
    let validated = get_transformation("Replace")
        .ok()
        .flatten()
        .map(|transformation| transformation.validate_params(&given));
    assert!(
        matches!(validated, Some(Err(_))),
        "parameter validation refuses it too: {validated:?}"
    );
}
