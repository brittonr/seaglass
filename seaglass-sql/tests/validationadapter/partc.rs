#[test]
fn validation_character_casts_apply_unicode_bounds_and_fixed_width_padding() {
    use seaglass_sql::adapters::AdapterValue;
    let data = row(&[
        ("raw", AdapterValue::String("é😊a".into())),
        ("short", AdapterValue::String("x".into())),
        ("empty", AdapterValue::String(String::new())),
        ("spaces", AdapterValue::String("  a ".into())),
        ("number", AdapterValue::Integer(123)),
        ("missing", AdapterValue::Null),
    ]);
    for (expression, expected) in [
        ("CAST(raw AS VARCHAR(2))", "é😊"),
        ("CAST(raw AS CHAR(4))", "é😊a "),
        ("CAST(short AS CHAR(4))", "x   "),
        ("CAST(empty AS CHAR(4))", "    "),
        ("CAST(raw AS STRING(1))", "é"),
        ("CAST(raw AS CHAR(0))", ""),
        ("CAST(raw AS VARCHAR(0))", ""),
        ("CAST(raw AS VARCHAR(2 CHARACTERS))", "é😊"),
        ("CAST(raw AS VARCHAR(9223372036854775807))", "é😊a"),
        ("CAST(spaces AS VARCHAR(2))", "  "),
        ("CAST(number AS CHAR(5))", "123  "),
        ("VARCHAR(2) 'é😊a'", "é😊"),
        ("CHAR(4) 'x'", "x   "),
        ("VARCHAR(2) '  a '", "  "),
    ] {
        assert_eq!(evaluate_expression(expression, &data), AdapterValue::String(expected.to_string()), "{expression}");
    }
    assert_eq!(evaluate_expression("CAST(missing AS CHAR(4))", &data), AdapterValue::Null);
}

#[test]
fn validation_character_casts_refuse_unsupported_units_even_for_null_inputs() {
    let data = row(&[
        ("raw", seaglass_sql::adapters::AdapterValue::String("é😊a".into())),
        ("missing", seaglass_sql::adapters::AdapterValue::Null),
    ]);
    for target in ["VARCHAR(2 OCTETS)", "CHAR(2 OCTETS)", "VARCHAR(18446744073709551615)",
        "CHAR(18446744073709551615)", "STRING(18446744073709551615)"] {
        for input in ["raw", "missing"] {
            let expression = format!("CAST({input} AS {target})");
            let error = must_err(seaglass_sql::adapters::ValidationAdapter::new()
                .evaluate_expression(&expression, &data), "unsupported character cast bounds");
            assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{expression}: {error}");
        }
    }
}

#[test]
fn scalar_casts_reject_format_clauses_instead_of_ignoring_them() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    let data = row(&[("raw", AdapterValue::String("2024-01-02".into())), ("quantity", AdapterValue::Integer(42)), ("nil", AdapterValue::Null)]);
    for expression in [
        "CAST(raw AS DATE FORMAT 'YYYY-MM-DD')", "CAST(quantity AS VARCHAR FORMAT 'XX')",
        "CAST(nil AS BIGINT FORMAT '99')", "CAST(NULL AS DATE FORMAT '')",
        "CAST(missing AS VARCHAR FORMAT 'XX')",
        "COALESCE(CAST(quantity AS VARCHAR FORMAT 'XX'), 'fallback')",
    ] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::UnsupportedOperation(_))), "{expression}");
    }
    for (expression, expected) in [
        ("CAST(raw AS DATE)", AdapterValue::Date("2024-01-02".into())),
        ("CAST(quantity AS VARCHAR)", AdapterValue::String("42".into())),
        ("CAST(nil AS BIGINT)", AdapterValue::Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
}

#[test]
fn evaluate_length_function() {
    let data = row(&[(
        "name",
        seaglass_sql::adapters::AdapterValue::String("Alice".into()),
    )]);
    let result = evaluate_expression("LENGTH(name)", &data);
    assert_eq!(result, seaglass_sql::adapters::AdapterValue::Integer(5));

    let unicode = row(&[(
        "name",
        seaglass_sql::adapters::AdapterValue::String("日本".into()),
    )]);
    assert_eq!(
        evaluate_expression("LENGTH(name)", &unicode),
        seaglass_sql::adapters::AdapterValue::Integer(2),
        "LENGTH counts characters, not UTF-8 bytes"
    );
    assert_eq!(
        evaluate_expression("CHAR_LENGTH(name)", &unicode),
        seaglass_sql::adapters::AdapterValue::Integer(2),
        "CHAR_LENGTH is the documented alias"
    );
}

#[test]
fn validation_date_comparisons_match_the_translator() {
    let data = row(&[
        (
            "d",
            seaglass_sql::adapters::AdapterValue::Date("2024-01-15".into()),
        ),
        (
            "dt",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-01-15 12:00:00".into(),
            ),
        ),
        (
            "s",
            seaglass_sql::adapters::AdapterValue::String("2024-01-15".into()),
        ),
    ]);
    for (expression, expected) in [
        ("d = '2024-01-15'", true),
        ("d = s", true),
        ("d < '2024-02-01'", true),
        ("d >= '2024-01-15'", true),
        ("d = dt", false),
        ("dt > '2024-01-15'", true),
        ("dt <= '2024-01-15 12:00:00'", true),
    ] {
        assert_eq!(
            validate_row(expression, &data),
            expected,
            "{expression}"
        );
    }

    let slashed = row(&[(
        "d",
        seaglass_sql::adapters::AdapterValue::Date("01/02/2024".into()),
    )]);
    assert_eq!(
        evaluate_expression("CAST(d AS DATE)", &slashed),
        seaglass_sql::adapters::AdapterValue::Date("2024-02-01".into())
    );
    assert_eq!(
        evaluate_expression("YEAR(d)", &slashed),
        seaglass_sql::adapters::AdapterValue::Integer(2024)
    );
    assert!(validate_row(
        "d = CAST('2024-02-01' AS DATE)",
        &slashed
    ));

    for expression in ["d < 'not-a-date'", "d = 'not-a-date'"] {
        let error = seaglass_sql::adapters::ValidationAdapter::new()
            .validate_row(expression, &data)
            .expect_err("an invalid date comparison should fail");
        assert!(error.to_string().contains("date"), "{expression}: {error}");
    }
}

#[test]
fn validation_date_casts_match_the_translator() {
    let data = row(&[
        (
            "date",
            seaglass_sql::adapters::AdapterValue::String("2024-02-29".into()),
        ),
        (
            "datetime",
            seaglass_sql::adapters::AdapterValue::String("2024-02-29 13:45:30".into()),
        ),
        (
            "n",
            seaglass_sql::adapters::AdapterValue::Null,
        ),
        (
            "rfc",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-02-29T13:45:30Z".into(),
            ),
        ),
    ]);
    for (expression, expected) in [
        (
            "CAST(date AS DATE)",
            seaglass_sql::adapters::AdapterValue::Date("2024-02-29".into()),
        ),
        (
            "CAST('01/02/2024' AS DATE)",
            seaglass_sql::adapters::AdapterValue::Date("2024-02-01".into()),
        ),
        (
            "CAST('2024/01/02' AS DATE)",
            seaglass_sql::adapters::AdapterValue::Date("2024-01-02".into()),
        ),
        (
            "CAST('01-02-2024' AS DATE)",
            seaglass_sql::adapters::AdapterValue::Date("2024-02-01".into()),
        ),
        (
            "CAST('2024.01.02' AS DATE)",
            seaglass_sql::adapters::AdapterValue::Date("2024-01-02".into()),
        ),
        (
            "CAST('02.01.2024' AS DATE)",
            seaglass_sql::adapters::AdapterValue::Date("2024-01-02".into()),
        ),
        (
            "CAST('01/02/24' AS DATE)",
            seaglass_sql::adapters::AdapterValue::Date("0024-02-01".into()),
        ),
        (
            "CAST('24/01/02' AS DATE)",
            seaglass_sql::adapters::AdapterValue::Date("0002-01-24".into()),
        ),
        (
            "CAST(rfc AS DATE)",
            seaglass_sql::adapters::AdapterValue::Date("2024-02-29".into()),
        ),
        (
            "CAST(datetime AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-02-29 13:45:30.000000".into(),
            ),
        ),
        (
            "YEAR(CAST(date AS DATE))",
            seaglass_sql::adapters::AdapterValue::Integer(2024),
        ),
        (
            "HOUR(CAST(datetime AS DATETIME))",
            seaglass_sql::adapters::AdapterValue::Integer(13),
        ),
        ("CAST(n AS DATE)", seaglass_sql::adapters::AdapterValue::Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }

    let bad = row(&[(
        "date",
        seaglass_sql::adapters::AdapterValue::String("2024-13-01".into()),
    )]);
    for expression in [
        "CAST(date AS DATE)",
        "CAST('03/25/2024' AS DATE)",
    ] {
        let error = seaglass_sql::adapters::ValidationAdapter::new()
            .evaluate_expression(expression, &bad)
            .expect_err("an invalid date must fail the rule");
        assert!(error.to_string().contains("Invalid date format"), "{expression}: {error}");
    }
}

#[test]
fn validation_casts_match_the_translator() {
    let data = row(&[
        ("age", seaglass_sql::adapters::AdapterValue::String("42".into())),
        ("bad", seaglass_sql::adapters::AdapterValue::String("abc".into())),
        ("f", seaglass_sql::adapters::AdapterValue::Float(2.9)),
        ("n", seaglass_sql::adapters::AdapterValue::Null),
        (
            "out_of_range",
            seaglass_sql::adapters::AdapterValue::Float(9_223_372_036_854_775_808.0),
        ),
        (
            "whole_float",
            seaglass_sql::adapters::AdapterValue::Float(2.0),
        ),
        (
            "large_float",
            seaglass_sql::adapters::AdapterValue::Float(1e20),
        ),
    ]);
    for (expression, expected) in [
        (
            "CAST(age AS INT)",
            seaglass_sql::adapters::AdapterValue::Integer(42),
        ),
        (
            "CAST(f AS INT)",
            seaglass_sql::adapters::AdapterValue::Integer(2),
        ),
        (
            "CAST(f AS DOUBLE)",
            seaglass_sql::adapters::AdapterValue::Float(2.9),
        ),
        (
            "CAST(age AS VARCHAR)",
            seaglass_sql::adapters::AdapterValue::String("42".into()),
        ),
        (
            "CAST(whole_float AS VARCHAR)",
            seaglass_sql::adapters::AdapterValue::String("2.0".into()),
        ),
        (
            "CAST(CAST('2024-02-29 13:45:30' AS DATETIME) AS VARCHAR)",
            seaglass_sql::adapters::AdapterValue::String(
                "2024-02-29 13:45:30.000000".into(),
            ),
        ),
        (
            "CAST('2024-02-29 13:45:30.123456' AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-02-29 13:45:30.123456".into(),
            ),
        ),
        (
            "CAST('2024-02-29T13:45:30.123456' AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-02-29 13:45:30.123456".into(),
            ),
        ),
        (
            "CAST('2024.01.01 12:00:00' AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-01-01 12:00:00.000000".into(),
            ),
        ),
        (
            "CAST('2024-01-01 12:00' AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-01-01 12:00:00.000000".into(),
            ),
        ),
        (
            "CAST('2024-01-01 12:00:00.123456789' AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-01-01 12:00:00.123456".into(),
            ),
        ),
        (
            "CAST('2024-01-01 23:59:60' AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-01-02 00:00:00.000000".into(),
            ),
        ),
        (
            "CAST('2024-01-01 23:59:60.5' AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-01-02 00:00:00.500000".into(),
            ),
        ),
        (
            "CAST('01/02/2024 12:00:00' AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-02-01 12:00:00.000000".into(),
            ),
        ),
        (
            "CAST('29/02/2024' AS DATETIME)",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-02-29 00:00:00.000000".into(),
            ),
        ),
        (
            "CAST(large_float AS VARCHAR)",
            seaglass_sql::adapters::AdapterValue::String("1e+20".into()),
        ),
        ("CAST(bad AS INT)", seaglass_sql::adapters::AdapterValue::Null),
        ("CAST(n AS INT)", seaglass_sql::adapters::AdapterValue::Null),
        (
            "CAST(out_of_range AS INT)",
            seaglass_sql::adapters::AdapterValue::Null,
        ),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert_eq!(
        evaluate_expression("CAST(age AS INT) >= 18", &data), seaglass_sql::adapters::AdapterValue::Boolean(true)
    );
}

#[test]
fn validation_type_checks_match_the_translator() {
    let data = row(&[
        (
            "date",
            seaglass_sql::adapters::AdapterValue::String("2024-02-29".into()),
        ),
        (
            "datetime",
            seaglass_sql::adapters::AdapterValue::String("2024-02-29 13:45:30".into()),
        ),
        (
            "bool",
            seaglass_sql::adapters::AdapterValue::String(" YES ".into()),
        ),
        ("bad", seaglass_sql::adapters::AdapterValue::String("2".into())),
        ("n", seaglass_sql::adapters::AdapterValue::Null),
    ]);
    for (expression, expected) in [
        ("IS_DATE(date)", true),
        ("IS_DATE(datetime)", true),
        ("IS_DATETIME(date)", false),
        ("IS_DATETIME(datetime)", true),
        ("IS_DATETIME('2024-01-15 10:30:00.123')", true),
        ("IS_BOOLEAN(bool)", true),
        ("IS_BOOLEAN(bad)", false),
        ("IS_BOOLEAN(n)", false),
        ("IS_DATE(n)", false),
        ("IS_DATETIME(n)", false),
    ] {
        assert_eq!(
            evaluate_expression(expression, &data),
            seaglass_sql::adapters::AdapterValue::Boolean(expected),
            "{expression}"
        );
    }
}

#[test]
fn validation_date_components_match_the_translator() {
    let data = row(&[
        (
            "d",
            seaglass_sql::adapters::AdapterValue::Date("2024-02-29".into()),
        ),
        (
            "dt",
            seaglass_sql::adapters::AdapterValue::DateTime(
                "2024-02-29 13:45:30".into(),
            ),
        ),
        ("n", seaglass_sql::adapters::AdapterValue::Null),
    ]);
    for (expression, expected) in [
        ("YEAR(d)", 2024),
        ("MONTH(d)", 2),
        ("DAY(d)", 29),
        ("YEAR(dt)", 2024),
        ("MONTH(dt)", 2),
        ("DAY(dt)", 29),
        ("HOUR(dt)", 13),
        ("MINUTE(dt)", 45),
        ("SECOND(dt)", 30),
    ] {
        assert_eq!(
            evaluate_expression(expression, &data),
            seaglass_sql::adapters::AdapterValue::Integer(expected),
            "{expression}"
        );
    }
    for expression in ["YEAR(n)", "MONTH(n)", "DAY(n)", "HOUR(n)", "MINUTE(n)", "SECOND(n)"] {
        assert_eq!(
            evaluate_expression(expression, &data),
            seaglass_sql::adapters::AdapterValue::Null,
            "{expression}"
        );
    }
    for expression in ["HOUR(d)", "MINUTE(d)", "SECOND(d)"] {
        let error = seaglass_sql::adapters::ValidationAdapter::new()
            .evaluate_expression(expression, &data)
            .expect_err("time parts need a datetime");
        assert!(error.to_string().contains("requires a datetime"), "{error}");
    }
}

#[test]
fn validation_numeric_functions_match_the_translator() {
    let data = row(&[
        ("i", seaglass_sql::adapters::AdapterValue::Integer(-7)),
        ("f", seaglass_sql::adapters::AdapterValue::Float(2.5)),
        ("n", seaglass_sql::adapters::AdapterValue::Null),
    ]);
    for (expression, expected) in [
        ("FLOOR(f)", seaglass_sql::adapters::AdapterValue::Float(2.0)),
        ("CEIL(f)", seaglass_sql::adapters::AdapterValue::Float(3.0)),
        ("FLOOR(i)", seaglass_sql::adapters::AdapterValue::Integer(-7)),
        ("ROUND(f, 0)", seaglass_sql::adapters::AdapterValue::Float(3.0)),
        ("ROUND(f)", seaglass_sql::adapters::AdapterValue::Float(3.0)),
        ("SQRT(9)", seaglass_sql::adapters::AdapterValue::Float(3.0)),
        ("FLOOR('4.7')", seaglass_sql::adapters::AdapterValue::Float(4.0)),
        ("CEIL('4.2')", seaglass_sql::adapters::AdapterValue::Float(5.0)),
        ("SQRT('9')", seaglass_sql::adapters::AdapterValue::Float(3.0)),
        ("POWER('2', '3')", seaglass_sql::adapters::AdapterValue::Float(8.0)),
        ("FLOOR(' 4.7 ')", seaglass_sql::adapters::AdapterValue::Float(4.0)),
        ("CEIL(' 4.2 ')", seaglass_sql::adapters::AdapterValue::Float(5.0)),
        ("SQRT(' 9 ')", seaglass_sql::adapters::AdapterValue::Float(3.0)),
        ("POWER(' 2 ', ' 3 ')", seaglass_sql::adapters::AdapterValue::Float(8.0)),
        ("FLOOR(TRUE)", seaglass_sql::adapters::AdapterValue::Float(1.0)),
        ("SQRT(TRUE)", seaglass_sql::adapters::AdapterValue::Float(1.0)),
        ("POWER(TRUE, 2)", seaglass_sql::adapters::AdapterValue::Float(1.0)),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(matches!(
        evaluate_expression("SQRT(i)", &data),
        seaglass_sql::adapters::AdapterValue::Float(value) if value.is_nan()
    ));
    assert_eq!(
        evaluate_expression("POWER(2, 3)", &data),
        seaglass_sql::adapters::AdapterValue::Float(8.0)
    );
    for expression in [
        "FLOOR(n)",
        "ROUND(n, 2)",
        "SQRT(n)",
        "POWER(n, 2)",
        "FLOOR('not-a-number')",
        "SQRT('not-a-number')",
        "POWER('2', 'not-a-number')",
    ] {
        assert_eq!(
            evaluate_expression(expression, &data),
            seaglass_sql::adapters::AdapterValue::Null,
            "{expression}"
        );
    }

    let error = seaglass_sql::adapters::ValidationAdapter::new()
        .evaluate_expression("ROUND(f, 16)", &data)
        .expect_err("out-of-range precision is refused");
    assert!(error.to_string().contains("from -18 through 15"), "{error}");
}

#[test]
fn validation_abs_handles_numbers_and_minimums() {
    let data = row(&[
        ("i", seaglass_sql::adapters::AdapterValue::Integer(-7)),
        ("f", seaglass_sql::adapters::AdapterValue::Float(-1.5)),
        ("n", seaglass_sql::adapters::AdapterValue::Null),
    ]);
    assert_eq!(
        evaluate_expression("ABS(i)", &data),
        seaglass_sql::adapters::AdapterValue::Integer(7)
    );
    assert_eq!(
        evaluate_expression("ABS(f)", &data),
        seaglass_sql::adapters::AdapterValue::Float(1.5)
    );
    assert_eq!(
        evaluate_expression("ABS(n)", &data),
        seaglass_sql::adapters::AdapterValue::Null
    );

    let minimum = row(&[(
        "i",
        seaglass_sql::adapters::AdapterValue::Integer(i64::MIN),
    )]);
    let error = seaglass_sql::adapters::ValidationAdapter::new()
        .evaluate_expression("ABS(i)", &minimum)
        .expect_err("minimum abs overflows");
    assert!(
        error.to_string().contains("ABS cannot represent the minimum signed integer"),
        "{error}"
    );
}

#[test]
fn validation_coalesce_returns_the_first_non_null() {
    let null_name = row(&[("name", seaglass_sql::adapters::AdapterValue::Null)]);
    assert_eq!(
        evaluate_expression("COALESCE(name, 'fallback')", &null_name),
        seaglass_sql::adapters::AdapterValue::String("fallback".into())
    );

    let present = row(&[(
        "name",
        seaglass_sql::adapters::AdapterValue::String("Alice".into()),
    )]);
    assert_eq!(
        evaluate_expression("COALESCE(name, 'fallback')", &present),
        seaglass_sql::adapters::AdapterValue::String("Alice".into())
    );
    assert_eq!(
        evaluate_expression("COALESCE(name, NULL)", &null_name),
        seaglass_sql::adapters::AdapterValue::Null
    );
}

#[test]
fn validation_substring_functions_match_the_translator() {
    let data = row(&[(
        "text",
        seaglass_sql::adapters::AdapterValue::String("abcdef".into()),
    )]);
    for (expression, expected) in [
        ("SUBSTRING(text, 1, 3)", "abc"),
        ("SUBSTR(text, 2)", "bcdef"),
        ("SUBSTRING(text, 0, 3)", ""),
        ("SUBSTR(text, 0)", ""),
        ("SUBSTRING(text, -2, 3)", "ef"),
        ("SUBSTR(text, -1)", "f"),
        ("SUBSTRING(text, -6, 2)", "ab"),
        ("SUBSTRING(text FROM -2 FOR 3)", "ef"),
        ("SUBSTRING(text FROM 0 FOR 3)", ""),
        ("SUBSTRING(text, -7, 2)", ""),
        ("SUBSTRING(text, 2, 0)", ""),
        ("SUBSTRING(text, 2, -1)", ""),
        ("SUBSTRING(text FROM 2 FOR -2)", ""),
        ("SUBSTRING(text, 10, 2)", ""),
    ] {
        assert_eq!(
            evaluate_expression(expression, &data),
            seaglass_sql::adapters::AdapterValue::String(expected.to_string()),
            "{expression}"
        );
    }
}

#[test]
fn scalar_substring_nulls_do_not_hide_invalid_operand_roles() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    for invalid in [AdapterValue::Integer(42), AdapterValue::Float(1.5), AdapterValue::Boolean(true), AdapterValue::Date("2024-01-02".into()), AdapterValue::DateTime("2024-01-02 03:04:05".into()), AdapterValue::List(vec![AdapterValue::Integer(1)])] {
        let data = row(&[("invalid", invalid), ("nil", AdapterValue::Null)]);
        for function in ["SUBSTR", "SUBSTRING"] {
            for expression in [format!("{function}(invalid, NULL)"), format!("{function}(invalid, nil, 2)")] {
                assert!(matches!(adapter.evaluate_expression(&expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}: {data:?}");
                assert!(adapter.validate_row(&format!("{expression} IS NULL"), &data).is_err(), "{expression}");
            }
        }
    }
    for invalid in [AdapterValue::String("2".into()), AdapterValue::Float(2.0), AdapterValue::Boolean(true), AdapterValue::Date("2024-01-02".into()), AdapterValue::DateTime("2024-01-02 03:04:05".into()), AdapterValue::List(vec![AdapterValue::Integer(1)])] {
        let data = row(&[("invalid", invalid), ("nil", AdapterValue::Null)]);
        for function in ["SUBSTR", "SUBSTRING"] {
            for expression in [format!("{function}(NULL, invalid)"), format!("{function}(nil, invalid, 2)"), format!("{function}('abc', NULL, invalid)"), format!("{function}(NULL, 1, invalid)"), format!("{function}(nil, nil, invalid)")] {
                assert!(matches!(adapter.evaluate_expression(&expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}: {data:?}");
                assert!(adapter.validate_row(&format!("{expression} IS NULL"), &data).is_err(), "{expression}");
            }
        }
        for expression in ["SUBSTRING(nil FROM invalid)", "SUBSTRING(nil FROM 1 FOR invalid)", "SUBSTRING('abc' FROM nil FOR invalid)"] {
            assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}: {data:?}");
        }
    }
}

#[test]
fn scalar_substring_preserves_valid_nulls_unicode_bounds_and_binding_errors() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    let data = row(&[("nil", AdapterValue::Null), ("text", AdapterValue::String("aé😊z".into()))]);
    for function in ["SUBSTR", "SUBSTRING"] {
        for arguments in ["NULL, 1", "text, NULL", "text, 1, NULL", "nil, nil, nil", "nil, 1, 2", "nil, 1, NULL", "nil, nil, 2"] {
            let expression = format!("{function}({arguments})");
            assert_eq!(evaluate_expression(&expression, &data), AdapterValue::Null, "{expression}");
            assert!(validate_row(&format!("{expression} IS NULL"), &data), "{expression}");
        }
        for (arguments, expected) in [("text, 2, 2", "é😊"), ("text, -2", "😊z"), ("text, 0, 2", ""), ("text, 2, -1", ""), ("text, -9223372036854775808, 2", ""), ("text, 2, 9223372036854775807", "é😊z")] {
            let expression = format!("{function}({arguments})");
            assert_eq!(evaluate_expression(&expression, &data), AdapterValue::String(expected.into()), "{expression}");
        }
        for arguments in ["NULL, missing", "nil, 1, missing", "missing, nil"] {
            let expression = format!("{function}({arguments})");
            assert!(matches!(adapter.evaluate_expression(&expression, &data), Err(ExpressionError::ColumnNotFound(_))), "{expression}");
        }
    }
    assert_eq!(evaluate_expression("SUBSTRING(text FROM 2 FOR 2)", &data), AdapterValue::String("é😊".into()));
    assert_eq!(evaluate_expression("SUBSTRING(nil FROM 1 FOR 2)", &data), AdapterValue::Null);
    assert!(matches!(adapter.evaluate_expression("SUBSTRING(nil FROM 1 FOR missing)", &data), Err(ExpressionError::ColumnNotFound(_))));
}

#[test]
fn validation_trim_replace_and_concat_functions() {
    let data = row(&[
        (
            "name",
            seaglass_sql::adapters::AdapterValue::String("  Alice  ".into()),
        ),
        (
            "phone",
            seaglass_sql::adapters::AdapterValue::String("123-456".into()),
        ),
        (
            "suffix",
            seaglass_sql::adapters::AdapterValue::String("!".into()),
        ),
    ]);
    for (expression, expected) in [
        ("TRIM(name)", "Alice"),
        ("LTRIM(name)", "Alice  "),
        ("RTRIM(name)", "  Alice"),
        ("REPLACE(phone, '-', '')", "123456"),
        ("REPLACE(name, '', '!')", "  Alice  "),
        ("REPLACE('a.b', '.', 'x')", "axb"),
        ("REPLACE('a[b', '[', 'x')", "axb"),
        ("CONCAT(name, suffix)", "  Alice  !"),
    ] {
        assert_eq!(
            evaluate_expression(expression, &data),
            seaglass_sql::adapters::AdapterValue::String(expected.to_string()),
            "{expression}"
        );
    }
}

#[test]
fn string_functions_propagate_null_like_sql() {
    let data = row(&[("name", seaglass_sql::adapters::AdapterValue::Null)]);
    for expression in [
        "LENGTH(name)",
        "UPPER(name)",
        "LOWER(name)",
        "TRIM(name)",
        "REPLACE(name, 'a', 'b')",
    ] {
        assert_eq!(
            evaluate_expression(expression, &data),
            seaglass_sql::adapters::AdapterValue::Null,
            "{expression}"
        );
    }
    assert_eq!(
        evaluate_expression("CONCAT(name, '!')", &data),
        seaglass_sql::adapters::AdapterValue::String("!".into())
    );
}

#[test]
fn evaluate_upper_function() {
    let data = row(&[(
        "name",
        seaglass_sql::adapters::AdapterValue::String("alice".into()),
    )]);
    let result = evaluate_expression("UPPER(name)", &data);
    assert_eq!(
        result,
        seaglass_sql::adapters::AdapterValue::String("ALICE".into())
    );
}

#[test]
fn evaluate_lower_function() {
    let data = row(&[(
        "name",
        seaglass_sql::adapters::AdapterValue::String("ALICE".into()),
    )]);
    let result = evaluate_expression("LOWER(name)", &data);
    assert_eq!(
        result,
        seaglass_sql::adapters::AdapterValue::String("alice".into())
    );
}

#[test]
fn evaluate_is_numeric_true() {
    let data = row(&[(
        "val",
        seaglass_sql::adapters::AdapterValue::String("123.45".into()),
    )]);
    let result = evaluate_expression("IS_NUMERIC(val)", &data);
    assert_eq!(result, seaglass_sql::adapters::AdapterValue::Boolean(true));
}

#[test]
fn evaluate_is_numeric_trims_surrounding_whitespace() {
    let data = row(&[(
        "val",
        seaglass_sql::adapters::AdapterValue::String(" 123.45 ".into()),
    )]);
    let result = evaluate_expression("IS_NUMERIC(val)", &data);
    assert_eq!(result, seaglass_sql::adapters::AdapterValue::Boolean(true));
}

#[test]
fn evaluate_is_numeric_false() {
    let data = row(&[(
        "val",
        seaglass_sql::adapters::AdapterValue::String("abc".into()),
    )]);
    let result = evaluate_expression("IS_NUMERIC(val)", &data);
    assert_eq!(result, seaglass_sql::adapters::AdapterValue::Boolean(false));
}

// --- ValidationContext: aggregates ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn context_aggregate_lookup() {
    let mut context = seaglass_sql::adapters::ValidationContext::new();
    context.set_aggregate(
        "AVG(salary)",
        seaglass_sql::adapters::AdapterValue::Float(75000.0),
    );

    let data = row(&[(
        "salary",
        seaglass_sql::adapters::AdapterValue::Float(80000.0),
    )]);
    assert!(validate_row_with_context(
        "salary > AVG(salary)",
        &data,
        &context,
    ));
}

// --- ValidationContext: windows ---

#[test]
fn context_window_lookup() {
    let mut context = seaglass_sql::adapters::ValidationContext::new();
    context.set_window_value(
        "ROW_NUMBER() OVER (ORDER BY id)",
        0u32,
        seaglass_sql::adapters::AdapterValue::Integer(1),
    );
    context.set_window_value(
        "ROW_NUMBER() OVER (ORDER BY id)",
        1u32,
        seaglass_sql::adapters::AdapterValue::Integer(2),
    );
    context.set_current_row(0u32);

    assert_eq!(
        context.get_window_value("ROW_NUMBER() OVER (ORDER BY id)", 0),
        Some(&seaglass_sql::adapters::AdapterValue::Integer(1))
    );
}

#[test]
fn context_empty() {
    let context = seaglass_sql::adapters::ValidationContext::new();
    assert!(context.is_empty());
}

#[test]
fn context_not_empty_after_set() {
    let mut context = seaglass_sql::adapters::ValidationContext::new();
    context.set_aggregate("SUM(x)", seaglass_sql::adapters::AdapterValue::Integer(100));
    assert!(!context.is_empty());
}

// --- ValidationRule ---

#[test]
fn create_and_validate_rule() {
    let rule = must_ok(
        seaglass_sql::adapters::ValidationAdapter::new()
            .create_rule("age_check".into(), "age >= 0 AND age <= 150"),
        "create validation rule",
    );
    assert_eq!(rule.name, "age_check");
    assert!(rule.required_columns.contains(&"age".to_string()));

    let valid_data = row(&[("age", seaglass_sql::adapters::AdapterValue::Integer(25))]);
    assert!(must_ok(
        rule.validate(&valid_data),
        "validate rule against valid data"
    ));

    let invalid_data = row(&[("age", seaglass_sql::adapters::AdapterValue::Integer(-5))]);
    assert!(!must_ok(
        rule.validate(&invalid_data),
        "validate rule against invalid data",
    ));
}

// --- Nested expressions ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn validate_nested_parentheses() {
    let data = row(&[
        ("a", seaglass_sql::adapters::AdapterValue::Integer(10)),
        ("b", seaglass_sql::adapters::AdapterValue::Integer(20)),
    ]);
    assert!(validate_row("(a > 5) AND (b > 15)", &data));
}

// --- LIKE pattern ---

#[test]
fn validate_like_pattern() {
    let data = row(&[(
        "email",
        seaglass_sql::adapters::AdapterValue::String("alice@test.com".into()),
    )]);
    assert!(validate_row("email LIKE '%@%'", &data));
    assert!(!validate_row("email LIKE '%xyz%'", &data));
}

#[test]
fn scalar_like_escape_applies_to_column_and_computed_patterns() {
    use seaglass_sql::adapters::AdapterValue;
    let data = row(&[
        ("name", AdapterValue::String("a_b".into())),
        ("pattern", AdapterValue::String("a!_b".into())),
        ("unfinished", AdapterValue::String("a!".into())),
        ("missing", AdapterValue::Null),
    ]);
    for expression in ["name LIKE pattern ESCAPE '!'", "name LIKE CONCAT('a!', '_b') ESCAPE '!'"] {
        assert_eq!(evaluate_expression(expression, &data), AdapterValue::Boolean(true), "{expression}");
    }
    assert_eq!(evaluate_expression("name NOT LIKE pattern ESCAPE '!'", &data), AdapterValue::Boolean(false));
    assert_eq!(evaluate_expression("name LIKE missing ESCAPE '!'", &data), AdapterValue::Null);
    let error = must_err(seaglass_sql::adapters::ValidationAdapter::new()
        .evaluate_expression("name LIKE unfinished ESCAPE '!'", &data), "unfinished column pattern");
    assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{error}");
}

#[test]
fn scalar_ilike_handles_unicode_wildcards_escape_and_nulls() {
    use seaglass_sql::adapters::AdapterValue::{Boolean, Null, String as Text};
    let data = row(&[
        ("name", Text("ÅNGSTRÖM".into())), ("multiline", Text("A\nB".into())),
        ("literal", Text("A_B".into())), ("dot", Text("A.B".into())), ("nil", Null),
    ]);
    for (expression, expected) in [
        ("name ILIKE 'ång%'", Boolean(true)), ("name NOT ILIKE 'ång%'", Boolean(false)),
        ("name LIKE 'ång%'", Boolean(false)), ("'abc' ILIKE 'B'", Boolean(false)),
        ("multiline ILIKE 'a_b'", Boolean(true)), ("literal ILIKE 'a!_b' ESCAPE '!'", Boolean(true)),
        ("dot ILIKE 'a.b'", Boolean(true)), ("literal ILIKE 'a.b'", Boolean(false)),
        ("'' ILIKE ''", Boolean(true)), ("name ILIKE ''", Boolean(false)),
        ("nil ILIKE '%'", Null), ("name ILIKE NULL", Null),
        ("nil NOT ILIKE NULL", Null), ("NULL ILIKE NULL", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("name ILIKE 'ång%'", &data));
}

#[test]
fn scalar_ilike_supports_dynamic_patterns_and_separate_cache_modes() {
    use seaglass_sql::adapters::AdapterValue::{Boolean, Null, String as Text};
    let data = row(&[
        ("name", Text("A_B".into())), ("pattern", Text("a!_b".into())), ("nil", Null),
    ]);
    for (expression, expected) in [
        ("name LIKE pattern ESCAPE '!'", Boolean(false)),
        ("name ILIKE pattern ESCAPE '!'", Boolean(true)),
        ("name NOT ILIKE pattern ESCAPE '!'", Boolean(false)),
        ("name ILIKE CONCAT('a!', '_b') ESCAPE '!'", Boolean(true)),
        ("name ILIKE nil ESCAPE '!'", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
}

#[test]
fn scalar_ilike_reports_operand_binding_and_escape_errors() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    let data = row(&[("name", AdapterValue::String("ABC".into()))]);
    for expression in ["42 ILIKE 'x'", "'x' ILIKE 42", "TRUE ILIKE 'x'", "'x' ILIKE TRUE"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    for expression in ["name ILIKE missing", "missing ILIKE 'x'"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::ColumnNotFound(_))), "{expression}");
    }
    assert!(matches!(adapter.evaluate_expression("name ILIKE 'x!' ESCAPE '!'", &data), Err(ExpressionError::UnsupportedOperation(_))));
}

#[test]
fn scalar_pattern_nulls_do_not_hide_invalid_operand_types() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    for invalid in [AdapterValue::Integer(42), AdapterValue::Float(1.5), AdapterValue::Boolean(true), AdapterValue::Date("2024-01-02".into()), AdapterValue::DateTime("2024-01-02 03:04:05".into()), AdapterValue::List(vec![AdapterValue::String("x".into())])] {
        let data = row(&[("invalid", invalid), ("nil", AdapterValue::Null)]);
        for operator in ["LIKE", "NOT LIKE", "ILIKE", "NOT ILIKE", "SIMILAR TO", "NOT SIMILAR TO"] {
            for expression in [format!("invalid {operator} NULL"), format!("NULL {operator} invalid"), format!("invalid {operator} nil"), format!("nil {operator} invalid")] {
                assert!(matches!(adapter.evaluate_expression(&expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}: {data:?}");
                assert!(adapter.validate_row(&expression, &data).is_err(), "{expression}");
            }
        }
    }
}

#[test]
fn scalar_pattern_operators_preserve_nullable_string_results_and_binding_errors() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    let data = row(&[("text", AdapterValue::String("é😊".into())), ("pattern", AdapterValue::String("é_".into())), ("nil", AdapterValue::Null)]);
    for (operator, matched) in [("LIKE", true), ("NOT LIKE", false), ("ILIKE", true), ("NOT ILIKE", false), ("SIMILAR TO", true), ("NOT SIMILAR TO", false)] {
        for (source, pattern) in [("text", "nil"), ("nil", "pattern"), ("nil", "nil"), ("NULL", "'é_'"), ("'é😊'", "NULL"), ("NULL", "NULL")] {
            let expression = format!("{source} {operator} {pattern}");
            assert_eq!(evaluate_expression(&expression, &data), AdapterValue::Null, "{expression}");
            assert!(!validate_row(&expression, &data), "unknown predicates must not pass: {expression}");
        }
        assert_eq!(evaluate_expression(&format!("text {operator} pattern"), &data), AdapterValue::Boolean(matched), "{operator}");
        for expression in [format!("NULL {operator} missing"), format!("missing {operator} NULL")] {
            assert!(matches!(adapter.evaluate_expression(&expression, &data), Err(ExpressionError::ColumnNotFound(_))), "{expression}");
        }
    }
}

// --- Error cases ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn evaluate_missing_column_errors() {
    let data = row(&[]);
    let error = must_err(
        seaglass_sql::adapters::ValidationAdapter::new()
            .evaluate_expression("nonexistent > 0", &data),
        "expected missing-column expression to fail",
    );
    let message = error.to_string();
    assert!(!message.is_empty());
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn validate_non_boolean_result_errors() {
    let data = row(&[("x", seaglass_sql::adapters::AdapterValue::Integer(5))]);
    // x + 3 returns integer, not boolean — should error
    let error = must_err(
        seaglass_sql::adapters::ValidationAdapter::new().validate_row("x + 3", &data),
        "expected non-boolean validation expression to fail",
    );
    let message = error.to_string();
    assert!(!message.is_empty());
}

#[test]
fn validate_nested_expression_at_limit() {
    let data = row(&[("age", seaglass_sql::adapters::AdapterValue::Integer(25))]);
    let expression =
        nested_boolean_expression(seaglass_sql::MAX_VALIDATION_EXPRESSION_DEPTH.saturating_sub(1));
    let result = must_ok(
        seaglass_sql::adapters::validation_adapter::ValidationEvaluator::evaluate(
            &expression,
            &data,
        ),
        "evaluate nested validation expression at limit",
    );
    assert_eq!(result, seaglass_sql::adapters::AdapterValue::Boolean(true));
}

#[test]
fn validate_nested_expression_over_limit_errors() {
    let data = row(&[("age", seaglass_sql::adapters::AdapterValue::Integer(25))]);
    let expression = nested_boolean_expression(seaglass_sql::MAX_VALIDATION_EXPRESSION_DEPTH);
    let result = seaglass_sql::adapters::validation_adapter::ValidationEvaluator::evaluate(
        &expression,
        &data,
    );
    assert!(matches!(
        result,
        Err(seaglass_sql::ExpressionError::RecursionDepthExceeded(
            seaglass_sql::MAX_VALIDATION_EXPRESSION_DEPTH
        ))
    ));
}

#[test]
fn validate_matches_follows_the_polars_translation() {
    let named = |value: &str| {
        row(&[(
            "name",
            seaglass_sql::adapters::AdapterValue::String(value.into()),
        )])
    };
    // The whole value must match, so an unanchored substring does not.
    assert!(validate_row("name MATCHES '.*b.*'", &named("abc")));
    assert!(!validate_row("name MATCHES 'b'", &named("abc")));
    // A character class keeps its underscore and has no dot member.
    assert!(validate_row("name MATCHES '[a-z_]+'", &named("ab_c")));
    assert!(!validate_row("name MATCHES '[a-z_]+'", &named("ab.c")));
    // Outside a class `_` is a wildcard, and a backslash makes it literal.
    assert!(validate_row("name MATCHES 'a_c'", &named("abc")));
    assert!(!validate_row("name MATCHES 'a\\_c'", &named("abc")));
    assert!(validate_row("name MATCHES 'a\\_c'", &named("a_c")));
}

#[test]
fn casts_temporal_values_to_integer_and_float() {
    let data = row(&[
        (
            "d",
            seaglass_sql::adapters::AdapterValue::Date("2024-01-15".to_string()),
        ),
        (
            "dt",
            seaglass_sql::adapters::AdapterValue::DateTime("2024-01-15 10:30:00".to_string()),
        ),
    ]);
    assert_eq!(
        evaluate_expression("CAST(d AS INT)", &data),
        seaglass_sql::adapters::AdapterValue::Integer(19_737)
    );
    assert_eq!(
        evaluate_expression("CAST(dt AS INT)", &data),
        seaglass_sql::adapters::AdapterValue::Integer(1_705_314_600_000_000)
    );
    assert_eq!(
        evaluate_expression("CAST(d AS FLOAT)", &data),
        seaglass_sql::adapters::AdapterValue::Float(19_737.0)
    );
    assert_eq!(
        evaluate_expression("CAST(dt AS FLOAT)", &data),
        seaglass_sql::adapters::AdapterValue::Float(f64::from(
            1_705_314_600_000_000_i64 as f32
        ))
    );
}

#[test]
fn scalar_integer_casts_respect_native_signed_width_boundaries() {
    use seaglass_sql::adapters::AdapterValue::{Integer, Null, String as Text};
    for (target, minimum, maximum) in [
        ("TINYINT", i64::from(i8::MIN), i64::from(i8::MAX)),
        ("SMALLINT", i64::from(i32::MIN), i64::from(i32::MAX)),
    ] {
        for (value, valid) in [(minimum - 1, false), (minimum, true), (maximum, true), (maximum + 1, false)] {
            let data = row(&[("number", Integer(value)), ("text", Text(value.to_string()))]);
            for column in ["number", "text"] {
                let expression = format!("CAST({column} AS {target})");
                let expected = if valid { Integer(value) } else { Null };
                assert_eq!(evaluate_expression(&expression, &data), expected, "{expression}: {value}");
            }
        }
    }
}

#[test]
fn scalar_narrow_integer_casts_truncate_before_checking_width() {
    use seaglass_sql::adapters::AdapterValue::{Float, Integer, Null};
    for (target, value, expected) in [
        ("TINYINT", -128.9, Integer(-128)), ("TINYINT", 127.9, Integer(127)),
        ("TINYINT", -129.0, Null), ("TINYINT", 128.0, Null),
        ("SMALLINT", -2147483648.9, Integer(-2147483648)),
        ("SMALLINT", 2147483647.9, Integer(2147483647)),
        ("SMALLINT", -2147483649.0, Null), ("SMALLINT", 2147483648.0, Null),
        ("TINYINT", f64::NAN, Null), ("SMALLINT", f64::INFINITY, Null),
    ] {
        let data = row(&[("value", Float(value))]);
        let expression = format!("CAST(value AS {target})");
        assert_eq!(evaluate_expression(&expression, &data), expected, "{expression}: {value}");
    }
}

#[test]
fn scalar_integer_cast_widths_cover_literals_temporal_sources_and_wide_aliases() {
    use seaglass_sql::adapters::AdapterValue::{Date, DateTime, Integer, Null};
    let empty = row(&[]);
    for expression in ["TINYINT '128'", "SMALLINT '2147483648'", "CAST('bad' AS TINYINT)", "CAST(NULL AS SMALLINT)"] {
        assert_eq!(evaluate_expression(expression, &empty), Null, "{expression}");
    }
    assert_eq!(evaluate_expression("CAST(TRUE AS TINYINT)", &empty), Integer(1));
    let dates = row(&[("date_value", Date("2024-01-15".into())), ("timestamp_value", DateTime("2024-01-15 10:30:00".into()))]);
    assert_eq!(evaluate_expression("CAST(date_value AS TINYINT)", &dates), Null);
    assert_eq!(evaluate_expression("CAST(date_value AS SMALLINT)", &dates), Integer(19_737));
    assert_eq!(evaluate_expression("CAST(timestamp_value AS SMALLINT)", &dates), Null);
    for value in [i64::MIN, i64::MAX] {
        let data = row(&[("value", Integer(value))]);
        for target in ["INT", "INTEGER", "BIGINT"] {
            let expression = format!("CAST(value AS {target})");
            assert_eq!(evaluate_expression(&expression, &data), Integer(value), "{expression}: {value}");
        }
    }
}

#[test]
fn casts_of_numbers_to_temporal_values_fail_closed() {
    let adapter = seaglass_sql::adapters::ValidationAdapter::new();
    let data = row(&[("i", seaglass_sql::adapters::AdapterValue::Integer(19_737))]);
    for expression in ["CAST(i AS DATE)", "CAST(i AS DATETIME)"] {
        let error = adapter
            .evaluate_expression(expression, &data)
            .expect_err("numbers do not cast to temporal values");
        assert!(
            error.to_string().contains("requires a date, datetime, or text value"),
            "{expression}: {error}"
        );
    }
}

#[test]
fn coalesce_unifies_a_string_argument_like_the_engine() {
    let data = row(&[
        ("i", seaglass_sql::adapters::AdapterValue::Integer(1)),
        (
            "d",
            seaglass_sql::adapters::AdapterValue::Date("2024-01-15".into()),
        ),
        ("b", seaglass_sql::adapters::AdapterValue::Boolean(true)),
    ]);
    for (expression, expected) in [
        ("COALESCE(i, 'a')", "1"),
        ("COALESCE(NULL, i, 'a')", "1"),
        ("COALESCE(d, 'a')", "2024-01-15"),
        ("COALESCE(b, 'a')", "true"),
    ] {
        assert_eq!(
            evaluate_expression(expression, &data),
            seaglass_sql::adapters::AdapterValue::String(expected.to_string()),
            "{expression}"
        );
    }
}

#[test]
fn casts_numbers_to_boolean_like_the_engine() {
    let data = row(&[
        ("one", seaglass_sql::adapters::AdapterValue::Integer(1)),
        ("zero", seaglass_sql::adapters::AdapterValue::Integer(0)),
        ("value", seaglass_sql::adapters::AdapterValue::Float(1.5)),
        ("text", seaglass_sql::adapters::AdapterValue::String("true".to_string())),
        ("bad", seaglass_sql::adapters::AdapterValue::String("maybe".to_string())),
    ]);
    assert_eq!(
        evaluate_expression("CAST(one AS BOOLEAN)", &data),
        seaglass_sql::adapters::AdapterValue::Boolean(true)
    );
    assert_eq!(
        evaluate_expression("CAST(zero AS BOOLEAN)", &data),
        seaglass_sql::adapters::AdapterValue::Boolean(false)
    );
    assert_eq!(
        evaluate_expression("CAST(value AS BOOLEAN)", &data),
        seaglass_sql::adapters::AdapterValue::Boolean(true)
    );
    assert_eq!(
        evaluate_expression("CAST(text AS BOOLEAN)", &data),
        seaglass_sql::adapters::AdapterValue::Boolean(true)
    );
    assert_eq!(
        evaluate_expression("CAST(bad AS BOOLEAN)", &data),
        seaglass_sql::adapters::AdapterValue::Null
    );
}

#[test]
fn coalesce_unifies_numeric_and_boolean_arguments_like_the_engine() {
    let data = row(&[
        ("i", seaglass_sql::adapters::AdapterValue::Integer(1)),
        ("t", seaglass_sql::adapters::AdapterValue::Boolean(true)),
    ]);
    assert_eq!(
        evaluate_expression("COALESCE(i, 2.5)", &data),
        seaglass_sql::adapters::AdapterValue::Float(1.0)
    );
    assert_eq!(
        evaluate_expression("COALESCE(t, 2)", &data),
        seaglass_sql::adapters::AdapterValue::Integer(1)
    );
}

#[test]
fn coalesce_promotes_temporal_arguments_like_the_engine() {
    let data = row(&[
        (
            "d",
            seaglass_sql::adapters::AdapterValue::Date("2024-01-15".into()),
        ),
        (
            "dt",
            seaglass_sql::adapters::AdapterValue::DateTime("2024-01-15 10:30:00".into()),
        ),
    ]);
    assert_eq!(
        evaluate_expression("COALESCE(d, dt)", &data),
        seaglass_sql::adapters::AdapterValue::DateTime(
            "2024-01-15 00:00:00.000000".to_string()
        )
    );
    assert_eq!(
        evaluate_expression("COALESCE(dt, d)", &data),
        seaglass_sql::adapters::AdapterValue::DateTime(
            "2024-01-15 10:30:00.000000".to_string()
        )
    );
    assert_eq!(
        evaluate_expression("COALESCE(d, d)", &data),
        seaglass_sql::adapters::AdapterValue::Date("2024-01-15".to_string())
    );
}

#[test]
fn coalesce_promotes_temporal_numeric_and_rejects_unsupported_mixes() {
    let data = row(&[
        (
            "d",
            seaglass_sql::adapters::AdapterValue::Date("2024-01-15".into()),
        ),
        (
            "dt",
            seaglass_sql::adapters::AdapterValue::DateTime("2024-01-15 10:30:00".into()),
        ),
        ("t", seaglass_sql::adapters::AdapterValue::Boolean(true)),
    ]);
    assert_eq!(
        evaluate_expression("COALESCE(d, 1)", &data),
        seaglass_sql::adapters::AdapterValue::Integer(19_737)
    );
    assert_eq!(
        evaluate_expression("COALESCE(d, 1.5)", &data),
        seaglass_sql::adapters::AdapterValue::Float(19_737.0)
    );
    assert_eq!(
        evaluate_expression("COALESCE(dt, 1)", &data),
        seaglass_sql::adapters::AdapterValue::Integer(1_705_314_600_000_000)
    );
    let error = seaglass_sql::adapters::ValidationAdapter::new()
        .evaluate_expression("COALESCE(t, d)", &data)
        .expect_err("boolean and date have no common supertype");
    assert!(error.to_string().contains("cannot determine a common type"), "{error}");
}

#[test]
fn case_refuses_cross_family_branches_without_a_match() {
    let data = row(&[("i", seaglass_sql::adapters::AdapterValue::Integer(1))]);
    let error = seaglass_sql::adapters::ValidationAdapter::new()
        .evaluate_expression(
            "CASE WHEN FALSE THEN CAST('2024-01-15' AS DATE) WHEN FALSE THEN TRUE END",
            &data,
        )
        .expect_err("cross-family branches have no common type");
    assert!(
        error.to_string().contains("cannot determine a common type"),
        "{error}"
    );
}

#[test]
fn case_promotes_temporal_numeric_branches_like_the_engine() {
    let data = row(&[
        ("i", seaglass_sql::adapters::AdapterValue::Integer(1)),
        ("ok", seaglass_sql::adapters::AdapterValue::Boolean(true)),
    ]);
    assert_eq!(
        evaluate_expression(
            "CASE WHEN ok THEN CAST('2024-01-15' AS DATE) ELSE i END",
            &data,
        ),
        seaglass_sql::adapters::AdapterValue::Integer(19_737)
    );
}

#[test]
fn case_unifies_dynamic_string_branches() {
    let data = row(&[
        ("i", seaglass_sql::adapters::AdapterValue::Integer(1)),
        ("ok", seaglass_sql::adapters::AdapterValue::Boolean(true)),
    ]);
    assert_eq!(
        evaluate_expression("CASE WHEN ok THEN i ELSE 'a' END", &data),
        seaglass_sql::adapters::AdapterValue::String("1".to_string())
    );
}

#[test]
fn temporal_casts_to_boolean_fail_closed() {
    let data = row(&[
        (
            "d",
            seaglass_sql::adapters::AdapterValue::Date("2024-01-15".into()),
        ),
        (
            "dt",
            seaglass_sql::adapters::AdapterValue::DateTime("2024-01-15 10:30:00".into()),
        ),
    ]);
    for expression in ["CAST(d AS BOOLEAN)", "CAST(dt AS BOOLEAN)"] {
        let error = seaglass_sql::adapters::ValidationAdapter::new()
            .evaluate_expression(expression, &data)
            .expect_err("temporal values do not cast to boolean");
        assert!(error.to_string().contains("CAST to BOOLEAN"), "{expression}: {error}");
    }
}

#[test]
fn float_and_double_casts_use_their_own_precision() {
    let value = 1_705_314_600_000_000_i64;
    let data = row(&[("i", seaglass_sql::adapters::AdapterValue::Integer(value))]);
    assert_eq!(
        evaluate_expression("CAST(i AS FLOAT)", &data),
        seaglass_sql::adapters::AdapterValue::Float(f64::from(value as f32))
    );
    assert_eq!(
        evaluate_expression("CAST(i AS DOUBLE)", &data),
        seaglass_sql::adapters::AdapterValue::Float(value as f64)
    );
}

#[test]
fn validation_case_with_a_literal_condition_preserves_the_selected_temporal_type() {
    assert_eq!(
        evaluate_expression(
            "CASE WHEN TRUE THEN DATE '2024-01-15' ELSE 1 END",
            &row(&[]),
        ),
        seaglass_sql::adapters::AdapterValue::Date("2024-01-15".into())
    );
    assert_eq!(
        evaluate_expression(
            "CASE WHEN TRUE THEN TIMESTAMP '2024-01-15 10:30:00' ELSE 1 END",
            &row(&[]),
        ),
        seaglass_sql::adapters::AdapterValue::DateTime(
            "2024-01-15 10:30:00".into()
        )
    );
    assert_eq!(
        evaluate_expression("DATE ' 2024-01-15 '", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Date("2024-01-15".into())
    );
}

#[test]
fn validation_evaluates_typed_temporal_literals() {
    assert_eq!(
        evaluate_expression("DATE '2024-01-15'", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Date("2024-01-15".into())
    );
    assert_eq!(
        evaluate_expression(
            "TIMESTAMP '2024-01-15 10:30:00'",
            &row(&[]),
        ),
        seaglass_sql::adapters::AdapterValue::DateTime(
            "2024-01-15 10:30:00".into()
        )
    );
}

#[test]
fn validation_evaluates_typed_numeric_literals() {
    assert_eq!(
        evaluate_expression("INT '5'", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Integer(5)
    );
    assert_eq!(
        evaluate_expression("DOUBLE '1.5'", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Float(1.5)
    );
}

#[test]
fn validation_casts_accept_surrounding_whitespace() {
    assert_eq!(
        evaluate_expression("CAST(' 5 ' AS INT)", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Integer(5)
    );
    assert_eq!(
        evaluate_expression("CAST(' 1.5 ' AS DOUBLE)", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Float(1.5)
    );
    assert_eq!(
        evaluate_expression("CAST(' 2024-01-15 ' AS DATE)", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Date("2024-01-15".into())
    );
}


#[test]
fn validation_type_checks_trim_surrounding_whitespace() {
    assert_eq!(
        evaluate_expression("IS_DATE(' 2024-01-15 ')", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Boolean(true)
    );
    assert_eq!(
        evaluate_expression("IS_DATETIME(' 2024-01-15 10:30:00 ')", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Boolean(true)
    );
}


#[test]
fn validation_is_boolean_accepts_numeric_zero_and_one() {
    assert_eq!(
        evaluate_expression("IS_BOOLEAN(1.0)", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Boolean(true)
    );
    assert_eq!(
        evaluate_expression("IS_BOOLEAN(0.0)", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Boolean(true)
    );
    assert_eq!(
        evaluate_expression("IS_BOOLEAN(2.0)", &row(&[])),
        seaglass_sql::adapters::AdapterValue::Boolean(false)
    );
}
