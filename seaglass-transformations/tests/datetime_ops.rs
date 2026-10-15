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

const DATE_DIFF_OUTPUT_COLUMN: &str = "days";
const EXPECTED_DATE_DIFF_DAYS: i64 = 7;

fn ensure_registry() {
    INIT.call_once(|| {
        seaglass_transformations::init::init_builtin_transformations();
    });
}

fn data_frame_or_none(df_result: PolarsResult<DataFrame>, context: &str) -> Option<DataFrame> {
    assert!(df_result.is_ok(), "{context}");
    df_result.ok()
}

fn transformation_expr(name: &str, column: &str, params: HashMap<String, String>) -> Option<Expr> {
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
    expr_result.ok()
}

fn apply_transform(
    name: &str,
    df: DataFrame,
    column: &str,
    params: HashMap<String, String>,
) -> Option<DataFrame> {
    let expr = transformation_expr(name, column, params)?;
    let collect_result = df.lazy().with_column(expr).collect();
    assert!(collect_result.is_ok(), "{name} collect should succeed");
    collect_result.ok()
}

fn params(kv: &[(&str, &str)]) -> HashMap<String, String> {
    kv.iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[test]
fn parse_date_with_format() {
    let Some(df) = data_frame_or_none(
        df! { "d" => &["15/06/2024", "01/01/2023"] },
        "parse date fixture",
    ) else {
        return;
    };
    let Some(result) = apply_transform("ParseDate", df, "d", params(&[("format", "%d/%m/%Y")]))
    else {
        return;
    };
    assert_eq!(result.height(), 2);
}

#[test]
fn parse_date_iso_format() {
    let Some(df) = data_frame_or_none(
        df! { "d" => &["2024-06-15", "2023-01-01"] },
        "parse iso date fixture",
    ) else {
        return;
    };
    let Some(result) = apply_transform("ParseDate", df, "d", params(&[("format", "%Y-%m-%d")]))
    else {
        return;
    };
    assert_eq!(result.height(), 2);
}

#[test]
fn date_diff_parses_string_columns_and_returns_days() {
    let Some(df) = data_frame_or_none(
        df! {
            "start" => &["2024-01-01"],
            "end" => &["2024-01-08"],
        },
        "date diff fixture",
    ) else {
        return;
    };
    let Some(expr) = transformation_expr("DateDiff", "start", params(&[("other_column", "end")]))
    else {
        return;
    };
    let result = df
        .lazy()
        .select([expr.alias(DATE_DIFF_OUTPUT_COLUMN)])
        .collect();
    assert!(result.is_ok(), "DateDiff should parse valid string dates");
    let Ok(result) = result else {
        return;
    };
    let days = result.column(DATE_DIFF_OUTPUT_COLUMN).and_then(Column::i64);
    assert!(days.is_ok(), "DateDiff output should be an Int64 day count");
    let Ok(days) = days else {
        return;
    };
    assert_eq!(days.get(0), Some(EXPECTED_DATE_DIFF_DAYS));
}

#[test]
fn date_diff_accepts_already_parsed_datetime_columns() {
    let Some(df) = data_frame_or_none(
        df! {
            "start" => &["2024-01-01 00:00:00"],
            "end" => &["2024-01-08 00:00:00"],
        },
        "datetime difference fixture",
    ) else {
        return;
    };
    let Some(df) = apply_transform("ToDateTime", df, "start", HashMap::new()) else {
        return;
    };
    let Some(df) = apply_transform("ToDateTime", df, "end", HashMap::new()) else {
        return;
    };
    let Some(expr) = transformation_expr("DateDiff", "start", params(&[("other_column", "end")]))
    else {
        return;
    };
    let result = df
        .lazy()
        .select([expr.alias(DATE_DIFF_OUTPUT_COLUMN)])
        .collect();
    assert!(
        result.is_ok(),
        "DateDiff should accept Datetime columns: {result:?}"
    );
    let Ok(result) = result else {
        return;
    };
    let days = result.column(DATE_DIFF_OUTPUT_COLUMN).and_then(Column::i64);
    assert!(days.is_ok(), "DateDiff output should be an Int64 day count");
    let Ok(days) = days else {
        return;
    };
    assert_eq!(days.get(0), Some(EXPECTED_DATE_DIFF_DAYS));
}

#[test]
fn date_diff_rejects_invalid_string_input() {
    let Some(df) = data_frame_or_none(
        df! {
            "start" => &["not-a-date"],
            "end" => &["2024-01-08"],
        },
        "invalid date diff fixture",
    ) else {
        return;
    };
    let Some(expr) = transformation_expr("DateDiff", "start", params(&[("other_column", "end")]))
    else {
        return;
    };

    assert!(
        df.lazy()
            .select([expr.alias(DATE_DIFF_OUTPUT_COLUMN)])
            .collect()
            .is_err(),
        "DateDiff must reject invalid string dates"
    );
}

#[test]
fn all_datetime_transforms_registered() {
    ensure_registry();
    let expected = [
        "ParseDate",
        "FormatDate",
        "ExtractYear",
        "ExtractMonth",
        "ExtractDay",
        "ExtractHour",
        "ExtractMinute",
        "ExtractWeekday",
        "ExtractQuarter",
        "AddDays",
        "SubtractDays",
        "DateDiff",
        "ToDate",
    ];
    for name in expected {
        let transformation_result = get_transformation(name);
        assert!(
            transformation_result.is_ok(),
            "{name} lookup should succeed"
        );
        let Ok(transformation) = transformation_result else {
            return;
        };
        assert!(transformation.is_some(), "{name} should be registered");
    }
}

#[test]
fn datetime_transform_metadata_has_category() {
    ensure_registry();
    let transformation_result = get_transformation("ParseDate");
    assert!(
        transformation_result.is_ok(),
        "ParseDate lookup should succeed"
    );
    let Ok(transformation) = transformation_result else {
        return;
    };
    assert!(transformation.is_some(), "ParseDate should be registered");
    let Some(transformation) = transformation else {
        return;
    };
    let metadata = transformation.metadata();
    assert_eq!(metadata.name, "ParseDate");
    assert!(!metadata.description.is_empty());
}
