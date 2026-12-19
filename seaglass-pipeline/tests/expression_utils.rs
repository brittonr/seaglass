#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_pipeline::expression::utils;

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn some_or_return<T>(option: Option<T>, context: &str) -> Option<T> {
    assert!(option.is_some(), "{context}");
    option
}

// --- is_column_reference ---

#[test]
fn column_ref_is_column_reference() {
    let expr = col("name");
    assert!(utils::is_column_reference(&expr));
}

#[test]
fn literal_is_not_column_reference() {
    let expr = lit(42);
    assert!(!utils::is_column_reference(&expr));
}

#[test]
fn binary_expr_is_not_column_reference() {
    let expr = col("a") + col("b");
    assert!(!utils::is_column_reference(&expr));
}

// --- extract_column_name ---

#[test]
fn extract_column_name_from_col_ref() {
    let expr = col("price");
    assert_eq!(utils::extract_column_name(&expr), Some("price".to_string()));
}

#[test]
fn extract_column_name_from_literal_returns_none() {
    let expr = lit("hello");
    assert_eq!(utils::extract_column_name(&expr), None);
}

// --- column_ref / literal / numeric_literal / boolean_literal / null_literal ---

#[test]
fn column_ref_creates_column_expr() {
    let expr = utils::column_ref("age");
    assert!(utils::is_column_reference(&expr));
    assert_eq!(utils::extract_column_name(&expr), Some("age".to_string()));
}

#[test]
fn literal_creates_string_lit() {
    let Some(df) = ok_or_return(df!("x" => [1i32]), "literal fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::literal("hello").alias("val"))
            .collect(),
        "literal expression should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("val"), "val column should exist") else {
        return;
    };
    let Some(strings) = ok_or_return(column.str(), "val column should be string") else {
        return;
    };
    let Some(value) = some_or_return(strings.get(0), "literal row should exist") else {
        return;
    };
    assert_eq!(value, "hello");
}

#[test]
fn numeric_literal_creates_f64_lit() {
    let Some(df) = ok_or_return(df!("x" => [1i32]), "numeric literal fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::numeric_literal(3.14).alias("pi"))
            .collect(),
        "numeric literal expression should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("pi"), "pi column should exist") else {
        return;
    };
    let Some(floats) = ok_or_return(column.f64(), "pi column should be f64") else {
        return;
    };
    let Some(value) = some_or_return(floats.get(0), "pi row should exist") else {
        return;
    };
    assert!((value - 3.14).abs() < f64::EPSILON);
}

#[test]
fn boolean_literal_creates_bool_lit() {
    let Some(df) = ok_or_return(df!("x" => [1i32]), "boolean literal fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::boolean_literal(true).alias("flag"))
            .collect(),
        "boolean literal expression should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("flag"), "flag column should exist") else {
        return;
    };
    let Some(flags) = ok_or_return(column.bool(), "flag column should be bool") else {
        return;
    };
    let Some(value) = some_or_return(flags.get(0), "flag row should exist") else {
        return;
    };
    assert!(value);
}

#[test]
fn null_literal_creates_null() {
    let Some(df) = ok_or_return(df!("x" => [1i32]), "null literal fixture should build") else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::null_literal().alias("n"))
            .collect(),
        "null literal expression should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("n"), "n column should exist") else {
        return;
    };
    assert_eq!(column.null_count(), 1);
}

// --- and_expressions / or_expressions ---

#[test]
fn and_expressions_combines_with_and() {
    let Some(df) = ok_or_return(
        df!("a" => [1i32, 2, 3], "b" => [10i32, 20, 30]),
        "and_expressions fixture should build",
    ) else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let conds = vec![col("a").gt(lit(1)), col("b").lt(lit(30))];
    let Some(combined) =
        some_or_return(utils::and_expressions(conds), "and expression should exist")
    else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().filter(combined).collect(),
        "and expression should collect",
    ) else {
        return;
    };
    assert_eq!(result.height(), 1);
}

#[test]
fn or_expressions_combines_with_or() {
    let Some(df) = ok_or_return(
        df!("a" => [1i32, 2, 3]),
        "or_expressions fixture should build",
    ) else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let conds = vec![col("a").eq(lit(1)), col("a").eq(lit(3))];
    let Some(combined) = some_or_return(utils::or_expressions(conds), "or expression should exist")
    else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().filter(combined).collect(),
        "or expression should collect",
    ) else {
        return;
    };
    assert_eq!(result.height(), 2);
}

#[test]
fn and_expressions_empty_returns_none() {
    assert!(utils::and_expressions(vec![]).is_none());
}

#[test]
fn or_expressions_empty_returns_none() {
    assert!(utils::or_expressions(vec![]).is_none());
}

// --- case_when ---

#[test]
fn case_when_with_else() {
    let Some(df) = ok_or_return(df!("v" => [1i32, 2, 3]), "case_when fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let expr = utils::case_when(col("v").gt(lit(2)), lit("big"), Some(lit("small"))).alias("label");
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr).collect(),
        "case_when should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("label"), "label column should exist") else {
        return;
    };
    let Some(strings) = ok_or_return(column.str(), "label column should be string") else {
        return;
    };
    let labels: Vec<&str> = strings.iter().flatten().collect();
    assert_eq!(labels, vec!["small", "small", "big"]);
}

#[test]
fn case_when_without_else_defaults_null() {
    let Some(df) = ok_or_return(df!("v" => [1i32, 5]), "case_when null fixture should build")
    else {
        return;
    };
    let expr = utils::case_when(col("v").gt(lit(3)), lit("yes"), None).alias("r");
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr).collect(),
        "case_when null should collect",
    ) else {
        return;
    };
    let Some(column_r) = ok_or_return(result.column("r"), "r column should exist") else {
        return;
    };
    let Some(first_value) = ok_or_return(column_r.get(0), "first row should exist") else {
        return;
    };
    assert_eq!(first_value, AnyValue::Null);
    let Some(strings) = ok_or_return(column_r.str(), "r column should be string") else {
        return;
    };
    let Some(second_value) = some_or_return(strings.get(1), "second row should exist") else {
        return;
    };
    assert_eq!(second_value, "yes");
}

// --- string helpers ---

#[test]
fn string_contains_literal() {
    let Some(df) = ok_or_return(
        df!("s" => ["hello world", "goodbye", "hello"]),
        "string contains fixture should build",
    ) else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .filter(utils::string_contains(utils::StringContainsArgs {
                column_name: "s",
                needle: "hello",
                is_regex: false,
            }))
            .collect(),
        "string contains should collect",
    ) else {
        return;
    };
    assert_eq!(result.height(), 2);
}

#[test]
fn string_contains_treats_metacharacters_as_text_unless_regex() {
    let Some(df) = ok_or_return(
        df!("s" => ["a.b", "ab", "a+b"]),
        "string contains fixture should build",
    ) else {
        return;
    };
    let matching_rows = |is_regex: bool| -> Option<usize> {
        ok_or_return(
            df.clone()
                .lazy()
                .filter(utils::string_contains(utils::StringContainsArgs {
                    column_name: "s",
                    needle: ".",
                    is_regex,
                }))
                .collect(),
            "string contains should collect",
        )
        .map(|result| result.height())
    };
    assert_eq!(matching_rows(false), Some(1));
    assert_eq!(matching_rows(true), Some(3));
}

#[test]
fn string_starts_with_filters() {
    let Some(df) = ok_or_return(
        df!("s" => ["abc", "abx", "xyz"]),
        "starts_with fixture should build",
    ) else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .filter(utils::string_starts_with(utils::StringAffixArgs {
                column_name: "s",
                affix: "ab",
            }))
            .collect(),
        "starts_with should collect",
    ) else {
        return;
    };
    assert_eq!(result.height(), 2);
}

#[test]
fn string_ends_with_filters() {
    let Some(df) = ok_or_return(
        df!("s" => ["test.csv", "test.json", "data.csv"]),
        "ends_with fixture should build",
    ) else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .filter(utils::string_ends_with(utils::StringAffixArgs {
                column_name: "s",
                affix: ".csv",
            }))
            .collect(),
        "ends_with should collect",
    ) else {
        return;
    };
    assert_eq!(result.height(), 2);
}

#[test]
fn string_replace_substitutes() {
    let Some(df) = ok_or_return(
        df!("s" => ["hello world"]),
        "string replace fixture should build",
    ) else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(
                utils::string_replace(utils::StringReplaceArgs {
                    column_name: "s",
                    from_text: "world",
                    to_text: "rust",
                })
                .alias("s"),
            )
            .collect(),
        "string replace should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("s"), "s column should exist") else {
        return;
    };
    let Some(strings) = ok_or_return(column.str(), "s column should be string") else {
        return;
    };
    let Some(value) = some_or_return(strings.get(0), "replaced row should exist") else {
        return;
    };
    assert_eq!(value, "hello rust");
}

#[test]
fn regex_replace_builds_expression() {
    let Some(df) = ok_or_return(
        df!("s" => ["abc123def"]),
        "regex replace fixture should build",
    ) else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let result = df
        .lazy()
        .with_column(
            utils::regex_replace(utils::RegexReplaceArgs {
                column_name: "s",
                pattern_text: r"\d+",
                replacement_text: "NUM",
            })
            .alias("s"),
        )
        .collect();
    assert!(result.is_ok());
}

#[test]
fn string_trim_removes_whitespace() {
    let Some(df) = ok_or_return(df!("s" => ["  hello  "]), "trim fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::string_trim("s").alias("s"))
            .collect(),
        "trim should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("s"), "trimmed column should exist") else {
        return;
    };
    let Some(strings) = ok_or_return(column.str(), "trimmed column should be string") else {
        return;
    };
    let Some(value) = some_or_return(strings.get(0), "trimmed row should exist") else {
        return;
    };
    assert_eq!(value, "hello");
}

#[test]
fn string_upper_case_works() {
    let Some(df) = ok_or_return(df!("s" => ["hello"]), "upper fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::string_upper_case("s").alias("s"))
            .collect(),
        "upper should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("s"), "upper column should exist") else {
        return;
    };
    let Some(strings) = ok_or_return(column.str(), "upper column should be string") else {
        return;
    };
    let Some(value) = some_or_return(strings.get(0), "upper row should exist") else {
        return;
    };
    assert_eq!(value, "HELLO");
}

#[test]
fn string_lower_case_works() {
    let Some(df) = ok_or_return(df!("s" => ["HELLO"]), "lower fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::string_lower_case("s").alias("s"))
            .collect(),
        "lower should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("s"), "lower column should exist") else {
        return;
    };
    let Some(strings) = ok_or_return(column.str(), "lower column should be string") else {
        return;
    };
    let Some(value) = some_or_return(strings.get(0), "lower row should exist") else {
        return;
    };
    assert_eq!(value, "hello");
}

#[test]
fn string_length_counts_chars() {
    let Some(df) = ok_or_return(df!("s" => ["hello", "hi"]), "length fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::string_length("s").alias("len"))
            .collect(),
        "length should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("len"), "len column should exist") else {
        return;
    };
    let Some(lengths) = ok_or_return(column.u32(), "len column should be u32") else {
        return;
    };
    let values: Vec<Option<u32>> = lengths.iter().collect();
    assert_eq!(values, vec![Some(5), Some(2)]);
}

#[test]
fn substring_with_length() {
    let Some(df) = ok_or_return(
        df!("s" => ["hello world"]),
        "substring length fixture should build",
    ) else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::substring("s", 0, Some(5)).alias("sub"))
            .collect(),
        "substring with length should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("sub"), "sub column should exist") else {
        return;
    };
    let Some(strings) = ok_or_return(column.str(), "sub column should be string") else {
        return;
    };
    let Some(value) = some_or_return(strings.get(0), "substring row should exist") else {
        return;
    };
    assert_eq!(value, "hello");
}

#[test]
fn substring_without_length() {
    let Some(df) = ok_or_return(
        df!("s" => ["hello world"]),
        "substring fixture should build",
    ) else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(result) = ok_or_return(
        df.lazy()
            .with_column(utils::substring("s", 6, None).alias("sub"))
            .collect(),
        "substring without length should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("sub"), "sub column should exist") else {
        return;
    };
    let Some(strings) = ok_or_return(column.str(), "sub column should be string") else {
        return;
    };
    let Some(value) = some_or_return(strings.get(0), "substring row should exist") else {
        return;
    };
    assert_eq!(value, "world");
}

// --- math_operation ---

#[test]
fn math_add() {
    let Some(df) = ok_or_return(df!("v" => [10.0f64]), "math add fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(expr) = ok_or_return(
        utils::math_operation(utils::MathOperationArgs {
            column_name: "v",
            operation_name: "add",
            operand: 5.0,
        }),
        "add expr should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "add should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("r"), "add result column should exist") else {
        return;
    };
    let Some(floats) = ok_or_return(column.f64(), "add result column should be f64") else {
        return;
    };
    let Some(value) = some_or_return(floats.get(0), "add result row should exist") else {
        return;
    };
    assert!((value - 15.0).abs() < f64::EPSILON);
}

#[test]
fn math_subtract() {
    let Some(df) = ok_or_return(df!("v" => [10.0f64]), "math subtract fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(expr) = ok_or_return(
        utils::math_operation(utils::MathOperationArgs {
            column_name: "v",
            operation_name: "subtract",
            operand: 3.0,
        }),
        "subtract expr should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "subtract should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("r"), "subtract result column should exist")
    else {
        return;
    };
    let Some(floats) = ok_or_return(column.f64(), "subtract result column should be f64") else {
        return;
    };
    let Some(value) = some_or_return(floats.get(0), "subtract result row should exist") else {
        return;
    };
    assert!((value - 7.0).abs() < f64::EPSILON);
}

#[test]
fn math_multiply() {
    let Some(df) = ok_or_return(df!("v" => [4.0f64]), "math multiply fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(expr) = ok_or_return(
        utils::math_operation(utils::MathOperationArgs {
            column_name: "v",
            operation_name: "multiply",
            operand: 3.0,
        }),
        "multiply expr should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "multiply should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("r"), "multiply result column should exist")
    else {
        return;
    };
    let Some(floats) = ok_or_return(column.f64(), "multiply result column should be f64") else {
        return;
    };
    let Some(value) = some_or_return(floats.get(0), "multiply result row should exist") else {
        return;
    };
    assert!((value - 12.0).abs() < f64::EPSILON);
}

#[test]
fn math_divide() {
    let Some(df) = ok_or_return(df!("v" => [10.0f64]), "math divide fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(expr) = ok_or_return(
        utils::math_operation(utils::MathOperationArgs {
            column_name: "v",
            operation_name: "divide",
            operand: 4.0,
        }),
        "divide expr should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "divide should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("r"), "divide result column should exist") else {
        return;
    };
    let Some(floats) = ok_or_return(column.f64(), "divide result column should be f64") else {
        return;
    };
    let Some(value) = some_or_return(floats.get(0), "divide result row should exist") else {
        return;
    };
    assert!((value - 2.5).abs() < f64::EPSILON);
}

#[test]
fn math_unsupported_op_errors() {
    assert!(utils::math_operation(utils::MathOperationArgs {
        column_name: "v",
        operation_name: "nope",
        operand: 1.0,
    })
    .is_err());
}

// --- datetime_operation ---

#[test]
fn datetime_year_extraction() {
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "year",
        offset_days: None,
    })
    .is_ok());
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "month",
        offset_days: None,
    })
    .is_ok());
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "day",
        offset_days: None,
    })
    .is_ok());
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "hour",
        offset_days: None,
    })
    .is_ok());
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "minute",
        offset_days: None,
    })
    .is_ok());
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "second",
        offset_days: None,
    })
    .is_ok());
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "weekday",
        offset_days: None,
    })
    .is_ok());
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "quarter",
        offset_days: None,
    })
    .is_ok());
}

#[test]
fn datetime_unsupported_op_errors() {
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "unknown",
        offset_days: None,
    })
    .is_err());
}

#[test]
fn datetime_add_days_currently_errors() {
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "add_days",
        offset_days: Some(5),
    })
    .is_err());
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "subtract_days",
        offset_days: Some(5),
    })
    .is_err());
}

#[test]
fn datetime_add_days_missing_value_errors() {
    assert!(utils::datetime_operation(utils::DateTimeOperationArgs {
        column_name: "dt",
        operation_name: "add_days",
        offset_days: None,
    })
    .is_err());
}

// --- type_conversion ---

#[test]
fn type_conversion_int() {
    let Some(df) = ok_or_return(df!("v" => ["10", "20"]), "type int fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "int",
        }),
        "int conversion should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "int conversion should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("r"), "int conversion column should exist")
    else {
        return;
    };
    let Some(ints) = ok_or_return(column.i64(), "int conversion column should be i64") else {
        return;
    };
    let values: Vec<Option<i64>> = ints.iter().collect();
    assert_eq!(values, vec![Some(10), Some(20)]);
}

#[test]
fn type_conversion_float() {
    let Some(df) = ok_or_return(df!("v" => ["3.14"]), "type float fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "float",
        }),
        "float conversion should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "float conversion should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("r"), "float conversion column should exist")
    else {
        return;
    };
    let Some(floats) = ok_or_return(column.f64(), "float conversion column should be f64") else {
        return;
    };
    let Some(value) = some_or_return(floats.get(0), "float conversion row should exist") else {
        return;
    };
    assert!((value - 3.14).abs() < 0.001);
}

#[test]
fn type_conversion_string() {
    let Some(df) = ok_or_return(df!("v" => [42i32]), "type string fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "string",
        }),
        "string conversion should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "string conversion should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("r"), "string conversion column should exist")
    else {
        return;
    };
    let Some(strings) = ok_or_return(column.str(), "string conversion column should be utf8")
    else {
        return;
    };
    let Some(value) = some_or_return(strings.get(0), "string conversion row should exist") else {
        return;
    };
    assert_eq!(value, "42");
}

#[test]
fn type_conversion_bool() {
    let Some(df) = ok_or_return(df!("v" => [1i32, 0]), "type bool fixture should build") else {
        return;
    };
    debug_assert!(df.height() > 0, "fixture should contain rows");
    let Some(expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "bool",
        }),
        "bool conversion should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "bool conversion should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("r"), "bool conversion column should exist")
    else {
        return;
    };
    let Some(bools) = ok_or_return(column.bool(), "bool conversion column should be bool") else {
        return;
    };
    let values: Vec<Option<bool>> = bools.iter().collect();
    assert_eq!(values, vec![Some(true), Some(false)]);
}

#[test]
fn type_conversion_date_parses_iso_string() {
    let Some(df) = ok_or_return(df!("v" => ["2024-01-15"]), "date fixture should build") else {
        return;
    };
    let Some(expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "date",
        }),
        "date conversion should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "date conversion should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(result.column("r"), "date conversion column should exist")
    else {
        return;
    };
    assert_eq!(column.dtype(), &DataType::Date);
    let Some(value) = ok_or_return(column.get(0), "date conversion row should exist") else {
        return;
    };
    assert_eq!(value.to_string(), "2024-01-15");
}

#[test]
fn type_conversion_date_accepts_already_parsed_date() {
    let Some(df) = ok_or_return(df!("v" => ["2024-01-15"]), "date fixture should build") else {
        return;
    };
    let Some(parse_expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "date",
        }),
        "initial date conversion should build",
    ) else {
        return;
    };
    let Some(parsed) = ok_or_return(
        df.lazy().with_column(parse_expr).collect(),
        "initial date conversion should collect",
    ) else {
        return;
    };
    let Some(reparse_expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "date",
        }),
        "repeated date conversion should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        parsed.lazy().with_column(reparse_expr).collect(),
        "repeated date conversion should collect",
    ) else {
        return;
    };

    let Some(column) = ok_or_return(result.column("v"), "date column should remain present") else {
        return;
    };
    assert_eq!(column.dtype(), &DataType::Date);
}

#[test]
fn type_conversion_date_rejects_invalid_string() {
    let Some(df) = ok_or_return(
        df!("v" => ["not-a-date"]),
        "invalid date fixture should build",
    ) else {
        return;
    };
    let Some(expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "date",
        }),
        "date conversion should build",
    ) else {
        return;
    };

    assert!(df.lazy().with_column(expr.alias("r")).collect().is_err());
}

#[test]
fn type_conversion_datetime_parses_iso_string() {
    let Some(df) = ok_or_return(
        df!("v" => ["2024-01-15 10:30:00"]),
        "datetime fixture should build",
    ) else {
        return;
    };
    let Some(expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "datetime",
        }),
        "datetime conversion should build",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        df.lazy().with_column(expr.alias("r")).collect(),
        "datetime conversion should collect",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(
        result.column("r"),
        "datetime conversion column should exist",
    ) else {
        return;
    };
    assert!(matches!(column.dtype(), DataType::Datetime(_, _)));
    let Some(value) = ok_or_return(column.get(0), "datetime conversion row should exist") else {
        return;
    };
    assert!(value.to_string().starts_with("2024-01-15 10:30:00"));
}

#[test]
fn type_conversion_datetime_rejects_invalid_string() {
    let Some(df) = ok_or_return(
        df!("v" => ["not-a-datetime"]),
        "invalid datetime fixture should build",
    ) else {
        return;
    };
    let Some(expr) = ok_or_return(
        utils::type_conversion(utils::TypeConversionArgs {
            column_name: "v",
            target_type_name: "datetime",
        }),
        "datetime conversion should build",
    ) else {
        return;
    };

    assert!(df.lazy().with_column(expr.alias("r")).collect().is_err());
}

#[test]
fn type_conversion_unsupported_errors() {
    assert!(utils::type_conversion(utils::TypeConversionArgs {
        column_name: "v",
        target_type_name: "complex",
    })
    .is_err());
}

// --- aggregation_operation ---

#[test]
fn aggregation_sum() {
    assert!(
        utils::aggregation_operation(utils::AggregationOperationArgs {
            column_name: "v",
            operation_name: "sum",
        })
        .is_ok()
    );
}

#[test]
fn aggregation_mean() {
    assert!(
        utils::aggregation_operation(utils::AggregationOperationArgs {
            column_name: "v",
            operation_name: "mean",
        })
        .is_ok()
    );
    assert!(
        utils::aggregation_operation(utils::AggregationOperationArgs {
            column_name: "v",
            operation_name: "avg",
        })
        .is_ok()
    );
}

#[test]
fn aggregation_all_ops() {
    for op in &[
        "count", "sum", "mean", "avg", "median", "min", "max", "std", "var", "first", "last",
        "unique",
    ] {
        assert!(
            utils::aggregation_operation(utils::AggregationOperationArgs {
                column_name: "v",
                operation_name: op,
            })
            .is_ok(),
            "failed for op: {}",
            op
        );
    }
}

#[test]
fn aggregation_unsupported_errors() {
    assert!(
        utils::aggregation_operation(utils::AggregationOperationArgs {
            column_name: "v",
            operation_name: "nope",
        })
        .is_err()
    );
}

// --- validate_expression ---

#[test]
fn validate_empty_column_name_errors() {
    let expr = col("");
    assert!(utils::validate_expression(&expr).is_err());
}

#[test]
fn validate_normal_column_name_ok() {
    let expr = col("name");
    assert!(utils::validate_expression(&expr).is_ok());
}

#[test]
fn validate_literal_ok() {
    let expr = lit(42);
    assert!(utils::validate_expression(&expr).is_ok());
}
