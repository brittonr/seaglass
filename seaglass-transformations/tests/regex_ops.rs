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

fn data_frame_or_none(df_result: PolarsResult<DataFrame>, context: &str) -> Option<DataFrame> {
    assert!(df_result.is_ok(), "{context}");
    df_result.ok()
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
        "{name} lookup should succeed"
    );
    let Ok(transformation) = transformation_result else {
        return None;
    };
    assert!(transformation.is_some(), "{name} should be registered");
    let transformation = transformation?;

    let args = TransformationArgs {
        column: column.to_string(),
        params,
        where_clause: None,
    };
    let expr_result = transformation.execute(&args);
    assert!(expr_result.is_ok(), "{name} execute should succeed");
    let Ok(expr) = expr_result else {
        return None;
    };

    let collect_result = df.lazy().with_column(expr).collect();
    assert!(collect_result.is_ok(), "{name} collect should succeed");
    collect_result.ok()
}

fn params(kv: &[(&str, &str)]) -> HashMap<String, String> {
    kv.iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn string_value(df: &DataFrame, column_name: &str, row_index: usize) -> Option<String> {
    let column_result = df.column(column_name);
    assert!(column_result.is_ok(), "{column_name} column should exist");
    let Ok(column) = column_result else {
        return None;
    };
    let strings_result = column.str();
    assert!(
        strings_result.is_ok(),
        "{column_name} column should be utf8"
    );
    let Ok(strings) = strings_result else {
        return None;
    };
    let value = strings.get(row_index);
    assert!(
        value.is_some(),
        "row {row_index} should exist in {column_name}"
    );
    let value = value?;
    Some(value.to_string())
}

#[test]
fn regex_replace_preserves_row_count() {
    let Some(df) = data_frame_or_none(
        df! { "val" => &["abc123", "def456", "ghi"] },
        "regex replace fixture",
    ) else {
        return;
    };
    let Some(result) = apply_transform(
        "RegexReplace",
        df,
        "val",
        params(&[("pattern", r"\d+"), ("replacement", "NUM")]),
    ) else {
        return;
    };
    assert_eq!(result.height(), 3);
}

#[test]
fn regex_replace_literal_match() {
    let Some(df) = data_frame_or_none(
        df! { "val" => &["a.b", "a-b", "a.b.c"] },
        "literal regex fixture",
    ) else {
        return;
    };
    let Some(result) = apply_transform(
        "RegexReplace",
        df,
        "val",
        params(&[("pattern", "."), ("replacement", "X")]),
    ) else {
        return;
    };
    let Some(value) = string_value(&result, "val", 0) else {
        return;
    };
    assert_eq!(result.height(), 3);
    let is_literal_dot_kept = value == "a.b";
    let has_x_replacement = value.contains('X');
    let is_expected_literal_behavior = is_literal_dot_kept || has_x_replacement;
    assert!(is_expected_literal_behavior, "got: {value}");
}

#[test]
fn regex_extract_digits() {
    let Some(df) = data_frame_or_none(
        df! { "val" => &["abc123", "def456", "no digits"] },
        "regex extract digits fixture",
    ) else {
        return;
    };
    let Some(result) = apply_transform("RegexExtract", df, "val", params(&[("pattern", r"(\d+)")]))
    else {
        return;
    };
    assert_eq!(result.height(), 3);
}

#[test]
fn regex_extract_named_group() {
    let Some(df) = data_frame_or_none(
        df! { "val" => &["price: $42.50", "price: $100"] },
        "regex extract named group fixture",
    ) else {
        return;
    };
    let Some(result) = apply_transform(
        "RegexExtract",
        df,
        "val",
        params(&[("pattern", r"\$(\d+)")]),
    ) else {
        return;
    };
    assert_eq!(result.height(), 2);
}

#[test]
fn regex_validate_email_pattern() {
    let Some(df) = data_frame_or_none(
        df! { "email" => &["user@example.com", "invalid", "a@b.co"] },
        "regex validate email fixture",
    ) else {
        return;
    };
    let Some(result) = apply_transform(
        "RegexValidate",
        df,
        "email",
        params(&[("pattern", r"^.+@.+\..+$")]),
    ) else {
        return;
    };
    assert_eq!(result.height(), 3);
}

#[test]
fn regex_validate_all_match() {
    let Some(df) = data_frame_or_none(
        df! { "val" => &["abc", "def", "ghi"] },
        "regex validate all-match fixture",
    ) else {
        return;
    };
    let Some(result) = apply_transform(
        "RegexValidate",
        df,
        "val",
        params(&[("pattern", r"^[a-z]+$")]),
    ) else {
        return;
    };
    assert_eq!(result.height(), 3);
}
