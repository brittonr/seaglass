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

fn float_values(df: &DataFrame, column_name: &str) -> Option<Vec<f64>> {
    let column_result = df.column(column_name);
    assert!(column_result.is_ok(), "{column_name} column should exist");
    let Ok(column) = column_result else {
        return None;
    };
    let floats_result = column.f64();
    assert!(floats_result.is_ok(), "{column_name} column should be f64");
    let Ok(floats) = floats_result else {
        return None;
    };
    Some(floats.into_no_null_iter().collect())
}

#[test]
fn round_transform() {
    let mut params = HashMap::new();
    params.insert("decimals".into(), "1".into());
    let Some(df) = data_frame_or_none(df! { "val" => &[1.55f64, 2.34, 3.99] }, "round fixture")
    else {
        return;
    };
    let Some(result) = apply_transform("Round", df, "val", params) else {
        return;
    };
    let Some(values) = float_values(&result, "val") else {
        return;
    };
    assert!((values[0] - 1.6).abs() < 0.01);
    assert!((values[1] - 2.3).abs() < 0.01);
    assert!((values[2] - 4.0).abs() < 0.01);
}

#[test]
fn abs_transform() {
    let Some(df) = data_frame_or_none(df! { "val" => &[-1.0f64, 2.0, -3.0] }, "abs fixture") else {
        return;
    };
    let Some(result) = apply_transform("Abs", df, "val", HashMap::new()) else {
        return;
    };
    let Some(values) = float_values(&result, "val") else {
        return;
    };
    assert_eq!(values, vec![1.0, 2.0, 3.0]);
}

#[test]
fn add_transform() {
    let mut params = HashMap::new();
    params.insert("value".into(), "10".into());
    let Some(df) = data_frame_or_none(df! { "val" => &[1.0f64, 2.0, 3.0] }, "add fixture") else {
        return;
    };
    let Some(result) = apply_transform("Add", df, "val", params) else {
        return;
    };
    let Some(values) = float_values(&result, "val") else {
        return;
    };
    assert!((values[0] - 11.0).abs() < 0.01);
    assert!((values[1] - 12.0).abs() < 0.01);
}

#[test]
fn multiply_transform() {
    let mut params = HashMap::new();
    params.insert("value".into(), "2".into());
    let Some(df) = data_frame_or_none(df! { "val" => &[5.0f64, 10.0, 15.0] }, "multiply fixture")
    else {
        return;
    };
    let Some(result) = apply_transform("Multiply", df, "val", params) else {
        return;
    };
    let Some(values) = float_values(&result, "val") else {
        return;
    };
    assert!((values[0] - 10.0).abs() < 0.01);
    assert!((values[1] - 20.0).abs() < 0.01);
}

#[test]
fn numeric_empty_dataframe() {
    let Some(df) = data_frame_or_none(df! { "val" => Vec::<f64>::new() }, "empty numeric fixture")
    else {
        return;
    };
    let Some(result) = apply_transform("Abs", df, "val", HashMap::new()) else {
        return;
    };
    assert_eq!(result.height(), 0);
}

fn execute_error(name: &str, column: &str, params: HashMap<String, String>) -> Option<String> {
    ensure_registry();
    let lookup = get_transformation(name);
    assert!(lookup.is_ok(), "{name} lookup should succeed");
    let Ok(Some(transformation)) = lookup else {
        return None;
    };
    let args = TransformationArgs {
        column: column.to_string(),
        params,
        where_clause: None,
    };
    transformation
        .execute(&args)
        .err()
        .map(|error| error.to_string())
}

#[test]
fn round_refuses_more_than_ten_decimal_places() {
    // 99 places returned 1.2340000000000002 for 1.234, and 400 places overflowed the scale
    // factor and turned every value into NaN, both with a successful run.
    for decimals in ["11", "99", "400", "4294967295"] {
        let mut params = HashMap::new();
        params.insert("decimals".to_string(), decimals.to_string());
        let message = execute_error("Round", "val", params);
        assert_eq!(
            message.as_deref(),
            Some(
                format!(
                    "Invalid parameter value '{decimals}' for decimals: must be an integer from 0 through 10"
                )
                .as_str()
            ),
            "decimals = {decimals}"
        );
    }
}

#[test]
fn round_keeps_ten_decimal_places() {
    let mut params = HashMap::new();
    params.insert("decimals".into(), "10".into());
    let Some(df) = data_frame_or_none(df! { "val" => &[1.23456789012f64] }, "ten place fixture")
    else {
        return;
    };
    let Some(result) = apply_transform("Round", df, "val", params) else {
        return;
    };
    let Some(values) = float_values(&result, "val") else {
        return;
    };
    assert_eq!(values, vec![1.2345678901]);
}
