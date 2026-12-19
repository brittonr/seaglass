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

fn date_diff_days(start: &[&str], end: &[&str]) -> PolarsResult<Vec<Option<i64>>> {
    let df = df! { "start" => start, "end" => end }?;
    let Some(expr) = transformation_expr("DateDiff", "start", params(&[("other_column", "end")]))
    else {
        return Err(PolarsError::ComputeError("DateDiff did not build".into()));
    };
    let result = df
        .lazy()
        .select([expr.alias(DATE_DIFF_OUTPUT_COLUMN)])
        .collect()?;
    let days = result.column(DATE_DIFF_OUTPUT_COLUMN)?.i64()?;
    Ok(days.iter().collect())
}

#[test]
fn date_diff_refuses_text_that_is_not_an_iso_date() {
    // Format inference read `01/02/2024` day-first, so a pair of month-first dates such as
    // `01/02/2024` and `03/02/2024` gave 2 days (1 to 3 February) instead of 59 (2 January to
    // 2 March), with no error. Only `start` is non-ISO here, so the message must name it.
    for start in ["01/02/2024", "15/01/2024", "2024/01/15", "15-01-2024"] {
        let error = date_diff_days(&[start], &["2024-03-02"]).expect_err("non-ISO text is refused");
        let message = error.to_string();
        assert!(
            message.contains("ISO 8601")
                && message.contains("column 'start'")
                && message.contains(&format!("'{start}'")),
            "{start}: {message}"
        );
    }
}

#[test]
fn date_diff_reads_iso_dates_and_date_times_from_text() {
    // Each column holds one layout: the format is inferred once per column.
    for (start, end, expected) in [
        ("2024-01-01", "2024-01-08", 7),
        ("2024-01-15 13:45:30", "2024-01-16 01:00:00", 1),
        ("2024-01-15T00:00:00", "2024-01-15T12:00:00", 0),
        ("2024-03-01", "2024-02-28", -2),
    ] {
        let days = date_diff_days(&[start], &[end]);
        assert_eq!(days.expect("ISO text is read"), [Some(expected)], "{start} to {end}");
    }
}

#[test]
fn component_extraction_names_the_conversion_when_the_column_is_text() {
    // A CSV column of ISO dates loads as text, and Polars answered
    // `` `year` operation not supported for dtype `str` `` without naming the fix.
    let Some(df) = data_frame_or_none(
        df! { "order_date" => &["2024-01-01"] },
        "text date fixture",
    ) else {
        return;
    };
    for name in [
        "ExtractYear",
        "ExtractMonth",
        "ExtractDay",
        "ExtractHour",
        "ExtractMinute",
        "ExtractWeekday",
        "ExtractQuarter",
    ] {
        let Some(expr) = transformation_expr(name, "order_date", params(&[])) else {
            return;
        };
        let error = df
            .clone()
            .lazy()
            .with_column(expr)
            .collect()
            .expect_err("text is not a temporal column");
        let message = error.to_string();
        assert!(
            message.contains(name)
                && message.contains("column 'order_date'")
                && message.contains("ParseDate"),
            "{name}: {message}"
        );
    }
}

#[test]
fn component_extraction_reads_a_parsed_date_column() {
    let Some(df) = data_frame_or_none(
        df! { "order_date" => &["2024-01-01", "2024-01-07"] },
        "weekday fixture",
    ) else {
        return;
    };
    let Some(parse) = transformation_expr(
        "ParseDate",
        "order_date",
        params(&[("format", "%Y-%m-%d")]),
    ) else {
        return;
    };
    let Some(weekday) = transformation_expr("ExtractWeekday", "order_date", params(&[])) else {
        return;
    };
    let result = df
        .lazy()
        .with_column(parse)
        .select([weekday.alias("weekday").cast(DataType::Int64)])
        .collect()
        .expect("a parsed date column is extractable");
    let days = result
        .column("weekday")
        .and_then(Column::i64)
        .expect("the cast weekday column is Int64");
    // 2024-01-01 is a Monday, so the numbering starts at 1 for Monday.
    assert_eq!(days.get(0), Some(1));
    assert_eq!(days.get(1), Some(7));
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
