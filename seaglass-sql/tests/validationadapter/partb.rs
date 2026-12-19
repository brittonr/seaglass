#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn validate_or() {
    let data = row(&[
        ("age", seaglass_sql::adapters::AdapterValue::Integer(15)),
        ("score", seaglass_sql::adapters::AdapterValue::Integer(90)),
    ]);
    assert!(validate_row("age > 18 OR score > 80", &data));
}

#[test]
fn validate_not() {
    let data = row(&[("flag", seaglass_sql::adapters::AdapterValue::Boolean(false))]);
    assert!(validate_row("NOT flag", &data));
}

#[test]
fn list_diff_rejects_scalar_sources_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_DIFF(123, 1)", "ARRAY_DIFF('abc', 1)", "LIST_DIFF(TRUE, 1)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_DIFF(NULL, 1)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Null);
}

#[test]
fn list_membership_nan_equality_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LIST_CONTAINS([CAST('NaN' AS DOUBLE)], CAST('-NaN' AS DOUBLE))",
        "ARRAY_POSITION([1.0, CAST('NaN' AS DOUBLE), CAST('-NaN' AS DOUBLE)], CAST('NaN' AS DOUBLE))",
        "LIST_POSITION([CAST('NaN' AS DOUBLE), 1.0], 1.0)",
        "ARRAY_HAS([1.0, 2.0], CAST('NaN' AS DOUBLE))",
    ] {
        let expression = format!("CAST({expression} AS VARCHAR)");
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = result.column("v").expect("v").str().expect("text").get(0).expect("one value");
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), AdapterValue::String(expected.to_string()), "{expression}");
    }
}

#[test]
fn list_membership_rejects_scalar_sources_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_CONTAINS(123, 1)", "ARRAY_POSITION('abc', 'a')", "LIST_HAS(TRUE, FALSE)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    for expression in ["LIST_CONTAINS(NULL, 1)", "ARRAY_POSITION(NULL, 1)"] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").null_count(), 1, "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Null, "rule: {expression}");
    }
}

#[test]
fn array_remove_nan_and_numeric_equality_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "ARRAY_REMOVE([CAST('NaN' AS DOUBLE), 1.0, CAST('-NaN' AS DOUBLE)], CAST('NaN' AS DOUBLE))",
        "ARRAY_REMOVE([CAST('NaN' AS DOUBLE), 1.0], 1.0)",
        "ARRAY_REMOVE([1, 2.0, 1.0], 1)",
        "ARRAY_REMOVE([0.0, -0.0, 1.0], -0.0)",
        "ARRAY_REMOVE([2, 1, 3, 1, 4], 1)",
    ] {
        let expression = format!("CAST({expression} AS VARCHAR)");
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = result.column("v").expect("v").str().expect("text").get(0).expect("one value");
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), AdapterValue::String(expected.to_string()), "{expression}");
    }
}

#[test]
fn array_remove_rejects_scalar_sources_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["ARRAY_REMOVE(123, 1)", "ARRAY_REMOVE('abc', 'a')", "ARRAY_REMOVE(TRUE, FALSE)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "ARRAY_REMOVE(NULL, 1)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Null);
}

#[test]
fn array_insert_rejects_scalar_sources_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["ARRAY_INSERT(123, 1, 2)", "ARRAY_INSERT('abc', 1, 'x')", "ARRAY_INSERT(TRUE, 1, FALSE)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    for expression in ["ARRAY_INSERT(NULL, 1, 2)", "ARRAY_INSERT([1, 2], NULL, 3)"] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").null_count(), 1, "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Null, "rule: {expression}");
    }
}

#[test]
fn list_metrics_reject_scalar_arguments_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_DOT_PRODUCT(123, [1])", "LIST_DISTANCE([1], TRUE)", "LIST_COSINE_SIMILARITY([1], 123)", "LIST_NEGATIVE_DOT_PRODUCT('abc', [1])"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    for expression in ["LIST_DOT_PRODUCT(NULL, [1.0])", "LIST_DISTANCE([1.0], NULL)", "LIST_COSINE_SIMILARITY(NULL, 123)", "LIST_NEGATIVE_DOT_PRODUCT('abc', NULL)"] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").null_count(), 1, "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Null, "rule: {expression}");
    }
}

#[test]
fn list_overlap_rejects_scalar_arguments_with_null_peers() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_HAS_ANY(123, NULL)", "LIST_HAS_ALL(NULL, TRUE)", "ARRAY_HAS_ANY(NULL, 'abc')"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    for expression in ["LIST_HAS_ANY(NULL, [1])", "LIST_HAS_ALL([1], NULL)"] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").null_count(), 1, "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Null, "rule: {expression}");
    }
}

#[test]
fn list_overlap_uses_native_nan_and_numeric_equality() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("LIST_HAS_ANY([CAST('NaN' AS DOUBLE)], [CAST('-NaN' AS DOUBLE)])", true),
        ("LIST_HAS_ALL([CAST('NaN' AS DOUBLE), 1.0], [1.0, CAST('NaN' AS DOUBLE)])", true),
        ("LIST_HAS_ANY([1,2], [2.0])", true),
        ("ARRAY_HAS_ALL([CAST('NaN' AS DOUBLE), 1.0], [CAST('NaN' AS DOUBLE), 2.0])", false),
        ("LIST_HAS_ANY([1], [])", false),
        ("LIST_HAS_ALL([1], [])", true),
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").bool().expect("boolean").get(0), Some(expected), "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Boolean(expected), "rule: {expression}");
    }
}

#[test]
fn list_nan_equality_matches_native_sets_replacement_and_mode() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LIST_UNIQUE([CAST('NaN' AS DOUBLE), CAST('-NaN' AS DOUBLE)])",
        "LIST_INTERSECT([CAST('NaN' AS DOUBLE)], [CAST('-NaN' AS DOUBLE)])",
        "LIST_REPLACE([CAST('NaN' AS DOUBLE), 1.0], CAST('NaN' AS DOUBLE), 2.0)",
        "LIST_AGGREGATE([1.0, CAST('NaN' AS DOUBLE), CAST('NaN' AS DOUBLE)], 'mode')",
    ] {
        let expression = format!("CAST({expression} AS VARCHAR)");
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = result.column("v").expect("v").str().expect("text").get(0).expect("one value");
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), AdapterValue::String(expected.to_string()), "{expression}");
    }
}

#[test]
fn list_arg_extrema_ignore_nan_and_preserve_first_ties_like_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (values, minimum, maximum) in [
        ("[CAST('NaN' AS DOUBLE), 1.0, 2.0]", 2_i64, 3_i64),
        ("[CAST('NaN' AS DOUBLE), CAST('-NaN' AS DOUBLE)]", 1, 1),
        ("[NULL, CAST('NaN' AS DOUBLE), 2.0, 2.0, 1.0]", 5, 3),
    ] {
        for (expression, expected) in [(format!("LIST_ARG_MIN({values})"), minimum), (format!("LIST_ARG_MAX({values})"), maximum)] {
            let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
            assert_eq!(result.column("v").expect("v").i64().expect("integer").get(0), Some(expected), "SQL: {expression}");
            assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), AdapterValue::Integer(expected), "rule: {expression}");
        }
    }
}

#[test]
fn list_extrema_ignore_nan_candidates_like_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (values, minimum, maximum) in [
        ("[CAST('NaN' AS DOUBLE), 1.0, 2.0]", 1.0, 2.0),
        ("[CAST('NaN' AS DOUBLE), CAST('-NaN' AS DOUBLE)]", f64::NAN, f64::NAN),
    ] {
        for (expression, expected) in [
            (format!("LIST_MIN({values})"), minimum),
            (format!("LIST_MAX({values})"), maximum),
            (format!("LIST_AGGREGATE({values}, 'min')"), minimum),
            (format!("LIST_AGGREGATE({values}, 'max')"), maximum),
        ] {
            let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
            let native = result.column("v").expect("v").f64().expect("float").get(0).expect("one value");
            let AdapterValue::Float(actual) = adapter.evaluate_expression(&expression, &data).expect(&expression) else { panic!("expected float: {expression}"); };
            if expected.is_nan() {
                assert!(native.is_nan() && actual.is_nan(), "{expression}");
            } else {
                assert_eq!(native, expected, "SQL: {expression}");
                assert_eq!(actual, expected, "rule: {expression}");
            }
        }
    }
}

#[test]
fn unsigned_list_product_elements_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("LIST_PRODUCT([(HASH(1) & 0) | 2, (HASH(1) & 0) | 3])", 6.0),
        ("LIST_PRODUCT([(MD5_NUMBER('a') & 0) | 4, NULL, (MD5_NUMBER('a') & 0) | 5])", 20.0),
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").f64().expect("float").get(0), Some(expected), "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Float(expected), "rule: {expression}");
    }
}

#[test]
fn unsigned_list_metric_and_product_elements_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("LIST_DOT_PRODUCT([(HASH(1) & 0) | 2, (HASH(1) & 0) | 3], [4,5])", 23.0),
        ("LIST_DISTANCE([(MD5_NUMBER('a') & 0) | 2], [5])", 3.0),
        ("LIST_AGGREGATE([(MD5_NUMBER('a') & 0) | 2, (MD5_NUMBER('a') & 0) | 3], 'product')", 6.0),
    ] {
        let result = engine.execute_sql(&format!("SELECT CAST({expression} AS DOUBLE) AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").f64().expect("float").get(0), Some(expected), "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Float(expected), "rule: {expression}");
    }
}

#[test]
fn list_to_array_rejects_invalid_widths_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_TO_ARRAY([1], NULL)", "LIST_TO_ARRAY([1], 'abc')", "LIST_TO_ARRAY([1], CAST('NaN' AS DOUBLE))", "LIST_TO_ARRAY(NULL, NULL)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_TO_ARRAY(NULL, 1)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("valid width");
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("valid width"), AdapterValue::Null);
}

#[test]
fn list_median_selection_matches_native_for_even_and_odd_lists() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for values in [
        "[9.0, 1.0, 7.0, 3.0]",
        "[8.0, 4.0, 2.0, 6.0, 10.0]",
        "[CAST('NaN' AS DOUBLE), 1.0, 2.0, 3.0]",
    ] {
        for expression in [format!("LIST_MEDIAN({values})"), format!("LIST_AGGREGATE({values}, 'median')")] {
            let expression = format!("CAST({expression} AS VARCHAR)");
            let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
            let expected = result.column("v").expect("v").str().expect("text").get(0).expect("one value");
            assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), AdapterValue::String(expected.to_string()), "{expression}");
        }
    }
}

#[test]
fn array_repeat_unsigned_counts_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "ARRAY_REPEAT('x', (HASH(1) & 0) | 2)",
        "ARRAY_REPEAT(7, (MD5_NUMBER('a') & 0) | 2)",
    ] {
        let expression = format!("CAST({expression} AS VARCHAR)");
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = result.column("v").expect("v").str().expect("text").get(0)
            .map_or(AdapterValue::Null, |text| AdapterValue::String(text.to_string()));
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), expected, "{expression}");
    }
    for expression in [
        "ARRAY_REPEAT('x', (HASH(1) & 0) | 4294967296)",
        "ARRAY_REPEAT('x', (MD5_NUMBER('a') & 0) | 4294967296)",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(seaglass_sql::ExpressionError::UnsupportedOperation(_))), "rule: {expression}");
    }
}

#[test]
fn array_repeat_rejects_negative_floats_before_truncation_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["ARRAY_REPEAT('x', -0.5)", "ARRAY_REPEAT('x', CAST('-inf' AS DOUBLE))"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::UnsupportedOperation(_))), "rule: {expression}");
    }
    let expression = "ARRAY_REPEAT('x', 0.5)";
    let result = engine.execute_sql(&format!("SELECT CAST({expression} AS VARCHAR) AS v")).expect("nonnegative fraction");
    assert_eq!(result.column("v").expect("v").str().expect("text").get(0), Some("[]"));
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("nonnegative fraction"), AdapterValue::List(Vec::new()));
}

#[test]
fn list_sort_nan_ordering_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LIST_SORT([2.0, CAST('NaN' AS DOUBLE), 1.0])",
        "LIST_REVERSE_SORT([2.0, CAST('NaN' AS DOUBLE), 1.0])",
        "LIST_SORT([CAST('-NaN' AS DOUBLE), 2, 1])",
        "LIST_SORT([NULL, CAST('NaN' AS DOUBLE), 1.0], 'DESC', 'NULLS FIRST')",
    ] {
        let expression = format!("CAST({expression} AS VARCHAR)");
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = result.column("v").expect("v").str().expect("text").get(0).expect("one value");
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), AdapterValue::String(expected.to_string()), "{expression}");
    }
}

#[test]
fn list_medians_order_nan_after_numeric_values_like_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for values in ["[1.0, CAST('NaN' AS DOUBLE), 2.0]", "[CAST('-NaN' AS DOUBLE), 1.0, 2.0]"] {
        for expression in [format!("LIST_MEDIAN({values})"), format!("LIST_AGGREGATE({values}, 'median')")] {
            let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
            assert_eq!(result.column("v").expect("v").f64().expect("float").get(0), Some(2.0), "SQL: {expression}");
            assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), AdapterValue::Float(2.0), "rule: {expression}");
        }
    }
}

#[test]
fn list_gather_every_rejects_scalar_sources_with_null_parameters() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_GATHER_EVERY(123, NULL)", "LIST_GATHER_EVERY('abc', 1, NULL)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_GATHER_EVERY(NULL, 1)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("NULL source");
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("NULL source"), AdapterValue::Null);
}

#[test]
fn list_mask_and_select_reject_scalar_arguments_with_null_peers() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_WHERE(123, NULL)", "ARRAY_WHERE(NULL, TRUE)", "LIST_SELECT(123, NULL)", "ARRAY_SELECT(NULL, 1)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    for expression in ["LIST_WHERE(NULL, [TRUE])", "LIST_SELECT([1,2], NULL)"] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").null_count(), 1, "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Null, "rule: {expression}");
    }
}

#[test]
fn list_gather_rejects_scalar_arguments_with_null_peers() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_GATHER(123, NULL)", "ARRAY_GATHER(NULL, 123)", "LIST_GATHER(NULL, TRUE)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    for expression in ["LIST_GATHER(NULL, [0])", "ARRAY_GATHER([1,2], NULL)"] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").null_count(), 1, "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Null, "rule: {expression}");
    }
}

#[test]
fn list_shift_rejects_scalar_sources_with_null_offsets() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_SHIFT(123, NULL)", "ARRAY_SHIFT(TRUE, NULL)", "LIST_SHIFT('abc', 1)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_SHIFT(NULL, 1)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("NULL source");
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("NULL source"), AdapterValue::Null);
}

#[test]
fn list_slice_rejects_scalar_sources_with_null_bounds() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_SLICE(123, NULL, 2)", "ARRAY_SLICE(TRUE, 1, NULL)", "LIST_SLICE('abc', NULL, NULL)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_SLICE(NULL, 1, 2)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("NULL source");
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("NULL source"), AdapterValue::Null);
}

#[test]
fn list_head_tail_reject_scalar_sources_with_null_counts() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_HEAD(123, 1)", "LIST_HEAD('abc', NULL)", "LIST_TAIL(TRUE, 1)", "LIST_TAIL(123, NULL)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_TAIL(NULL, 1)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("NULL source");
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("NULL source"), AdapterValue::Null);
}

#[test]
fn integer_list_sums_allow_cancelling_intermediate_overflow() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (values, expected) in [
        ("[9223372036854775807, 1, NULL, -1]", i64::MAX),
        ("[-9223372036854775808, -1, NULL, 1]", i64::MIN),
    ] {
        for expression in [format!("LIST_SUM({values})"), format!("LIST_AGGREGATE({values}, 'sum')")] {
            let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
            assert_eq!(result.column("v").expect("v").i64().expect("integer").get(0), Some(expected), "SQL: {expression}");
            assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), AdapterValue::Integer(expected), "rule: {expression}");
        }
    }
}

#[test]
fn list_product_rejects_scalar_sources_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_PRODUCT(123)", "LIST_PRODUCT('abc')"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_PRODUCT(NULL)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("NULL source");
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("NULL source"), AdapterValue::Null);
}

#[test]
fn list_string_aggregates_reject_scalar_sources_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_STRING_AGG(123)", "ARRAY_STRING_AGG('abc')"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_STRING_AGG(NULL)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("NULL source");
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("NULL source"), AdapterValue::Null);
}

#[test]
fn named_list_aggregate_names_are_validated_before_null_sources() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_AGGREGATE([1], NULL)", "ARRAY_AGGR(NULL, 123)", "AGGREGATE([1], TRUE)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_AGGREGATE(NULL, 'not_an_aggregate')";
    assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err());
    assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::UnsupportedOperation(_))));
    let expression = "LIST_AGGREGATE(NULL, 'count')";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("valid name");
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("valid name"), AdapterValue::Null);
}

#[test]
fn named_list_aggregates_reject_scalar_sources_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LIST_AGGREGATE(123, 'sum')", "ARRAY_AGGR('abc', 'count')", "AGGREGATE(TRUE, 'first')"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    let expression = "LIST_AGGREGATE(NULL, 'sum')";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("NULL source");
    assert_eq!(result.column("v").expect("v").null_count(), 1);
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("NULL source"), AdapterValue::Null);
}

#[test]
fn floating_list_shift_counts_reject_signed_upper_boundary() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let expression = "LIST_SHIFT([1,2], 9223372036854775808.0)";
    assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err());
    assert!(adapter.evaluate_expression(expression, &data).is_err());
    let expression = "CAST(LIST_SHIFT([1,2], 9223372036854774784.0) AS VARCHAR)";
    let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("largest in-range float");
    let expected = result.column("v").expect("v").str().expect("text").get(0).expect("one value");
    assert_eq!(adapter.evaluate_expression(expression, &data).expect("in-range count"), AdapterValue::String(expected.to_string()));
}

#[test]
fn unsigned_list_operation_counts_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LIST_SHIFT([1,2,3], (HASH(1) & 0) | 1)",
        "LIST_RESIZE([1,2,3], (MD5_NUMBER('a') & 0) | 2)",
        "LIST_SLICE([1,2,3], (HASH(1) & 0) | 2, 3)",
    ] {
        let expression = format!("CAST({expression} AS VARCHAR)");
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = result.column("v").expect("v").str().expect("text").get(0).expect("one value");
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), AdapterValue::String(expected.to_string()), "{expression}");
    }
    assert!(adapter.evaluate_expression("LIST_SHIFT([1], MD5_NUMBER('a'))", &data).is_err());
}

#[test]
fn string_split_rejects_invalid_types_before_null_propagation() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["SPLIT(123, ',')", "STRING_SPLIT(NULL, 1)", "STR_SPLIT(TRUE, NULL)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    assert_eq!(adapter.evaluate_expression("SPLIT(NULL, ',')", &data).expect("NULL source"), AdapterValue::Null);
    assert_eq!(adapter.evaluate_expression("SPLIT('a,b', NULL)", &data).expect("NULL delimiter"), AdapterValue::List(vec![AdapterValue::String("a,b".to_string())]));
}

#[test]
fn flatten_and_pop_reject_nonlist_sources_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["FLATTEN(123)", "ARRAY_FLATTEN('abc')", "ARRAY_POP_BACK(TRUE)", "ARRAY_POP_FRONT(1)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
    for expression in ["FLATTEN(NULL)", "ARRAY_FLATTEN(NULL)", "ARRAY_POP_BACK(NULL)", "ARRAY_POP_FRONT(NULL)"] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Null, "{expression}");
    }
}

#[test]
fn list_get_argument_casts_match_native_positive_index_policy() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("LIST_GET([10,20,30], (HASH(1) & 0) | 2)", Some(20)),
        ("ARRAY_GET([10,20,30], (MD5_NUMBER('a') & 0) | 2)", Some(20)),
        ("LIST_GET([10,20,30], DATE '1970-01-03')", Some(20)),
        ("LIST_GET([10,20,30], TIME '00:00:00.000000002')", Some(20)),
        ("LIST_GET([10,20,30], ' 2 ')", None),
        ("LIST_GET([10,20,30], 'x')", None),
        ("LIST_GET([10,20,30], MD5_NUMBER('a'))", None),
        ("LIST_GET([10,20,30], 1e30)", None),
        ("LIST_GET([10,20,30], -1)", None),
    ] {
        let result = engine.execute_sql(&format!("SELECT CAST({expression} AS BIGINT) AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").i64().expect("integer").get(0), expected, "SQL: {expression}");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "rule: {expression}");
    }
    for expression in ["LIST_GET(123, 1)", "LIST_GET('abc', 1)", "LIST_GET(1, NULL)", "ARRAY_GET(TRUE, 0)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(seaglass_sql::ExpressionError::TypeMismatch(_))), "rule: {expression}");
    }
}

#[test]
fn list_join_unsigned_elements_and_replacements_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "ARRAY_TO_STRING([HASH(1), HASH(2)], '|')",
        "LIST_JOIN([MD5_NUMBER('a'), MD5_NUMBER('b')], '|')",
        "ARRAY_JOIN([1, NULL], '|', MD5_NUMBER('a'))",
        "ARRAY_TO_STRING([HASH(1), 1.5], '|')",
        "ARRAY_JOIN([NULL, 'a', NULL], '|', '')",
        "ARRAY_TO_STRING([NULL, 'a', NULL], '|')",
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        let expected = result.column("v").expect("v").str().expect("text").get(0).expect("one value");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::String(expected.to_string()), "{expression}");
    }
}

#[test]
fn floating_ranges_reject_nonfinite_and_nonadvancing_inputs() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("RANGE(1e20, 2e20, 1.0)", "step does not advance"),
        ("RANGE(-1e20, -2e20, -1.0)", "step does not advance"),
        ("RANGE(CAST('NaN' AS DOUBLE), 3.0)", "arguments must be finite"),
        ("GENERATE_SERIES(0.0, CAST('inf' AS DOUBLE))", "arguments must be finite"),
        ("RANGE(0.0, 3.0, CAST('inf' AS DOUBLE))", "arguments must be finite"),
    ] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::EvaluationError(message)) if message.contains(expected)), "{expression}");
    }
    for (expression, expected) in [
        ("GENERATE_SERIES(1e20, 1e20, 1.0)", vec![1e20]),
        ("GENERATE_SERIES(0.0, 1.0, 0.25)", vec![0.0, 0.25, 0.5, 0.75, 1.0]),
        ("RANGE(1.0, 0.0, -0.25)", vec![1.0, 0.75, 0.5, 0.25]),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::List(expected.into_iter().map(AdapterValue::Float).collect()), "{expression}");
    }
}

#[test]
fn integer_ranges_preserve_full_width_values_and_stop_at_overflow() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("RANGE(9007199254740993, 9007199254740996)", vec![9007199254740993_i64, 9007199254740994, 9007199254740995]),
        ("GENERATE_SERIES(9007199254740995, 9007199254740993, -1)", vec![9007199254740995, 9007199254740994, 9007199254740993]),
        ("GENERATE_SERIES(9223372036854775806, 9223372036854775807)", vec![i64::MAX - 1, i64::MAX]),
        ("GENERATE_SERIES(-9223372036854775807, -9223372036854775808, -1)", vec![i64::MIN + 1, i64::MIN]),
        ("RANGE(9223372036854775806, 9223372036854775807, 2)", vec![i64::MAX - 1]),
        ("RANGE(1, 3, 0)", vec![]),
        ("GENERATE_SERIES(3, 1)", vec![]),
    ] {
        let expected = AdapterValue::List(expected.into_iter().map(AdapterValue::Integer).collect());
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn list_resize_rejects_unrepresentable_capacity() {
    use seaglass_sql::{adapters::ValidationAdapter, ExpressionError};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    assert!(matches!(
        adapter.evaluate_expression("LIST_RESIZE([], 9223372036854775807)", &data),
        Err(ExpressionError::EvaluationError(message)) if message == "LIST_RESIZE result is too large"
    ));
}

#[test]
fn character_and_space_argument_casts_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("CHR((HASH(1) & 0) | 65)", Some("A")),
        ("NCHAR((MD5_NUMBER('a') & 0) | 65)", Some("A")),
        ("SPACE(TRUE)", Some(" ")),
        ("CHR(DATE '1970-03-07')", Some("A")),
        ("CHR(TIMESTAMP '1970-01-01 00:00:00.000065')", Some("A")),
        ("CHR(TIME '00:00:00.000000065')", Some("A")),
        ("SPACE((HASH(1) & 0) | 2)", Some("  ")),
        ("CHR(' 65 ')", None),
        ("SPACE(' 2 ')", None),
        ("CHR('65.0')", None),
        ("SPACE(1e30)", None),
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(result.column("v").expect("v").str().expect("text").get(0), expected, "SQL: {expression}");
        let expected = expected.map_or(AdapterValue::Null, |value| AdapterValue::String(value.to_string()));
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "rule: {expression}");
    }
}

#[test]
fn concat_ws_unsigned_values_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "CONCAT_WS('|', HASH(1), MD5_NUMBER('a'))",
        "CONCAT_WS('|', NULL, HASH(1), '', MD5_NUMBER('a'), NULL)",
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        let expected = result.column("v").expect("v").str().expect("text").get(0).expect("one value");
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::String(expected.to_string()), "{expression}");
    }
}

#[test]
fn concat_ws_formats_integer_extremes_without_losing_digits() {
    use seaglass_sql::adapters::AdapterValue;
    let data = row(&[
        ("signed", AdapterValue::Integer(i64::MIN)),
        ("unsigned", AdapterValue::Unsigned(u64::MAX)),
        ("wide", AdapterValue::Unsigned128(u128::MAX)),
    ]);
    assert_eq!(
        evaluate_expression("CONCAT_WS('|', signed, NULL, '', unsigned, wide)", &data),
        AdapterValue::String("-9223372036854775808||18446744073709551615|340282366920938463463374607431768211455".into()),
    );
}

#[test]
fn scalar_float_text_coercion_uses_native_spelling() {
    use seaglass_sql::adapters::AdapterValue::{self, Boolean};
    let data = row(&[("ratio", AdapterValue::Float(0.1 + 0.2)), ("big", AdapterValue::Float(1e20))]);
    for (expression, expected) in [
        ("CONCAT_WS('|', 1.5, 1.0, ratio, big, 1.25e-5, 1e-7, -0.0)", AdapterValue::String("1.5|1.0|0.30000000000000004|1e+20|0.0000125|1e-7|-0.0".into())),
        ("CONCAT_WS('|', CAST('NaN' AS DOUBLE), CAST('inf' AS DOUBLE), CAST('-inf' AS DOUBLE))", AdapterValue::String("nan|inf|-inf".into())),
        ("STARTS_WITH('1.5 kg', 1.5)", Boolean(true)),
        ("CONTAINS('x=1e+20', big)", Boolean(true)),
        ("CONCAT_WS('|', DATE '0001-01-01', TIMESTAMP '2024-01-05T03:04:05', TIMESTAMP '1969-12-31 23:59:59.5')", AdapterValue::String("0001-01-01|2024-01-05 03:04:05.000000|1969-12-31 23:59:59.500000".into())),
        ("STARTS_WITH('2024-01-05 03:04', DATE '2024-01-05')", Boolean(true)),
        ("ENDS_WITH('2024-01-05 03:04:05', TIMESTAMP '2024-01-05 03:04:05')", Boolean(false)),
        ("RLIKE('at 1969-12-31', DATE '1969-12-31')", Boolean(true)),
        ("ENDS_WITH('1.0', 1)", Boolean(false)),
        ("ENDS_WITH('1.0', 1.0)", Boolean(true)),
        ("RLIKE('0.30000000000000004', ratio)", Boolean(true)),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
}

#[test]
fn scalar_datediff_matches_native_unit_semantics() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Integer, Null}, ValidationAdapter}, ExpressionError};
    let data = row(&[
        ("start", AdapterValue::DateTime("2024-01-31 23:30:00".into())),
        ("finish", AdapterValue::DateTime("2024-03-01 00:15:30".into())),
        ("missing", Null),
    ]);
    for (expression, expected) in [
        ("DATEDIFF('day', start, finish)", Integer(29)),
        ("DATEDIFF(days, finish, start)", Integer(-29)),
        ("DATEDIFF('day', DATE '2024-01-31', DATE '2024-03-01')", Integer(30)),
        ("DATEDIFF('hour', start, finish)", Integer(697)),
        ("DATEDIFF('minute', start, finish)", Integer(41805)),
        ("DATEDIFF('second', start, finish)", Integer(2_508_330)),
        ("DATEDIFF('millisecond', DATE '2024-01-31', finish)", Integer(2_592_930_000)),
        ("DATEDIFF('ms', start, finish)", Integer(2_508_330_000)),
        ("DATEDIFF('week', DATE '2024-01-07', DATE '2024-01-08')", Integer(1)),
        ("DATEDIFF('week', DATE '2024-01-01', DATE '2024-01-07')", Integer(0)),
        ("DATEDIFF('month', start, finish)", Integer(2)),
        ("DATEDIFF('quarter', DATE '2023-12-31', DATE '2024-01-01')", Integer(1)),
        ("DATEDIFF('YEARS', DATE '2023-12-31', DATE '2024-01-01')", Integer(1)),
        ("DATEDIFF('day', missing, finish)", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("DATEDIFF('day', start, finish) BETWEEN 0 AND 31", &data));
    let adapter = ValidationAdapter::new();
    for expression in ["DATEDIFF('foo', start, finish)", "DATEDIFF(UPPER('day'), start, finish)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::UnsupportedOperation(_))), "{expression}");
    }
    for expression in ["DATEDIFF('day', '2024-01-01', '2024-01-03')", "DATEDIFF('day', 5, 6)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    assert!(matches!(adapter.evaluate_expression("DATEDIFF(start, finish)", &data), Err(ExpressionError::InvalidArgumentCount { .. })));
}

#[test]
fn scalar_regex_match_and_levenshtein_match_native_results() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Boolean, Integer, Null}, ValidationAdapter}, ExpressionError};
    let data = row(&[("code", AdapterValue::String("AB-12".into())), ("missing", Null)]);
    for function in ["REGEXP_LIKE", "REGEX_MATCH", "REGEXP_MATCH", "RLIKE"] {
        for (arguments, expected) in [
            ("code, '[0-9]+'", Boolean(true)),
            ("code, '^B'", Boolean(false)),
            ("code, '(?i)ab'", Boolean(true)),
            ("code, ''", Boolean(true)),
            ("'é😊', '😊$'", Boolean(true)),
            ("'a1', 1", Boolean(true)),
            ("'true', TRUE", Boolean(true)),
            ("missing, 'a'", Null),
            ("code, missing", Null),
        ] {
            let expression = format!("{function}({arguments})");
            assert_eq!(evaluate_expression(&expression, &data), expected, "{expression}");
        }
    }
    for (expression, expected) in [
        ("LEVENSHTEIN('kitten', 'sitting')", Integer(3)),
        ("LEVENSHTEIN('', '')", Integer(0)),
        ("LEVENSHTEIN('abc', '')", Integer(3)),
        ("LEVENSHTEIN('é😊', 'e😊')", Integer(1)),
        ("LEVENSHTEIN('前a😊終', '前bc😊終')", Integer(2)),
        ("LEVENSHTEIN('😊終', 'x😊終')", Integer(1)),
        ("LEVENSHTEIN('x😊終', '😊終')", Integer(1)),
        ("LEVENSHTEIN('ab', 'ba')", Integer(2)),
        ("LEVENSHTEIN(missing, 'a')", Null),
        ("LEVENSHTEIN(1, 'a')", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("REGEXP_LIKE(code, '^[A-Z]{2}-[0-9]{2}$') AND LEVENSHTEIN(code, 'AB-13') = 1", &data));
    let adapter = ValidationAdapter::new();
    assert!(matches!(adapter.evaluate_expression("REGEXP_LIKE('a', '(')", &data), Err(ExpressionError::SyntaxError(_))));
    {
        let expression = "REGEXP_LIKE(12, '1')";
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    for expression in ["REGEXP_LIKE('a')", "LEVENSHTEIN('a', 'b', 'c')"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
}

#[test]
fn scalar_extract_and_date_part_match_native_components() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Integer, Null}, ValidationAdapter}, ExpressionError};
    let data = row(&[("day", AdapterValue::Date("2024-03-05".into())), ("at", AdapterValue::DateTime("1969-12-31 23:59:58.5".into())), ("missing", Null)]);
    for (expression, expected) in [
        ("EXTRACT(YEAR FROM day)", Integer(2024)),
        ("EXTRACT(MONTH FROM day)", Integer(3)),
        ("DATE_PART('day', day)", Integer(5)),
        ("DATE_PART('yr', day)", Integer(2024)),
        ("DATE_PART('mon', day)", Integer(3)),
        ("DATE_PART('dayofmonth', day)", Integer(5)),
        ("DATE_PART('weekofyear', day)", Integer(10)),
        ("DATE_PART('d', day)", Integer(5)),
        ("DATE_PART('w', day)", Integer(10)),
        ("DATE_PART('y', day)", Integer(2024)),
        ("DATE_PART('h', at)", Integer(23)),
        ("DATE_PART('m', at)", Integer(59)),
        ("DATE_PART('s', at)", Integer(58)),
        ("DATE_PART('ms', at)", Integer(58_500)),
        ("DATE_PART('us', at)", Integer(58_500_000)),
        ("EXTRACT(ISOYEAR FROM day)", Integer(2024)),
        ("EXTRACT(CENTURY FROM day)", Integer(21)),
        ("DATE_PART('decade', day)", Integer(202)),
        ("DATE_PART('millennium', day)", Integer(3)),
        ("DATE_PART('doy', day)", Integer(65)),
        ("DATE_PART('dayofyear', day)", Integer(65)),
        ("DATE_PART('isodow', day)", Integer(2)),
        ("DATE_PART('weekday', day)", Integer(2)),
        ("EXTRACT(WEEK FROM day)", Integer(10)),
        ("DATE_PART('quarter', day)", Integer(1)),
        ("EXTRACT(DOW FROM day)", Integer(2)),
        ("EXTRACT(DAYOFWEEK FROM day)", Integer(2)),
        ("DATE_PART('dayofweek', day)", Integer(2)),
        ("EXTRACT(HOUR FROM TIMESTAMP '2024-03-05 13:07:09')", Integer(13)),
        ("DATE_PART('minute', TIMESTAMP '2024-03-05 13:07:09')", Integer(7)),
        ("DATE_PART('hr', TIMESTAMP '2024-03-05 13:07:09')", Integer(13)),
        ("DATE_PART('min', TIMESTAMP '2024-03-05 13:07:09')", Integer(7)),
        ("EXTRACT(SECOND FROM at)", Integer(58)),
        ("DATE_PART('sec', at)", Integer(58)),
        ("DATE_PART('msec', at)", Integer(58_500)),
        ("DATE_PART('usec', at)", Integer(58_500_000)),
        ("EXTRACT(WEEK FROM at)", Integer(1)),
        ("EXTRACT(ISODOW FROM at)", Integer(3)),
        ("EXTRACT(CENTURY FROM at)", Integer(20)),
        ("DATE_PART('decade', at)", Integer(196)),
        ("DATE_PART('millennium', at)", Integer(2)),
        ("EXTRACT(EPOCH FROM day)", AdapterValue::Float(1_709_596_800.0)),
        ("EPOCH(day)", AdapterValue::Float(1_709_596_800.0)),
        ("DATE_PART('epoch', at)", AdapterValue::Float(-1.5)),
        ("EPOCH(at)", AdapterValue::Float(-1.5)),
        ("EPOCH_MS(day)", Integer(1_709_596_800_000)),
        ("EPOCH_US(at)", Integer(-1_500_000)),
        ("EPOCH_MS(at)", Integer(-1_500)),
        ("EPOCH_NS(at)", Integer(-1_500_000_000)),
        ("ISOYEAR(day)", Integer(2024)),
        ("CENTURY(day)", Integer(21)),
        ("DECADE(day)", Integer(202)),
        ("MILLENNIUM(day)", Integer(3)),
        ("QUARTER(day)", Integer(1)),
        ("WEEK(day)", Integer(10)),
        ("DAYOFYEAR(day)", Integer(65)),
        ("ISODOW(day)", Integer(2)),
        ("WEEKDAY(day)", Integer(2)),
        ("DAYOFWEEK(day)", Integer(2)),
        ("DAYOFMONTH(day)", Integer(5)),
        ("MILLISECOND(at)", Integer(58_500)),
        ("MICROSECOND(at)", Integer(58_500_000)),
        ("NANOSECOND(at)", Integer(58_500_000_000)),
        ("JULIAN(day)", AdapterValue::Float(2_460_375.0)),
        ("JULIAN(at)", AdapterValue::Float(2_440_588.0 - 1.5 / 86_400.0)),
        ("EXTRACT(EPOCH FROM TIMESTAMP '2024-03-05 00:00:00.123456789')", AdapterValue::Float(1_709_596_800.123456)),
        ("DATE_PART('epoch', TIMESTAMP '1969-12-31 23:59:59.999999999')", AdapterValue::Float(-0.000001)),
        ("DATE_PART('isoweekday', at)", Integer(3)),
        ("EXTRACT(QUARTER FROM at)", Integer(4)),
        ("DATE_PART('dow', at)", Integer(3)),
        ("DATE_PART('dayofweek', at)", Integer(3)),
        ("EXTRACT(YEAR FROM missing)", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("EXTRACT(YEAR FROM day) = 2024 AND DATE_PART('month', day) BETWEEN 1 AND 3", &data));
    let adapter = ValidationAdapter::new();
    for expression in ["EXTRACT(HOUR FROM day)", "EXTRACT(YEAR FROM '2024-03-05')", "EXTRACT(YEAR FROM 5)", "DATE_PART(1, day)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    assert!(matches!(adapter.evaluate_expression("DATE_PART('year')", &data), Err(ExpressionError::InvalidArgumentCount { .. })));
}

#[test]
fn scalar_dateadd_matches_native_units() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("DATEADD('day', 1, DATE '2024-03-05')", AdapterValue::Date("2024-03-06".into())),
        ("DATESUB('day', DATE '2024-01-05', DATE '2024-01-07')", AdapterValue::Integer(2)),
        ("DATE_ADD(DATE '2024-01-05', 2)", AdapterValue::Date("2024-01-07".into())),
        ("DATE_SUB(DATE '2024-01-05', '2')", AdapterValue::Date("2024-01-03".into())),
        ("DATE_ADD(DATE '2024-01-05', 2.9)", AdapterValue::Null),
        ("DATEADD('d', -1, DATE '2024-03-01')", AdapterValue::Date("2024-02-29".into())),
        ("DATEADD('day', TRUE, DATE '2024-01-01')", AdapterValue::Date("2024-01-02".into())),
        ("DATEADD('day', 1.9, DATE '2024-01-01')", AdapterValue::Date("2024-01-02".into())),
        ("DATEADD('day', '1', DATE '2024-01-01')", AdapterValue::Date("2024-01-02".into())),
        ("DATEADD('month', 1, DATE '2024-01-31')", AdapterValue::Date("2024-02-29".into())),
        ("DATEADD('quarter', 1, DATE '2024-01-15')", AdapterValue::Date("2024-04-15".into())),
        ("DATEADD('year', -1, DATE '2024-02-29')", AdapterValue::Date("2023-02-28".into())),
        ("DATEADD('hour', 2, TIMESTAMP '2024-03-05 01:02:03')", AdapterValue::DateTime("2024-03-05 03:02:03".into())),
        ("DATEADD('min', 1, TIMESTAMP '2024-03-05 01:02:03')", AdapterValue::DateTime("2024-03-05 01:03:03".into())),
        ("DATEADD('ms', 1, TIMESTAMP '2024-03-05 00:00:00')", AdapterValue::DateTime("2024-03-05 00:00:00.001".into())),
        ("DATEADD('m', 1, DATE '2024-01-15')", AdapterValue::Date("2024-02-15".into())),
        ("DATEADD('day', NULL, DATE '2024-01-15')", AdapterValue::Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_split_matches_native_values() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = row(&[("s", AdapterValue::String("a,b".into()))]);
    for (expression, expected) in [
        ("STRING_SPLIT(s, ',')", AdapterValue::List(vec![AdapterValue::String("a".into()), AdapterValue::String("b".into())])),
        ("SPLIT(s, NULL)", AdapterValue::List(vec![AdapterValue::String("a,b".into())])),
        ("STR_SPLIT(s, '')", AdapterValue::List(vec![AdapterValue::String("a".into()), AdapterValue::String(",".into()), AdapterValue::String("b".into())])),
        ("STRING_SPLIT('', '')", AdapterValue::List(vec![AdapterValue::String(String::new())])),
        ("REGEXP_COUNT('a1b22', '[0-9]+')", AdapterValue::Integer(2)),
        ("REGEXP_COUNT('abc', '')", AdapterValue::Integer(4)),
        ("REGEXP_COUNT('', '')", AdapterValue::Integer(1)),
        ("REGEX_COUNT('abc', 'z')", AdapterValue::Integer(0)),
        ("REGEXP_COUNT('abc', NULL)", AdapterValue::Null),
        ("REGEXP_SPLIT_PART('abc', '', 2)", AdapterValue::String("b".into())),
        ("REGEXP_SPLIT_PART('abc', '', 5)", AdapterValue::Null),
        ("REGEXP_SPLIT_PART('abc', '', -1)", AdapterValue::String("c".into())),
        ("REGEXP_SPLIT_PART('abc', '[0-9]', 1)", AdapterValue::String("abc".into())),
        ("REGEXP_SPLIT_PART('é😊z', '', 2)", AdapterValue::String("😊".into())),
        ("REGEX_SPLIT_PART('é😊z', '', -3)", AdapterValue::String("é".into())),
        ("REGEXP_SPLIT_PART('é😊z', '', -4)", AdapterValue::Null),
        ("REGEXP_SPLIT_PART('', '', 1)", AdapterValue::Null),
        ("REGEX_SPLIT_PART('', '', -1)", AdapterValue::Null),
        ("REGEXP_SPLIT_PART('', '', 2)", AdapterValue::Null),
        ("REGEXP_SPLIT_PART('', '', -2)", AdapterValue::Null),
        ("REGEXP_SPLIT_PART('', '', 0)", AdapterValue::Null),
        ("REGEXP_SPLIT_PART('a,,b,', ',', -1)", AdapterValue::String(String::new())),
        ("REGEXP_SPLIT_PART('a,,b,', ',', 2)", AdapterValue::String(String::new())),
        ("REGEXP_SPLIT_PART('a,,b,', ',', 0)", AdapterValue::Null),
        ("REGEXP_SUBSTR('abc123', '[0-9]+')", AdapterValue::String("123".into())),
        ("REGEXP_EXTRACT_ALL('a1b22', '[0-9]+')", AdapterValue::List(vec![AdapterValue::String("1".into()), AdapterValue::String("22".into())])),
        ("REGEX_EXTRACT_ALL('abc', '')", AdapterValue::List(vec![AdapterValue::String(String::new()); 4])),
        ("REGEXP_EXTRACT_ALL('', '')", AdapterValue::List(vec![AdapterValue::String(String::new())])),
        ("REGEXP_EXTRACT_ALL('abc', NULL)", AdapterValue::Null),
        ("REGEXP_EXTRACT_ALL(NULL, 'x')", AdapterValue::Null),
        ("REGEXP_SPLIT_TO_ARRAY(s, ',')", AdapterValue::List(vec![AdapterValue::String("a".into()), AdapterValue::String("b".into())])),
        ("REGEXP_SPLIT(s, '')", AdapterValue::List(vec![AdapterValue::String("a".into()), AdapterValue::String(",".into()), AdapterValue::String("b".into())])),
        ("REGEXP_SPLIT_TO_ARRAY(s, NULL)", AdapterValue::List(vec![AdapterValue::String("a,b".into())])),
        ("REGEXP_SPLIT_TO_ARRAY(NULL, ',')", AdapterValue::Null),
        ("STRING_SPLIT(NULL, ',')", AdapterValue::Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn text_byte_encoders_preserve_utf8_and_zero_bytes() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    for (expression, expected) in [
        ("HEX('é😊')", "C3A9F09F988A"),
        ("TO_BINARY('é')", "1100001110101001"),
        ("HEX(CHR(0))", "00"),
        ("TO_BINARY(CHR(0))", "00000000"),
        ("HEX('')", ""),
        ("TO_BINARY('')", ""),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &row).expect(expression), AdapterValue::String(expected.to_string()));
        let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(expression);
        assert_eq!(native.column("v").expect("v").str().expect("text").get(0), Some(expected), "{expression}");
    }
}

#[test]
fn scalar_list_inspection_matches_native_values() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = row(&[
        ("items", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into())])),
        ("nulls", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::Null])),
        ("other", AdapterValue::List(vec![AdapterValue::String("y".into())])),
        ("numlist", AdapterValue::List(vec![AdapterValue::Integer(3), AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("textlist", AdapterValue::List(vec![AdapterValue::String("b".into()), AdapterValue::String("a".into())])),
        ("indices", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(5)])),
        ("mask", AdapterValue::List(vec![AdapterValue::Boolean(true), AdapterValue::Boolean(false)])),
        ("gather_indices", AdapterValue::List(vec![AdapterValue::Integer(0), AdapterValue::Integer(2), AdapterValue::Integer(-1)])),
        ("float_needles", AdapterValue::List(vec![AdapterValue::Float(3.0)])),
        ("mixed_nums", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Float(1.0), AdapterValue::Integer(2)])),
        ("float_all", AdapterValue::List(vec![AdapterValue::Float(3.0), AdapterValue::Float(1.0)])),
    ]);
    for (expression, expected) in [
        ("LIST_LEN(items)", AdapterValue::Integer(2)),
        ("ARRAY_LENGTH(items)", AdapterValue::Integer(2)),
        ("CARDINALITY(items)", AdapterValue::Integer(2)),
        ("LIST_ANY_VALUE(items)", AdapterValue::String("x".into())),
        ("LIST_ANY_VALUE(nulls)", AdapterValue::Null),
        ("LIST_REVERSE(items)", AdapterValue::List(vec![AdapterValue::String("x".into()), AdapterValue::Null])),
        ("ARRAY_REVERSE(items)", AdapterValue::List(vec![AdapterValue::String("x".into()), AdapterValue::Null])),
        ("LIST_CONTAINS(items, 'x')", AdapterValue::Boolean(true)),
        ("LIST_HAS(items, 'x')", AdapterValue::Boolean(true)),
        ("LIST_CONTAINS(items, NULL)", AdapterValue::Null),
        ("LIST_POSITION(items, 'x')", AdapterValue::Integer(2)),
        ("ARRAY_POSITION(items, NULL)", AdapterValue::Integer(1)),
        ("LIST_HEAD(items, 1)", AdapterValue::List(vec![AdapterValue::Null])),
        ("LIST_TAIL(items, 1)", AdapterValue::List(vec![AdapterValue::String("x".into())])),
        ("LIST_HEAD(items, NULL)", AdapterValue::Null),
        ("LIST_SLICE(items, 1, 1)", AdapterValue::List(vec![AdapterValue::Null])),
        ("LIST_SLICE(items, -1, -1)", AdapterValue::List(vec![AdapterValue::String("x".into())])),
        ("ARRAY_SLICE(items, 2, 1)", AdapterValue::List(vec![])),
        ("LIST_SLICE(items, 1, NULL)", AdapterValue::Null),
        ("LIST_APPEND(items, 'y')", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into()), AdapterValue::String("y".into())])),
        ("LIST_FILL_NULL(items, 'y')", AdapterValue::List(vec![AdapterValue::String("y".into()), AdapterValue::String("x".into())])),
        ("LIST_REPLACE(items, 'x', 'z')", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("z".into())])),
        ("LIST_GATHER_EVERY(numlist, 2)", AdapterValue::List(vec![AdapterValue::Integer(3), AdapterValue::Integer(2)])),
        ("LIST_SELECT(items, indices)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into()), AdapterValue::Null])),
        ("LIST_WHERE(items, mask)", AdapterValue::List(vec![AdapterValue::Null])),
        ("ARRAY_WHERE([['a'], ['b']], [FALSE, TRUE])", AdapterValue::List(vec![AdapterValue::List(vec![AdapterValue::String("b".into())])])),
        ("LIST_WHERE(['a', 'b'], [FALSE])", AdapterValue::List(Vec::new())),
        ("CONCAT(items, other)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into()), AdapterValue::String("y".into())])),
        ("CONCAT(items, NULL, other)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into()), AdapterValue::String("y".into())])),
        ("CONCAT_WS(',', items, other)", AdapterValue::String("[NULL, x],[y]".into())),
        ("CONCAT_WS('|', numlist, NULL, items)", AdapterValue::String("[3, 1, 2]|[NULL, x]".into())),
        ("[1, 2, 3][1:2]", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("[1, 2, 3][0:2]", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("[1, 2, 3][3:1]", AdapterValue::List(Vec::new())),
        ("ARRAY_CROSS_PRODUCT([1, 0, 0], [0, 1, 0])", AdapterValue::List(vec![AdapterValue::Float(0.0), AdapterValue::Float(0.0), AdapterValue::Float(1.0)])),
        ("LIST_CROSS_PRODUCT([1, 2, 3], [4, 5, 6])", AdapterValue::List(vec![AdapterValue::Float(-3.0), AdapterValue::Float(6.0), AdapterValue::Float(-3.0)])),
        ("LIST_AGGREGATE([1, 2, 3], 'sum')", AdapterValue::Integer(6)),
        ("LIST_AGGREGATE([2, 3], 'product')", AdapterValue::Float(6.0)),
        ("LIST_AGGREGATE([1.5, NULL, 2], 'PRODUCT')", AdapterValue::Float(3.0)),
        ("LIST_AGGREGATE([], 'product')", AdapterValue::Null),
        ("LIST_AGGREGATE([NULL, NULL], 'product')", AdapterValue::Null),
        ("LIST_AGGREGATE([TRUE, FALSE, TRUE], 'count_if')", AdapterValue::Integer(2)),
        ("LIST_AGGREGATE([], 'count_if')", AdapterValue::Null),
        ("LIST_AGGREGATE([TRUE, FALSE], 'bool_and')", AdapterValue::Boolean(false)),
        ("LIST_AGGREGATE([TRUE, FALSE], 'bool_or')", AdapterValue::Boolean(true)),
        ("LIST_AGGREGATE([TRUE, NULL], 'bool_and')", AdapterValue::Boolean(true)),
        ("LIST_AGGREGATE([], 'bool_and')", AdapterValue::Null),
        ("LIST_AGGREGATE([2, NULL, 3], 'list')", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Null, AdapterValue::Integer(3)])),
        ("LIST_AGGREGATE([2, 1.5], 'list')", AdapterValue::List(vec![AdapterValue::Float(2.0), AdapterValue::Float(1.5)])),
        ("LIST_AGGREGATE([], 'list')", AdapterValue::Null),
        ("LIST_AGGREGATE([2, NULL, 3], 'string_agg')", AdapterValue::String("2,3".into())),
        ("LIST_AGGREGATE([1.5, 2], 'string_agg')", AdapterValue::String("1.5,2.0".into())),
        ("LIST_AGGREGATE([2, 3], 'first')", AdapterValue::Integer(2)),
        ("LIST_AGGREGATE([2, 3], 'last')", AdapterValue::Integer(3)),
        ("LIST_AGGREGATE([2, 3], 'var_pop')", AdapterValue::Float(0.25)),
        ("LIST_AGGREGATE([2, 3], 'stddev_pop')", AdapterValue::Float(0.5)),
        ("LIST_AGGREGATE([2, 2, 3], 'mode')", AdapterValue::Integer(2)),
        ("LIST_AGGREGATE([2, 2.0], 'mode')", AdapterValue::Float(2.0)),
        ("LIST_AGGREGATE([2, 3], 'bit_and')", AdapterValue::Integer(2)),
        ("LIST_AGGREGATE([2, 3], 'bit_or')", AdapterValue::Integer(3)),
        ("LIST_AGGREGATE([2, 3], 'bit_xor')", AdapterValue::Integer(1)),
        ("LIST_AGGREGATE([NULL, 3], 'any_value')", AdapterValue::Integer(3)),
        ("LIST_AGGREGATE([], 'any_value')", AdapterValue::Null),
        ("LIST_AGGREGATE([9007199254740993, 1], 'sum')", AdapterValue::Integer(9007199254740994)),
        ("LIST_AGGR([1, 2, 3], 'avg')", AdapterValue::Float(2.0)),
        ("ARRAY_AGGREGATE([1, 2, 3], 'median')", AdapterValue::Float(2.0)),
        ("LIST_AGGREGATE([3, 1, 2], 'min')", AdapterValue::Integer(1)),
        ("LIST_AGGREGATE([3, 1, 2], 'max')", AdapterValue::Integer(3)),
        ("LIST_AGGREGATE([1, 2, 3], 'count')", AdapterValue::Integer(3)),
        ("LIST_AGGREGATE(['a', NULL, ''], 'COUNT')", AdapterValue::Integer(2)),
        ("LIST_AGGREGATE([NULL, NULL], 'count')", AdapterValue::Integer(0)),
        ("LIST_AGGREGATE([], 'count')", AdapterValue::Integer(0)),
        ("LIST_AGGREGATE([], 'sum')", AdapterValue::Null),
        ("LIST_DOT_PRODUCT([1, 2], [3, 4])", AdapterValue::Float(11.0)),
        ("ARRAY_DOT_PRODUCT([1, 2], [3, 4])", AdapterValue::Float(11.0)),
        ("LIST_NEGATIVE_DOT_PRODUCT([1, 2], [3, 4])", AdapterValue::Float(-11.0)),
        ("LIST_DISTANCE([0, 0], [3, 4])", AdapterValue::Float(5.0)),
        ("LIST_COSINE_SIMILARITY([1, 2], [1, 2])", AdapterValue::Float(1.0)),
        ("LIST_COSINE_SIMILARITY([0, 0], [1, 2])", AdapterValue::Float(-1.0)),
        ("ARRAY_FLATTEN([[1, 2], [3]])", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("FLATTEN([[1, 2], NULL, [3]])", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("ARRAY_FLATTEN([[1, 2], NULL, [3]])", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Null, AdapterValue::Integer(3)])),
        ("FLATTEN([])", AdapterValue::List(Vec::new())),
        ("LIST_HEAD([1, 2, 3], -1)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("LIST_TAIL([1, 2, 3], -1)", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("LIST_EXTRACT([10, 20, 30], 2)", AdapterValue::Integer(20)),
        ("LIST_GET([10, 20, 30], 0)", AdapterValue::Null),
        ("LIST_GET([10, 20, 30], -1)", AdapterValue::Null),
        ("LIST_EXTRACT([10, 20, 30], -1)", AdapterValue::Integer(30)),
        ("LIST_ELEMENT([10, 20], '1')", AdapterValue::Integer(10)),
        ("LIST_ELEMENT([10, 20], TRUE)", AdapterValue::Integer(10)),
        ("LIST_EXTRACT([10, 20, 30], 1.9)", AdapterValue::Integer(10)),
        ("ARRAY_GET([], 1)", AdapterValue::Null),
        ("ARRAY_POP_BACK([1, 2, 3])", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("ARRAY_POP_FRONT([1, 2, 3])", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("ARRAY_POP_BACK([])", AdapterValue::List(Vec::new())),
        ("ARRAY_INSERT([1], 1, 2.0)", AdapterValue::List(vec![AdapterValue::Float(2.0), AdapterValue::Float(1.0)])),
        ("ARRAY_INSERT([1], 1, '2')", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(1)])),
        ("ARRAY_INSERT([1.0], 1, '2.5')", AdapterValue::List(vec![AdapterValue::Float(2.5), AdapterValue::Float(1.0)])),
        ("ARRAY_INSERT([1], 1, 'x')", AdapterValue::List(vec![AdapterValue::String("x".into()), AdapterValue::Integer(1)])),
        ("LIST_RESIZE([1], 2, 2.0)", AdapterValue::List(vec![AdapterValue::Float(1.0), AdapterValue::Float(2.0)])),
        ("LIST_RESIZE([1], 3, '2')", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(2)])),
        ("LIST_RESIZE([1.0], 3, '2.5')", AdapterValue::List(vec![AdapterValue::Float(1.0), AdapterValue::Float(2.5), AdapterValue::Float(2.5)])),
        ("ARRAY_INSERT([1, 2, 3], 2, 9)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(9), AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("ARRAY_INSERT([1, 2], 5, 9)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(9)])),
        ("ARRAY_TO_STRING([1, 2], NULL)", AdapterValue::String("1,2".into())),
        ("LIST_JOIN([1, 2], NULL)", AdapterValue::Null),
        ("LIST_JOIN([1, NULL, 2], ',')", AdapterValue::Null),
        ("LIST_JOIN([1.5, 2], ',')", AdapterValue::String("1.5,2.0".into())),
        ("ARRAY_JOIN([1, NULL, 2], ',')", AdapterValue::String("1,2".into())),
        ("LIST_JOIN([], NULL)", AdapterValue::String(String::new())),
        ("LIST_JOIN([1, NULL, 2], ',', 0)", AdapterValue::String("1,0,2".into())),
        ("LIST_JOIN([1, NULL, 2], ',', TRUE)", AdapterValue::String("1,true,2".into())),
        ("LIST_JOIN([1, NULL, 2], ',', 1.5)", AdapterValue::String("1,1.5,2".into())),
        ("ARRAY_REMOVE([1, 2, 1], 1)", AdapterValue::List(vec![AdapterValue::Integer(2)])),
        ("ARRAY_REPLACE([1, 2, 1], 1, 9)", AdapterValue::List(vec![AdapterValue::Integer(9), AdapterValue::Integer(2), AdapterValue::Integer(9)])),
        ("LIST_REPLACE([1, 2], 1.0, 9)", AdapterValue::List(vec![AdapterValue::Integer(9), AdapterValue::Integer(2)])),
        ("LIST_REPLACE([1, 2], 1, 2.0)", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(2)])),
        ("LIST_REPLACE([1], 1, '2')", AdapterValue::List(vec![AdapterValue::Integer(2)])),
        ("LIST_REPLACE([1], '1', 2)", AdapterValue::List(vec![AdapterValue::Integer(2)])),
        ("LIST_REPLACE([1.0], 1, '2.5')", AdapterValue::List(vec![AdapterValue::Float(2.5)])),
        ("LIST_REPLACE([1.0, 2.0], 1, 2)", AdapterValue::List(vec![AdapterValue::Float(2.0), AdapterValue::Float(2.0)])),
        ("GRADE_UP([30, 10, 20])", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(3), AdapterValue::Integer(1)])),
        ("ARRAY_REMOVE([1, 2], NULL)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("LIST_LEN([1, 2, 3])", AdapterValue::Integer(3)),
        ("LIST_LEN([])", AdapterValue::Integer(0)),
        ("LIST_CONTAINS([1, 2], 2)", AdapterValue::Boolean(true)),
        ("ARRAY_TO_STRING([1, 2], ',')", AdapterValue::String("1,2".into())),
        ("LIST_LEN([[1], [2]])", AdapterValue::Integer(2)),
        ("LIST_CONTAINS(numlist, 3.0)", AdapterValue::Boolean(true)),
        ("LIST_POSITION(numlist, 3.0)", AdapterValue::Integer(1)),
        ("LIST_INDEXOF([10, 20], 20)", AdapterValue::Integer(2)),
        ("LIST_HAS_ANY(numlist, float_needles)", AdapterValue::Boolean(true)),
        ("LIST_HAS_ALL(numlist, float_all)", AdapterValue::Boolean(true)),
        ("CONTAINS(numlist, 1)", AdapterValue::Boolean(true)),
        ("CONTAINS(numlist, 9)", AdapterValue::Boolean(false)),
        ("LIST_GATHER(items, gather_indices)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::Null, AdapterValue::String("x".into())])),
        ("LIST_SHIFT(numlist, 1)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::Integer(3), AdapterValue::Integer(1)])),
        ("REPEAT(numlist, 2)", AdapterValue::List(vec![AdapterValue::Integer(3), AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(3), AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("LIST_RESIZE(numlist, 2)", AdapterValue::List(vec![AdapterValue::Integer(3), AdapterValue::Integer(1)])),
        ("ARRAY_RESIZE(numlist, 4, 9)", AdapterValue::List(vec![AdapterValue::Integer(3), AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(9)])),
        ("ARRAY_SHIFT(numlist, -1)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Null])),
        ("LIST_SHIFT(items, -1)", AdapterValue::List(vec![AdapterValue::String("x".into()), AdapterValue::Null])),
        ("LIST_SHIFT([], -9223372036854775808)", AdapterValue::List(Vec::new())),
        ("LIST_SHIFT(numlist, 0)", AdapterValue::List(vec![AdapterValue::Integer(3), AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("LIST_SHIFT(numlist, -9223372036854775808)", AdapterValue::List(vec![AdapterValue::Null; 3])),
        ("ARRAY_SHIFT(numlist, -9223372036854775807)", AdapterValue::List(vec![AdapterValue::Null; 3])),
        ("LIST_SHIFT(numlist, 9223372036854775807)", AdapterValue::List(vec![AdapterValue::Null; 3])),
        ("ARRAY_FILL_NULL(items, NULL)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into())])),
        ("ARRAY_APPEND(items, NULL)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into()), AdapterValue::Null])),
        ("ARRAY_PREPEND('y', items)", AdapterValue::List(vec![AdapterValue::String("y".into()), AdapterValue::Null, AdapterValue::String("x".into())])),
        ("LIST_PREPEND('y', items)", AdapterValue::List(vec![AdapterValue::String("y".into()), AdapterValue::Null, AdapterValue::String("x".into())])),
        ("ARRAY_PREPEND('y', NULL)", AdapterValue::List(vec![AdapterValue::String("y".into())])),
        ("LIST_CONCAT(items, other)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into()), AdapterValue::String("y".into())])),
        ("LIST_CAT(items, NULL)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into())])),
        ("ARRAY_CONCAT(items, NULL)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into())])),
        ("ARRAY_CAT(NULL, other)", AdapterValue::List(vec![AdapterValue::String("y".into())])),
        ("LIST_SORT(numlist)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("LIST_SORT(numlist, 'DESC')", AdapterValue::List(vec![AdapterValue::Integer(3), AdapterValue::Integer(2), AdapterValue::Integer(1)])),
        ("LIST_REVERSE_SORT(numlist)", AdapterValue::List(vec![AdapterValue::Integer(3), AdapterValue::Integer(2), AdapterValue::Integer(1)])),
        ("LIST_SORT(items, 'ASC', 'NULLS FIRST')", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into())])),
        ("LIST_COUNT([1, 1.0, 2], 1.0)", AdapterValue::Integer(2)),
        ("LIST_COUNT(items)", AdapterValue::Integer(1)),
        ("LIST_COUNT(items, NULL)", AdapterValue::Integer(1)),
        ("LIST_SUM(numlist)", AdapterValue::Integer(6)),
        ("LIST_STRING_AGG([1, 2])", AdapterValue::String("1,2".into())),
        ("LIST_STRING_AGG([1.5, 2])", AdapterValue::String("1.5,2.0".into())),
        ("LIST_STRING_AGG(['a', NULL, 'b'])", AdapterValue::String("a,b".into())),
        ("LIST_STRING_AGG(['', NULL, ''])", AdapterValue::String(",".into())),
        ("ARRAY_STRING_AGG([])", AdapterValue::Null),
        ("LIST_STRING_AGG([NULL, NULL])", AdapterValue::Null),
        ("LIST_MAX([2, 1.5])", AdapterValue::Float(2.0)),
        ("LIST_FIRST([2, 1.5])", AdapterValue::Float(2.0)),
        ("LIST_ANY_VALUE([2, 1.5])", AdapterValue::Float(2.0)),
        ("LIST_AGGREGATE([2, 1.5], 'max')", AdapterValue::Float(2.0)),
        ("LIST_AGGREGATE([2, 1.5], 'first')", AdapterValue::Float(2.0)),
        ("LIST_AGGREGATE([1.5, 2, NULL], 'LAST')", AdapterValue::Float(2.0)),
        ("LIST_AGGREGATE([NULL, NULL], 'last')", AdapterValue::Null),
        ("LIST_PRODUCT([2, 3, 4])", AdapterValue::Float(24.0)),
        ("LIST_PRODUCT([1, NULL, 2])", AdapterValue::Float(2.0)),
        ("LIST_PRODUCT([])", AdapterValue::Null),
        ("LIST_SORT([2, 1.5])", AdapterValue::List(vec![AdapterValue::Float(1.5), AdapterValue::Float(2.0)])),
        ("LIST_SORT([2, 1], TRUE)", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(1)])),
        ("LIST_SORT([2, 1], FALSE)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("LIST_DIFF([1, 4, 10], 1)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::Integer(3), AdapterValue::Integer(6)])),
        ("LIST_DIFF([1, 4, 10], -1)", AdapterValue::List(vec![AdapterValue::Integer(-3), AdapterValue::Integer(-6), AdapterValue::Null])),
        ("LIST_DIFF([1, 2], 0)", AdapterValue::List(vec![AdapterValue::Integer(0), AdapterValue::Integer(0)])),
        ("LIST_DIFF([1.5, 2.5], 1)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::Float(1.0)])),
        ("LIST_DIFF([1, NULL, 4], 1)", AdapterValue::List(vec![AdapterValue::Null; 3])),
        ("BASE64('abc')", AdapterValue::String("YWJj".into())),
        ("JSON_STRUCTURE('{\"a\":1,\"b\":\"x\"}')", AdapterValue::String("{\"a\":\"UBIGINT\",\"b\":\"VARCHAR\"}".into())),
        ("JSON_STRUCTURE('[1,2]')", AdapterValue::String("[\"UBIGINT\"]".into())),
        ("JSON_PRETTY('{\"a\":1}')", AdapterValue::String("{\n    \"a\": 1\n}".into())),
        ("JSON_CONTAINS('{\"a\":1,\"b\":2}', '{\"a\":1}')", AdapterValue::Boolean(true)),
        ("JSON_CONTAINS('[1,2]', '[1]')", AdapterValue::Boolean(true)),
        ("JSON_CONTAINS('[1,2]', '3')", AdapterValue::Boolean(false)),
        ("JSON_CONTAINS('{\"a\":1}', '1')", AdapterValue::Boolean(true)),
        ("JSON_MERGE_PATCH('{\"a\":1}', '{\"b\":2}')", AdapterValue::String("{\"a\":1,\"b\":2}".into())),
        ("JSON_MERGE_PATCH('{\"a\":1}', '{\"a\":null}')", AdapterValue::String("{}".into())),
        ("JSON_ARRAY(1, 'x', NULL, TRUE)", AdapterValue::String("[1,\"x\",null,true]".into())),
        ("JSON_OBJECT('a', 1, 'b', 'x')", AdapterValue::String("{\"a\":1,\"b\":\"x\"}".into())),
        ("JSON_ARRAY()", AdapterValue::String("[]".into())),
        ("JSON_OBJECT()", AdapterValue::String("{}".into())),
        ("JSON_EXTRACT('{\"a\":1}', '$.a')", AdapterValue::String("1".into())),
        ("JSON_EXTRACT_STRING('{\"a\":\"x\"}', '$.a')", AdapterValue::String("x".into())),
        ("JSON_EXTRACT_STRING('{\"a\":1}', '$.a')", AdapterValue::String("1".into())),
        ("JSON_EXTRACT_STRING('{\"a\":{\"b\":1}}', '$.a')", AdapterValue::String("{\"b\":1}".into())),
        ("JSON_VALUE('{\"a\":1}', '$.a')", AdapterValue::String("1".into())),
        ("JSON_EXISTS('{\"a\":1}', '$.a')", AdapterValue::Boolean(true)),
        ("JSON_EXISTS('{\"a\":1}', '$[\"a\"]')", AdapterValue::Boolean(true)),
        ("JSON_EXTRACT('{\"a\":1}', '$[\"a\"]')", AdapterValue::String("1".into())),
        ("JSON_EXISTS('{\"a\":1}', '$.b')", AdapterValue::Boolean(false)),
        ("JSON_EXISTS('[1,2]', '$[1]')", AdapterValue::Boolean(true)),
        ("JSON_KEYS('{\"a\":1,\"b\":2}')", AdapterValue::List(vec![AdapterValue::String("a".into()), AdapterValue::String("b".into())])),
        ("JSON_KEYS('[1,2]')", AdapterValue::List(Vec::new())),
        ("JSON_QUOTE(123)", AdapterValue::String("123".into())),
        ("JSON_QUOTE(TRUE)", AdapterValue::String("true".into())),
        ("JSON_QUOTE('abc')", AdapterValue::String("\"abc\"".into())),
        ("JSON_QUOTE('a\"b')", AdapterValue::String("\"a\\\"b\"".into())),
        ("JSON_VALID('{\"a\":1}')", AdapterValue::Boolean(true)),
        ("JSON_VALID('bad')", AdapterValue::Boolean(false)),
        ("JSON_TYPE('{\"a\":1}')", AdapterValue::String("OBJECT".into())),
        ("JSON_TYPE('[1,2]')", AdapterValue::String("ARRAY".into())),
        ("JSON_TYPE('1')", AdapterValue::String("UBIGINT".into())),
        ("JSON_TYPE('true')", AdapterValue::String("BOOLEAN".into())),
        ("JSON_ARRAY_LENGTH('[1,2,3]')", AdapterValue::Integer(3)),
        ("JSON_ARRAY_LENGTH('{\"a\":1}')", AdapterValue::Integer(0)),
        ("PARSE_FORMATTED_BYTES('1.5 KB')", AdapterValue::Integer(1500)),
        ("PARSE_FORMATTED_BYTES('1 MB')", AdapterValue::Integer(1_000_000)),
        ("HEX('abc')", AdapterValue::String("616263".into())),
        ("HEX(255)", AdapterValue::String("FF".into())),
        ("HEX(-1)", AdapterValue::String("FFFFFFFFFFFFFFFF".into())),
        ("BIN(5)", AdapterValue::String("101".into())),
        ("TO_BINARY('abc')", AdapterValue::String("011000010110001001100011".into())),
        ("UNHEX('616263')", AdapterValue::String("abc".into())),
        ("REGEXP_ESCAPE('a.b')", AdapterValue::String("a\\.b".into())),
        ("REGEXP_ESCAPE('a*b')", AdapterValue::String("a\\*b".into())),
        ("EQUI_WIDTH_BINS(0, 10, 5, FALSE)", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(4), AdapterValue::Integer(6), AdapterValue::Integer(8), AdapterValue::Integer(10)])),
        ("GAMMA(2.0)", AdapterValue::Float(1.0)),
        ("LGAMMA(2.0)", AdapterValue::Float(0.0)),
        ("SINH(0.0)", AdapterValue::Float(0.0)),
        ("COSH(0.0)", AdapterValue::Float(1.0)),
        ("TANH(0.0)", AdapterValue::Float(0.0)),
        ("SIGNBIT(-1.5)", AdapterValue::Boolean(true)),
        ("SIGNBIT(0.0)", AdapterValue::Boolean(false)),
        ("ISFINITE(1.0)", AdapterValue::Boolean(true)),
        ("ISFINITE(CAST('inf' AS DOUBLE))", AdapterValue::Boolean(false)),
        ("ISINF(CAST('inf' AS DOUBLE))", AdapterValue::Boolean(true)),
        ("BAR(5, 0, 10, 5)", AdapterValue::String("██▌  ".into())),
        ("BAR(0, 0, 10, 5)", AdapterValue::String("     ".into())),
        ("CONSTANT_OR_NULL(1, 2)", AdapterValue::Integer(1)),
        ("CONSTANT_OR_NULL(NULL, 2)", AdapterValue::Null),
        ("CONSTANT_OR_NULL(1, NULL)", AdapterValue::Null),
        ("LIST_GATHER_EVERY([1, 2, 3, 4], 2, 1)", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(4)])),
        ("LIST_GATHER_EVERY([1, 2, 3, 4], 2, 2)", AdapterValue::List(vec![AdapterValue::Integer(3)])),
        ("LIST_VALUE(1, 2)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("ARRAY_VALUE(1, NULL, 2)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Null, AdapterValue::Integer(2)])),
        ("GENERATE_SERIES(1, 3)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("GENERATE_SERIES(1, 5, 2)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(3), AdapterValue::Integer(5)])),
        ("RANGE(1, 4)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("LENGTH_GRAPHEME('a🙂b')", AdapterValue::Integer(3)),
        ("LEFT_GRAPHEME('a🙂b', 2)", AdapterValue::String("a🙂".into())),
        ("RIGHT_GRAPHEME('a🙂b', 2)", AdapterValue::String("🙂b".into())),
        ("LEFT_GRAPHEME('a🙂b', -1)", AdapterValue::String("a🙂".into())),
        ("SIMILARITY_SCORE('abc', 'abd')", AdapterValue::Float(0.6666666666666667)),
        ("FUZZY_MATCH('abc', 'abc')", AdapterValue::Boolean(true)),
        ("FUZZY_MATCH('abc', 'abd')", AdapterValue::Boolean(false)),
        ("EDITDIST3('kitten', 'sitting')", AdapterValue::Integer(3)),
        ("JACCARD('abc', 'abd')", AdapterValue::Float(0.5)),
        ("HAMMING('abc', 'abd')", AdapterValue::Integer(1)),
        ("MISMATCHES('abc', 'abd')", AdapterValue::Integer(1)),
        ("DAMERAU_LEVENSHTEIN('kitten', 'sitting')", AdapterValue::Integer(3)),
        ("JARO_SIMILARITY('martha', 'marhta')", AdapterValue::Float(0.9444444444444445)),
        ("TYPEOF(1)", AdapterValue::String("INTEGER".into())),
        ("TYPEOF(1.5)", AdapterValue::String("DOUBLE".into())),
        ("TYPEOF('x')", AdapterValue::String("VARCHAR".into())),
        ("TYPEOF(TRUE)", AdapterValue::String("BOOLEAN".into())),
        ("TYPEOF(NULL)", AdapterValue::String("\"NULL\"".into())),
        ("TYPEOF(DATE '2024-01-01')", AdapterValue::String("DATE".into())),
        ("TYPEOF(TIMESTAMP '2024-01-01')", AdapterValue::String("TIMESTAMP".into())),
        ("TYPEOF([1, 2])", AdapterValue::String("INTEGER[]".into())),
        ("TYPEOF([])", AdapterValue::String("\"NULL\"[]".into())),
        ("PARSE_FILENAME('/a/b/c.txt')", AdapterValue::String("c.txt".into())),
        ("PARSE_DIRNAME('/a/b/c.txt')", AdapterValue::String("/".into())),
        ("PARSE_DIRPATH('/a/b/c.txt')", AdapterValue::String("/a/b".into())),
        ("PARSE_PATH('/a/b/c.txt')", AdapterValue::List(vec![AdapterValue::String("/".into()), AdapterValue::String("a".into()), AdapterValue::String("b".into()), AdapterValue::String("c.txt".into())])),
        ("TO_BASE(255, 16)", AdapterValue::String("FF".into())),
        ("TO_BASE(5, 2)", AdapterValue::String("101".into())),
        ("TO_BASE(35, 36)", AdapterValue::String("Z".into())),
        ("LIST_STD([1, 2, 3])", AdapterValue::Float(1.0)),
        ("LIST_STDDEV_SAMP([1, 2, 3])", AdapterValue::Float(1.0)),
        ("LIST_STDDEV_POP([1, 2, 3])", AdapterValue::Float(0.816496580927726)),
        ("LIST_VAR_POP([1, 2, 3])", AdapterValue::Float(0.6666666666666666)),
        ("LIST_VAR([1, 2, 3])", AdapterValue::Float(1.0)),
        ("LIST_STD([1])", AdapterValue::Null),
        ("LIST_MEAN(numlist)", AdapterValue::Float(2.0)),
        ("LIST_MIN(numlist)", AdapterValue::Integer(1)),
        ("LIST_MAX(numlist)", AdapterValue::Integer(3)),
        ("LIST_MIN(textlist)", AdapterValue::String("a".into())),
        ("LIST_MAX(textlist)", AdapterValue::String("b".into())),
        ("LIST_MEDIAN(numlist)", AdapterValue::Float(2.0)),
        ("LIST_FIRST(items)", AdapterValue::Null),
        ("LIST_LAST(items)", AdapterValue::String("x".into())),
        ("ARRAY_FIRST(numlist)", AdapterValue::Integer(3)),
        ("ARRAY_LAST(numlist)", AdapterValue::Integer(2)),
        ("LIST_JOIN(items, ':')", AdapterValue::Null),
        ("LIST_JOIN(items, ':', '?')", AdapterValue::String("?:x".into())),
        ("ARRAY_TO_STRING(numlist, '-')", AdapterValue::String("3-1-2".into())),
        ("LIST_ARG_MIN(numlist)", AdapterValue::Integer(2)),
        ("LIST_ARG_MAX(numlist)", AdapterValue::Integer(1)),
        ("LIST_NULL_COUNT(items)", AdapterValue::Integer(1)),
        ("LIST_INTERSECT(numlist, other)", AdapterValue::List(vec![])),
        ("LIST_INTERSECT(numlist, numlist)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(3)])),
        ("LIST_HAS_ANY(items, other)", AdapterValue::Boolean(false)),
        ("LIST_HAS_ALL(items, other)", AdapterValue::Boolean(false)),
        ("LIST_HAS_ANY(items, nulls)", AdapterValue::Boolean(false)),
        ("LIST_HAS_ALL(items, nulls)", AdapterValue::Boolean(true)),
        ("LIST_UNION(items, other)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into()), AdapterValue::String("y".into())])),
        ("LIST_UNIQUE(mixed_nums)", AdapterValue::Integer(2)),
        ("LIST_UNION(numlist, float_needles)", AdapterValue::List(vec![AdapterValue::Integer(3), AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("LIST_SYMMETRIC_DIFFERENCE(numlist, float_needles)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("LIST_SYMMETRIC_DIFFERENCE(items, other)", AdapterValue::List(vec![AdapterValue::String("x".into()), AdapterValue::String("y".into())])),
        ("LIST_SYMMETRIC_DIFFERENCE(items, items)", AdapterValue::List(vec![])),
        ("LIST_GRADE_UP(numlist)", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(3), AdapterValue::Integer(1)])),
        ("ARRAY_GRADE_UP(items)", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(1)])),
        ("LIST_GRADE_UP(numlist, 'DESC')", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(3), AdapterValue::Integer(2)])),
        ("LIST_GRADE_UP(items, 'ASC', 'NULLS FIRST')", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("LIST_APPEND([1], 2.0)", AdapterValue::List(vec![AdapterValue::Float(1.0), AdapterValue::Float(2.0)])),
        ("LIST_APPEND([1], '2')", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("LIST_APPEND([1.0], '2.5')", AdapterValue::List(vec![AdapterValue::Float(1.0), AdapterValue::Float(2.5)])),
        ("ARRAY_PREPEND('2', [1])", AdapterValue::List(vec![AdapterValue::Integer(2), AdapterValue::Integer(1)])),
        ("ARRAY_PREPEND(2.0, [1])", AdapterValue::List(vec![AdapterValue::Float(2.0), AdapterValue::Float(1.0)])),
        ("LIST_FILL_NULL([1, NULL], 2.0)", AdapterValue::List(vec![AdapterValue::Float(1.0), AdapterValue::Float(2.0)])),
        ("LIST_FILL_NULL([1, NULL], '2')", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("LIST_FILL_NULL([1.0, NULL], '2.5')", AdapterValue::List(vec![AdapterValue::Float(1.0), AdapterValue::Float(2.5)])),
        ("LIST_CONCAT([1], [2.0])", AdapterValue::List(vec![AdapterValue::Float(1.0), AdapterValue::Float(2.0)])),
        ("LIST_UNIQUE(items)", AdapterValue::Integer(1)),
        ("ARRAY_UNIQUE(items)", AdapterValue::Integer(1)),
        ("LIST_DISTINCT(items)", AdapterValue::List(vec![AdapterValue::String("x".into())])),
        ("ARRAY_DISTINCT(items)", AdapterValue::List(vec![AdapterValue::Null, AdapterValue::String("x".into())])),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_date_constructors_match_native_units() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("MAKE_DATE(2024, 3, 5)", AdapterValue::Date("2024-03-05".into())),
        ("MAKE_TIMESTAMP(1709596800123456)", AdapterValue::DateTime("2024-03-05 00:00:00.123456".into())),
        ("MAKE_TIMESTAMP_MS(1709596800123)", AdapterValue::DateTime("2024-03-05 00:00:00.123".into())),
        ("MAKE_TIMESTAMP_NS(1709596800123456789)", AdapterValue::DateTime("2024-03-05 00:00:00.123456789".into())),
        ("MAKE_TIMESTAMP(1709596800000000)", AdapterValue::DateTime("2024-03-05 00:00:00".into())),
        ("MAKE_DATE(NULL, 3, 5)", AdapterValue::Null),
        ("MAKE_TIMESTAMP(NULL)", AdapterValue::Null),
        ("MAKE_TIMESTAMP(2024, 3, 5, 10, 20, 30)", AdapterValue::DateTime("2024-03-05 10:20:30".into())),
        ("MAKE_TIMESTAMP(2024, 3, 5, 10, 20, 30.5)", AdapterValue::DateTime("2024-03-05 10:20:30.5".into())),
        ("TO_TIMESTAMP(1709596800.5)", AdapterValue::DateTime("2024-03-05 00:00:00.5".into())),
        ("FROM_UNIXTIME(0)", AdapterValue::DateTime("1970-01-01 00:00:00".into())),
        ("TO_DATE('2024-03-05')", AdapterValue::Date("2024-03-05".into())),
        ("TO_DATE(TIMESTAMP '2024-03-05 12:00:00')", AdapterValue::Date("2024-03-05".into())),
        ("TO_DATE(NULL)", AdapterValue::Null),
        ("TO_DATE('03/05/2024', 'MM/DD/YYYY')", AdapterValue::Date("2024-03-05".into())),
        ("TO_DATE('2024-03-05', '%Y-%m-%d')", AdapterValue::Date("2024-03-05".into())),
        ("TO_TIMESTAMP('2024-03-05 07:08:09', 'YYYY-MM-DD HH24:MI:SS')", AdapterValue::DateTime("2024-03-05 07:08:09".into())),
        ("TO_TIMESTAMP('2024-03-05', '%Y-%m-%d')", AdapterValue::DateTime("2024-03-05 00:00:00".into())),
        ("TO_DATETIME('2024-03-05 07:08:09', 'YYYY-MM-DD HH24:MI:SS')", AdapterValue::DateTime("2024-03-05 07:08:09".into())),
        ("STRPTIME('2024-03-05 07:08:09', '%Y-%m-%d %H:%M:%S')", AdapterValue::DateTime("2024-03-05 07:08:09".into())),
        ("STRPTIME('2024-03-05', '%Y-%m-%d')", AdapterValue::DateTime("2024-03-05 00:00:00".into())),
        ("STRPTIME('07:08:09', '%H:%M:%S')", AdapterValue::DateTime("1900-01-01 07:08:09".into())),
        ("STRPTIME('2024-10', '%Y-%W')", AdapterValue::DateTime("2024-03-04 00:00:00".into())),
        ("STRPTIME('2024-10', '%G-%V')", AdapterValue::DateTime("2024-03-04 00:00:00".into())),
        ("STRPTIME('03-05', '%m-%d')", AdapterValue::DateTime("1900-03-05 00:00:00".into())),
        ("STRPTIME('07', '%M')", AdapterValue::DateTime("1900-01-01 00:07:00".into())),
        ("STRPTIME('09', '%S')", AdapterValue::DateTime("1900-01-01 00:00:09".into())),
        ("STRPTIME('07 PM', '%I %p')", AdapterValue::DateTime("1900-01-01 19:00:00".into())),
        ("STRPTIME('123456', '%f')", AdapterValue::DateTime("1900-01-01 00:00:00.123456".into())),
        ("STRPTIME('2024-03-05', '%x')", AdapterValue::DateTime("2024-03-05 00:00:00".into())),
        ("STRPTIME('2024-03-05 07:08:09', '%c')", AdapterValue::DateTime("2024-03-05 07:08:09".into())),
        ("STRPTIME('123000000', '%n')", AdapterValue::DateTime("1900-01-01 00:00:00.123".into())),
        ("TRY_STRPTIME('bad', '%Y-%m-%d')", AdapterValue::Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_trunc_shares_round_precision_rules_and_truncates_toward_zero() {
    use seaglass_sql::{adapters::{AdapterValue::{Float, Integer, Null}, ValidationAdapter}, ExpressionError};
    let data = row(&[("amount", Float(-2.78)), ("missing", Null)]);
    for (expression, expected) in [
        ("TRUNC(2.78)", Float(2.0)),
        ("TRUNC(amount)", Float(-2.0)),
        ("TRUNCATE(amount, 1)", Float(-2.7)),
        ("TRUNC(1.23456, 3)", Float(1.234)),
        ("TRUNC(-7, 2)", Integer(-7)),
        ("TRUNC(1e300, 2)", Float(1e300)),
        ("TRUNC(missing)", Null),
        ("ROUND(amount, 1)", Float(-2.8)),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("TRUNC(amount) = -2", &data));
    let adapter = ValidationAdapter::new();
    // A negative precision truncates to tens, hundreds, ...; beyond -18 is refused.
    assert_eq!(evaluate_expression("TRUNC(27.9, -1)", &data), Float(20.0));
    for expression in ["TRUNC(2.7, 16)", "TRUNC(2.7, -19)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::EvaluationError(_))), "{expression}");
    }
    for expression in ["TRUNC(2.7, 1.5)", "TRUNC(2.5, NULL)", "ROUND(2.5, NULL)", "TRUNC('2.7')", "TRUNC(TRUE)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    for expression in ["TRUNC()", "TRUNCATE(1, 2, 3)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
}

#[test]
fn scalar_pad_trim_and_translate_match_native_results() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Null}, ValidationAdapter}, ExpressionError};
    let text = |value: &str| AdapterValue::String(value.into());
    let data = row(&[("word", text("héllo")), ("missing", Null)]);
    for (expression, expected) in [
        ("LPAD('ab', 5)", text("   ab")),
        ("RPAD('ab', 5, 'x')", text("abxxx")),
        ("LPAD(word, 3, '*')", text("hél")),
        ("LPAD('ab', 4, '😊')", text("😊😊ab")),
        ("RPAD('', 2, 'é')", text("éé")),
        ("LPAD('é', 6, '😊ab')", text("😊ab😊aé")),
        ("RPAD('é', 6, '😊ab')", text("é😊ab😊a")),
        ("LPAD('😊é中', 2, 'ab😊')", text("😊é")),
        ("RPAD('😊é中', 2, 'ab😊')", text("😊é")),
        ("RPAD('😊é中', 2, '')", text("😊é")),
        ("LPAD('ab', 0)", text("")),
        ("LPAD('ab', -1)", text("")),
        ("RPAD('ab', -5, 'x')", text("")),
        ("LPAD('ab', 2, '')", text("ab")),
        ("LPAD('ab', 5, NULL)", Null),
        ("LPAD('ab', 4, NULL)", Null),
        ("RPAD('ab', 5, NULL)", Null),
        ("LPAD('ab', '4')", text("  ab")),
        ("LPAD('ab', 3.9)", text(" ab")),
        ("LPAD(missing, 3)", Null),
        ("RPAD('ab', missing)", Null),
        ("BTRIM('xxaxx', 'x')", text("a")),
        ("BTRIM('  a  ')", text("a")),
        ("BTRIM('abcab', 'ab')", text("c")),
        ("BTRIM('xx', 'x')", text("")),
        ("BTRIM('a', missing)", Null),
        ("BTRIM('', missing)", Null),
        ("TRANSLATE('abc', 'ab', 'x')", text("xc")),
        ("TRANSLATE('aab', 'aa', 'xy')", text("xxb")),
        ("TRANSLATE('abc', 'aabc', 'xyzw')", text("xzw")),
        ("TRANSLATE('abc', 'aabc', 'xyz')", text("xz")),
        ("TRANSLATE('é😊', '😊', '!')", text("é!")),
        ("TRANSLATE(missing, 'a', 'b')", Null),
        ("TRANSLATE('é😊 abc', '', 'unused')", text("é😊 abc")),
        ("TRANSLATE('é😊', '', missing)", Null),
        ("TRANSLATE(missing, '', 'unused')", Null),
        ("TRANSLATE('', 'abc😊', 'xyz')", text("")),
        ("TRANSLATE('', 'abc', missing)", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("LPAD(BTRIM('  7 '), 3, '0') = '007'", &data));
    let adapter = ValidationAdapter::new();
    assert_eq!(evaluate_expression("LPAD('ab', 5, 'xy')", &data), text("xyxab"));
    for expression in ["LPAD('ab', 3, '')", "LPAD('ab', 4294967296)"] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
    for expression in ["LPAD(12, 4)", "BTRIM(5, 'x')", "BTRIM('', 1)", "TRANSLATE(1, 'a', 'b')", "TRANSLATE('abc', '', 1)", "TRANSLATE(1, '', 'x')", "TRANSLATE('', 'abc', 1)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    for expression in ["LPAD('a')", "BTRIM()", "TRANSLATE('a', 'b')"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
}

#[test]
fn trim_sets_preserve_unicode_and_embedded_nul_boundaries() {
    use seaglass_sql::adapters::AdapterValue;
    for (input, set, expected) in [
        ("  é😊  ", "", "  é😊  "),
        ("  é😊  ", " ", "é😊"),
        ("😊😊é😊", "😊", "é"),
        ("\0aé😊a\0", "a\0", "é😊"),
        ("a😊middle😊a", "a😊", "middle"),
        ("\u{2003}middle\u{2003}", " \t", "\u{2003}middle\u{2003}"),
        ("abba", "ab", ""),
        ("", "ab", ""),
    ] {
        let data = row(&[
            ("input", AdapterValue::String(input.into())),
            ("trim_set", AdapterValue::String(set.into())),
        ]);
        assert_eq!(evaluate_expression("BTRIM(input, trim_set)", &data), AdapterValue::String(expected.into()), "input={input:?}, set={set:?}");
    }
}

#[test]
fn translate_large_mapping_preserves_duplicates_deletions_and_unicode() {
    use seaglass_sql::adapters::AdapterValue;
    for count in [63_u32, 64, 65] {
        let sources: String = (0x100..0x100 + count).filter_map(char::from_u32).collect();
        let first = sources.chars().next().unwrap();
        let last = sources.chars().last().unwrap();
        let data = row(&[
            ("input", AdapterValue::String(format!("{first}{last}😊{first}"))),
            ("sources", AdapterValue::String(format!("{sources}{first}"))),
            ("targets", AdapterValue::String("x".repeat(count as usize - 1))),
        ]);
        assert_eq!(evaluate_expression("TRANSLATE(input, sources, targets)", &data), AdapterValue::String("x😊x".into()));
        let targets: String = (0x400..0x400 + count + 1).filter_map(char::from_u32).collect();
        let data = row(&[
            ("input", AdapterValue::String(format!("{last}{first}😊"))),
            ("sources", AdapterValue::String(format!("{sources}{first}"))),
            ("targets", AdapterValue::String(targets.clone())),
        ]);
        let expected = format!("{}{}😊", targets.chars().nth(count as usize - 1).unwrap(), targets.chars().next().unwrap());
        assert_eq!(evaluate_expression("TRANSLATE(input, sources, targets)", &data), AdapterValue::String(expected));
    }
}

#[test]
fn scalar_text_utilities_match_native_results() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Integer, Null}, ValidationAdapter}, ExpressionError};
    let text = |value: &str| AdapterValue::String(value.into());
    let data = row(&[("word", text("héllo")), ("missing", Null)]);
    for (expression, expected) in [
        ("INSTR(word, 'l')", Integer(3)),
        ("LOCATE('l', word)", Integer(3)),
        ("LOCATE('', 'abc')", Integer(1)),
        ("OCTET_LENGTH('é😊')", Integer(6)),
        ("ASCII('é')", Integer(233)),
        ("ASCII('')", Integer(0)),
        ("CHR(128522)", text("😊")),
        ("CHR('65')", text("A")),
        ("CHR(65.7)", text("A")),
        ("CHR(-1)", Null),
        ("CHR(55296)", Null),
        ("CHR(55295)", text("\u{d7ff}")),
        ("CHR(57343)", Null),
        ("CHR(57344)", text("\u{e000}")),
        ("CHR(1114111)", text("\u{10ffff}")),
        ("CHR(1114112)", Null),
        ("CHR(TRUE)", text("\u{1}")),
        ("CHR(FALSE)", text("\0")),
        ("CHR(missing)", Null),
        ("SPACE(TRUE)", text(" ")),
        ("SPACE(FALSE)", text("")),
        ("SPACE(missing)", Null),
        ("LPAD('é😊', TRUE, '*')", text("é")),
        ("RPAD('é😊', FALSE, '*')", text("")),
        ("REPEAT('é', 2)", text("éé")),
        ("REPEAT('', 9223372036854775807)", text("")),
        ("REPEAT(missing, 2)", Null),
        ("SPACE(2.9)", text("  ")),
        ("SPACE(-2)", Null),
        ("CONCAT_WS('-', 'a', missing, 1, TRUE)", text("a-1-true")),
        ("CONCAT_WS('-')", text("")),
        ("CONCAT_WS('|', '', missing, '', 'é🙂', '')", text("||é🙂|")),
        ("CONCAT_WS('|', missing, missing)", text("")),
        ("CONCAT_WS(missing, 'a')", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("OCTET_LENGTH(word) = 6 AND CONCAT_WS('/', word, 'x') = 'héllo/x'", &data));
    let adapter = ValidationAdapter::new();
    assert_eq!(evaluate_expression("REPEAT('a', -1)", &data), text(""));
    assert_eq!(evaluate_expression("REPEAT([1, 2], -1)", &data), AdapterValue::List(Vec::new()));
    assert_eq!(evaluate_expression("REPEAT([], 9223372036854775807)", &data), AdapterValue::List(Vec::new()));
    assert!(matches!(adapter.evaluate_expression("REPEAT('ab', 4294967296)", &data), Err(ExpressionError::EvaluationError(_))));
    assert!(matches!(adapter.evaluate_expression("REPEAT([1], 9223372036854775807)", &data), Err(ExpressionError::EvaluationError(_))));
    for expression in ["OCTET_LENGTH(12)", "ASCII(5)", "REPEAT(1, 2)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    for expression in ["INSTR('a')", "CHR()", "REPEAT('a')", "CONCAT_WS()"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
}

#[test]
fn repeat_once_preserves_nested_values_and_validation() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let nested = AdapterValue::List(vec![
        AdapterValue::String("é😊".into()),
        AdapterValue::Null,
        AdapterValue::List(vec![AdapterValue::Integer(7), AdapterValue::Null]),
    ]);
    let data = row(&[("nested", nested.clone())]);
    let adapter = ValidationAdapter::new();
    for name in ["REPEAT", "REPLICATE"] {
        assert_eq!(evaluate_expression(&format!("{name}(nested, 1)"), &data), nested);
        assert_eq!(evaluate_expression(&format!("{name}(nested, 0)"), &data), AdapterValue::List(Vec::new()));
        for count in [2, 3] {
            let mut expected = Vec::new();
            for _ in 0..count {
                expected.push(AdapterValue::String("é😊".into()));
                expected.push(AdapterValue::Null);
                expected.push(AdapterValue::List(vec![AdapterValue::Integer(7), AdapterValue::Null]));
            }
            assert_eq!(evaluate_expression(&format!("{name}(nested, {count})"), &data), AdapterValue::List(expected));
        }
        assert_eq!(evaluate_expression(&format!("{name}('é😊', 1)"), &data), AdapterValue::String("é😊".into()));
        assert_eq!(evaluate_expression(&format!("{name}(NULL, 1)"), &data), AdapterValue::Null);
        assert_eq!(evaluate_expression(&format!("{name}(nested, NULL)"), &data), AdapterValue::Null);
        assert!(matches!(adapter.evaluate_expression(&format!("{name}(7, 1)"), &data), Err(ExpressionError::TypeMismatch(_))));
    }
}

#[test]
fn reverse_preserves_unicode_scalar_and_nul_semantics() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    for (input, expected) in [("é😊中", "中😊é"), ("a\u{301}b", "b\u{301}a"), ("a\0😊", "😊\0a"), ("", ""), ("😊", "😊"), ("é", "é")] {
        let data = row(&[("input", AdapterValue::String(input.into()))]);
        assert_eq!(evaluate_expression("REVERSE(input)", &data), AdapterValue::String(expected.into()));
    }
    let data = row(&[]);
    assert_eq!(evaluate_expression("REVERSE(NULL)", &data), AdapterValue::Null);
    assert!(matches!(ValidationAdapter::new().evaluate_expression("REVERSE(7)", &data), Err(ExpressionError::TypeMismatch(_))));
}

#[test]
fn named_boolean_list_reductions_validate_after_decisive_values() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    for (name, decisive) in [("bool_and", false), ("bool_or", true)] {
        let data = row(&[("items", AdapterValue::List(vec![
            AdapterValue::Boolean(decisive),
            AdapterValue::Null,
            AdapterValue::String("invalid".into()),
        ]))]);
        assert!(matches!(adapter.evaluate_expression(&format!("LIST_AGGREGATE(items, '{name}')"), &data), Err(ExpressionError::TypeMismatch(_))), "{name}");
    }
}

#[test]
fn scalar_unary_math_functions_match_native_coercions() {
    use seaglass_sql::{adapters::{AdapterValue::{Float, Null}, ValidationAdapter}, ExpressionError};
    let data = row(&[("missing", Null)]);
    for (expression, expected) in [
        ("LN(1)", Float(0.0)),
        ("LOG10(100)", Float(2.0)),
        ("LOG2(' 8 ')", Float(3.0)),
        ("CBRT(-27)", Float(-3.0)),
        ("DEGREES(TRUE)", Float(1.0_f64.to_degrees())),
        ("EXP(100)", Float(std::f64::consts::E.powf(100.0))),
        ("LN(DATE '1970-01-11')", Float(10.0_f64.ln())),
        ("SIN(0)", Float(0.0)),
        ("LN('x')", Null),
        ("ATAN(missing)", Null),
        ("LN(0)", Float(f64::NEG_INFINITY)),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    for expression in ["LN(-1)", "ASIN(2)"] {
        assert!(matches!(evaluate_expression(expression, &data), Float(value) if value.is_nan()), "{expression}");
    }
    assert!(validate_row("LOG10(1000) = 3 AND EXP(0) = 1", &data));
    let adapter = ValidationAdapter::new();
    for (expression, expected) in [("SQRT(TIMESTAMP '1970-01-01 00:00:01')", 1000.0), ("CBRT(DATE '1970-01-28')", 3.0), ("DEGREES(TIMESTAMP '1970-01-01 00:00:00.000001')", 1.0_f64.to_degrees())] {
        assert_eq!(evaluate_expression(expression, &data), Float(expected), "{expression}");
    }
    for (expression, expected) in [("SIGN(DATE '1969-12-31')", -1), ("SIGN(DATE '1970-01-01')", 0), ("SIGN(TIMESTAMP '1970-01-01 00:00:01')", 1), ("SIGN(TIMESTAMP '1969-12-31 23:59:59.5')", -1)] {
        assert_eq!(evaluate_expression(expression, &data), seaglass_sql::adapters::AdapterValue::Integer(expected), "{expression}");
    }
    for expression in ["EXP(' 4 ')", "EXP(TRUE)", "EXP(DATE '2024-01-01')", "EXP(TIMESTAMP '2024-01-01 00:00:00')"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    for expression in ["LN()", "COS(1, 2)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
}

#[test]
fn scalar_nvl_if_and_string_predicates_match_native_results() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Boolean, Float, Integer, Null}, ValidationAdapter}, ExpressionError};
    let data = row(&[("name", AdapterValue::String("héllo😊".into())), ("active", Boolean(true)), ("missing", Null)]);
    for (expression, expected) in [
        ("NVL(missing, 3)", Integer(3)),
        ("IFNULL(2, 3)", Integer(2)),
        ("NVL(missing, NULL)", Null),
        ("NVL(1, 2.5)", Float(1.0)),
        ("IF(active, 1, 2)", Integer(1)),
        ("IIF(FALSE, 1, 2)", Integer(2)),
        ("IF(missing, 1, 2)", Integer(2)),
        ("IF(TRUE, 1, 2.5)", Float(1.0)),
        ("IF(TRUE, NULL, 2)", Null),
        ("IF(0, 1, 2)", Integer(2)),
        ("IF(0.5, 1, 2)", Integer(1)),
        ("STARTS_WITH(name, 'hé')", Boolean(true)),
        ("ENDS_WITH(name, '😊')", Boolean(true)),
        ("CONTAINS(name, 'LL')", Boolean(false)),
        ("CONTAINS(name, '')", Boolean(true)),
        ("CONTAINS(missing, 'a')", Null),
        ("STARTS_WITH(name, missing)", Null),
        ("STARTS_WITH('12', 1)", Boolean(true)),
        ("CONTAINS('true', TRUE)", Boolean(true)),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("IF(active, STARTS_WITH(name, 'h'), FALSE) AND NVL(missing, 1) = 1", &data));
    let adapter = ValidationAdapter::new();
    for expression in ["IF('x', 1, 2)", "STARTS_WITH(12, '1')"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    for expression in ["NVL(1)", "IFNULL(1, 2, 3)", "IF(TRUE, 1)", "CONTAINS('a')"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
}

#[test]
fn scalar_strpos_split_part_and_initcap_match_native_text_results() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Integer, Null}, ValidationAdapter}, ExpressionError};
    let text = |value: &str| AdapterValue::String(value.into());
    let data = row(&[("path", text("é😊x😊y")), ("missing", Null), ("invalid_index", AdapterValue::Float(f64::NAN)), ("large_index", AdapterValue::Unsigned(u64::MAX))]);
    for (expression, expected) in [
        ("STRPOS(path, 'x')", Integer(3)),
        ("STRPOS('abc', 'z')", Integer(0)),
        ("STRPOS('abc', '')", Integer(1)),
        ("STRPOS(missing, 'a')", Null),
        ("SPLIT_PART(path, '😊', 3)", text("y")),
        ("SPLIT_PART('a,,c', ',', 2)", text("")),
        ("SPLIT_PART('a,b,c', ',', '2')", text("b")),
        ("SPLIT_PART('a,b,c', ',', 2.9)", text("b")),
        ("SPLIT_PART('a,b,c', ',', -2.9)", text("b")),
        ("SPLIT_PART('a,b,c', ',', TRUE)", text("a")),
        ("SPLIT_PART('a,b,c', ',', FALSE)", Null),
        ("SPLIT_PART('a,b,c', ',', invalid_index)", Null),
        ("SPLIT_PART('a,b,c', ',', large_index)", Null),
        ("SPLIT_PART('a,b,c', ',', DATE '1970-01-03')", text("b")),
        ("SPLIT_PART('a,b,c', ',', DATE '1969-12-30')", text("b")),
        ("SPLIT_PART('a,b,c', ',', TIMESTAMP '1970-01-01 00:00:00.000002')", text("b")),
        ("SPLIT_PART('a,b,c', ',', TIME '00:00:00.000000002')", text("b")),
        ("SPLIT_PART('a,b,c', ',', DATE '1970-01-01')", Null),
        ("SPLIT_PART('a,b,c', ',', 4)", Null),
        ("SPLIT_PART('a,b,c', ',', 0)", Null),
        ("SPLIT_PART('a,b,c', ',', -1)", text("c")),
        ("SPLIT_PART('a,b,c', ',', -2)", text("b")),
        ("SPLIT_PART('a,b,c', ',', -4)", Null),
        ("SPLIT_PART('aaa', 'aa', -1)", text("a")),
        ("SPLIT_PART('aaa', 'aa', -2)", text("")),
        ("SPLIT_PART('aaa', 'aa', -3)", Null),
        ("SPLIT_PART('é,,🙂,', ',', -1)", text("")),
        ("SPLIT_PART('a,b', ',', -9223372036854775808)", Null),
        ("SPLIT_PART('a,b', ',', missing)", Null),
        ("SPLIT_PART('é😊中😊', '😊', -1)", text("")),
        ("SPLIT_PART('é😊中😊', '😊', -2)", text("中")),
        ("SPLIT_PART('é😊中😊', '😊', -3)", text("é")),
        ("SPLIT_PART('é😊中😊', '😊', -4)", Null),
        ("SPLIT_PART('ababa', 'aba', -1)", text("ba")),
        ("SPLIT_PART('ababa', 'aba', -2)", text("")),
        ("INITCAP('hELLO wORLD')", text("Hello World")),
        ("INITCAP('o''neil-smith x2y 3rd a_b')", text("O'Neil-Smith X2y 3rd A_B")),
        ("INITCAP('élan ÿes')", text("Élan Ÿes")),
        ("INITCAP('aİ BÉ😊cD')", text("Ai\u{307} Bé😊Cd")),
        ("INITCAP('٣ABC-éFG')", text("٣abc-Éfg")),
        ("INITCAP(missing)", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("STRPOS(path, 'y') = 5 AND SPLIT_PART(path, '😊', 1) = 'é'", &data));
    let adapter = ValidationAdapter::new();
    assert_eq!(adapter.evaluate_expression("SPLIT_PART('abc', '', 1)", &data), Ok(text("a")));
    for (expression, expected) in [
        ("SPLIT_PART('é😊中', '', 2)", text("😊")),
        ("SPLIT_PART('é😊中', '', -2)", text("😊")),
        ("SPLIT_PART('é😊中', '', 0)", text("")),
        ("SPLIT_PART('é😊中', '', 4)", text("")),
        ("SPLIT_PART('é😊中', '', -4)", text("")),
        ("SPLIT_PART('é😊中', '', -9223372036854775808)", text("")),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data), Ok(expected), "{expression}");
    }
    for expression in ["STRPOS(123, '2')", "INITCAP(1)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    for expression in ["STRPOS('a')", "SPLIT_PART('a', ',')", "INITCAP('a', 'b')"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
}

#[test]
fn scalar_left_right_and_reverse_match_native_text_results() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Null}, ValidationAdapter}, ExpressionError};
    let text = |value: &str| AdapterValue::String(value.into());
    let data = row(&[("name", text("héllo😊")), ("count", AdapterValue::Integer(2)), ("missing_name", Null)]);
    for (expression, expected) in [
        ("LEFT(name, count)", text("hé")),
        ("RIGHT(name, count)", text("o😊")),
        ("LEFT(name, 0)", text("")),
        ("LEFT(name, 99)", text("héllo😊")),
        ("LEFT(name, 9223372036854775807)", text("héllo😊")),
        ("RIGHT('', 3)", text("")),
        ("LEFT(name, 2.7)", text("hé")),
        ("LEFT(name, ' 2 ')", text("hé")),
        ("LEFT(missing_name, 2)", Null),
        ("RIGHT(name, NULL)", Null),
        ("REVERSE('é😊a')", text("a😊é")),
        ("REVERSE('')", text("")),
        ("REVERSE(missing_name)", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("LEFT(name, 1) = 'h' AND REVERSE(RIGHT(name, 2)) = '😊o'", &data));
    let adapter = ValidationAdapter::new();
    for (expression, expected) in [
        ("LEFT(name, -2)", text("héll")),
        ("RIGHT(name, -9223372036854775808)", text("")),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).ok(), Some(expected), "{expression}");
    }
    for expression in ["LEFT(123, 2)", "LEFT(name, 'x')", "REVERSE(12)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    for expression in ["LEFT(name)", "RIGHT(name, 1, 2)", "REVERSE()", "REVERSE(name, name)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
}

#[test]
fn scalar_mod_and_sign_match_native_results() {
    use seaglass_sql::{adapters::{AdapterValue::{Float, Integer, Null}, ValidationAdapter}, ExpressionError};
    let data = row(&[("value", Integer(-7)), ("missing_value", Null)]);
    for (expression, expected) in [
        ("MOD(value, 3)", Integer(2)),
        ("MOD(7, -3)", Integer(-2)),
        ("MOD(-7.5, 3)", Float(1.5)),
        ("MOD(missing_value, 3)", Null),
        ("MOD(-9223372036854775808, -1)", Integer(0)),
        ("SIGN(value)", Integer(-1)),
        ("SIGN(0)", Integer(0)),
        ("SIGN(-0.0)", Integer(0)),
        ("SIGN(3.5)", Integer(1)),
        ("SIGN(' -4 ')", Integer(-1)),
        ("SIGN('x')", Null),
        ("SIGN(TRUE)", Integer(1)),
        ("SIGN(missing_value)", Null),
        ("SIGN(CAST('NaN' AS DOUBLE))", Integer(1)),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("MOD(value, 2) = 1 AND SIGN(value) = -1", &data));
    let adapter = ValidationAdapter::new();
    assert!(matches!(adapter.evaluate_expression("MOD(7, 0)", &data), Err(ExpressionError::EvaluationError(_))));
    assert!(matches!(adapter.evaluate_expression("MOD('a', 3)", &data), Err(ExpressionError::TypeMismatch(_))));
    for expression in ["MOD(1)", "MOD(1, 2, 3)", "SIGN()", "SIGN(1, 2)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
}

#[test]
fn scalar_boolean_arithmetic_follows_native_casts() {
    use seaglass_sql::{adapters::{AdapterValue::{Boolean, Float, Integer}, ValidationAdapter}, ExpressionError};
    let data = row(&[("flag", Boolean(true)), ("count", Integer(7)), ("ratio", Float(2.5))]);
    for (expression, expected) in [
        ("count + flag", Integer(8)), ("flag - count", Integer(-6)), ("count * flag", Integer(7)),
        ("flag / -7", Integer(-1)), ("flag % -7", Integer(-6)), ("TRUE + TRUE", Integer(2)),
        // Native casts Boolean beside float columns for every operator.
        ("flag + ratio", Float(3.5)), ("ratio - flag", Float(1.5)), ("flag * ratio", Float(2.5)),
        ("flag / ratio", Float(0.4)), ("ratio % flag", Float(0.5)),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    let adapter = ValidationAdapter::new();
    for expression in ["flag - TRUE", "flag * TRUE", "flag / TRUE", "flag % TRUE"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "native rejects {expression}");
    }
}

#[test]
fn scalar_boolean_ordering_matches_native_casts() {
    let data = row(&[("flag", seaglass_sql::adapters::AdapterValue::Boolean(true))]);
    for (expression, expected) in [
        ("FALSE < TRUE", true), ("flag > FALSE", true), ("flag <= TRUE", true),
        ("flag < 2.5", true), ("flag >= 1", true), ("FALSE < -0.0", false), ("FALSE <= -0.0", true),
        ("flag < CAST('NaN' AS DOUBLE)", true),
        ("flag = 'true'", true), ("flag < 'é'", true), ("flag > 'a'", true), ("FALSE > ''", true), ("'B' < flag", true),
    ] {
        assert_eq!(evaluate_expression(expression, &data), seaglass_sql::adapters::AdapterValue::Boolean(expected), "{expression}");
    }
    assert!(validate_row("flag BETWEEN FALSE AND TRUE", &data));
}

#[test]
fn scalar_number_text_equality_fails_instead_of_silently_answering_false() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Boolean, Integer, Null}, ValidationAdapter}, ExpressionError};
    let data = row(&[("id", Integer(1)), ("code", AdapterValue::String("1".into())), ("flag", Boolean(true))]);
    let adapter = ValidationAdapter::new();
    // A numeric text literal reads as the number (`id = '1'`, below); a text column or
    // non-numeric text beside a number stays a mismatch.
    for expression in ["id = code", "code <> 1.5", "NULLIF(id, 'a')", "id IN ('a')", "id NOT IN ('a', 2)", "id IS DISTINCT FROM code", "CASE id WHEN 'a' THEN 1 ELSE 2 END"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
        assert!(adapter.validate_row(expression, &data).is_err(), "rule must not silently fail: {expression}");
    }
    for (expression, expected) in [("flag = 1", Boolean(true)), ("FALSE = 0.0", Boolean(true)), ("flag = 2", Boolean(false)), ("NULLIF(flag, 1)", Null), ("flag IN (1, 2)", Boolean(true)), ("id = 1.0", Boolean(true)), ("code = '1'", Boolean(true)), ("id = '1'", Boolean(true)), ("id IN (' 1 ')", Boolean(true))] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
}

#[test]
fn scalar_concat_converts_primitives_and_still_evaluates_every_argument() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let data = row(&[("count", AdapterValue::Integer(7)), ("flag", AdapterValue::Boolean(true)), ("ratio", AdapterValue::Float(2.5)), ("day", AdapterValue::Date("2024-01-01".into())), ("nil", AdapterValue::Null)]);
    for (expression, expected) in [
        ("CONCAT(count, 'x')", AdapterValue::String("7x".into())),
        ("CONCAT(flag, day, ratio, -0.0)", AdapterValue::String("true2024-01-012.5-0.0".into())),
        ("CONCAT(TIMESTAMP '2024-01-01 00:00:00', 1)", AdapterValue::String("2024-01-01 00:00:00.0000001".into())),
        ("CONCAT(count, nil, flag)", AdapterValue::String("7true".into())),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    let adapter = ValidationAdapter::new();
    // A NULL argument no longer short-circuits evaluation of later arguments.
    assert!(matches!(adapter.evaluate_expression("CONCAT(nil, missing)", &data), Err(ExpressionError::ColumnNotFound(_))));
    assert!(adapter.evaluate_expression("CONCAT(nil, 1 / 0)", &data).is_err());
}

#[test]
fn scalar_greatest_and_least_reject_text_mixed_with_other_types_like_native() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let data = row(&[("flag", AdapterValue::Boolean(true)), ("name", AdapterValue::String("x".into())), ("missing", AdapterValue::Null)]);
    let adapter = ValidationAdapter::new();
    for expression in ["GREATEST(flag, name)", "LEAST(name, flag)", "GREATEST(name, 1)", "LEAST(2.5, name, missing)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
    assert_eq!(evaluate_expression("GREATEST(name, missing, 'a')", &data), AdapterValue::String("x".into()));
}

#[test]
fn scalar_greatest_and_least_let_later_arguments_win_ties_like_native() {
    for (expression, expected_bits) in [
        ("GREATEST(-0.0, 0.0)", 0.0_f64.to_bits()),
        ("GREATEST(0.0, -0.0)", (-0.0_f64).to_bits()),
        ("LEAST(0, -0.0)", (-0.0_f64).to_bits()),
        ("LEAST(-0.0, 0)", 0.0_f64.to_bits()),
        ("LEAST(1, -0.0, 0.0)", 0.0_f64.to_bits()),
    ] {
        match evaluate_expression(expression, &row(&[])) {
            seaglass_sql::adapters::AdapterValue::Float(value) => assert_eq!(value.to_bits(), expected_bits, "{expression}"),
            other => panic!("{expression}: expected Float, got {other:?}"),
        }
    }
    assert!(matches!(evaluate_expression("GREATEST(1.0, CAST('NaN' AS DOUBLE))", &row(&[])), seaglass_sql::adapters::AdapterValue::Float(value) if value.is_nan()));
    assert_eq!(evaluate_expression("LEAST(CAST('NaN' AS DOUBLE), 1.0)", &row(&[])), seaglass_sql::adapters::AdapterValue::Float(1.0));
}

#[test]
fn scalar_nullif_greatest_and_least_follow_native_null_and_promotion_rules() {
    use seaglass_sql::{adapters::{AdapterValue::{self, Float, Integer, Null}, ValidationAdapter}, ExpressionError};
    let data = row(&[("score", Integer(7)), ("missing_score", Null), ("name", AdapterValue::String("b".into()))]);
    for (expression, expected) in [
        ("NULLIF(score, 7)", Null),
        ("NULLIF(score, 8)", Integer(7)),
        ("NULLIF(score, 7.0)", Null),
        ("NULLIF(missing_score, 7)", Null),
        ("NULLIF(score, missing_score)", Integer(7)),
        ("NULLIF(name, 'b')", Null),
        ("GREATEST(1, score, 3)", Integer(7)),
        ("LEAST(score, missing_score, 2)", Integer(2)),
        ("GREATEST(missing_score, NULL)", Null),
        ("GREATEST(1, 2.5)", Float(2.5)),
        ("LEAST(1, 2.5)", Float(1.0)),
        ("GREATEST(name, 'a', 'c')", AdapterValue::String("c".into())),
        ("LEAST(DATE '2024-01-02', DATE '2023-05-06')", AdapterValue::Date("2023-05-06".into())),
    ] {
        assert_eq!(evaluate_expression(expression, &data), expected, "{expression}");
    }
    assert!(validate_row("NULLIF(score, 0) IS NOT NULL AND GREATEST(score, 5) = 7", &data));
    let adapter = ValidationAdapter::new();
    assert!(matches!(adapter.evaluate_expression("GREATEST(1, 'a')", &data), Err(ExpressionError::TypeMismatch(_))));
    for expression in ["GREATEST(3)", "LEAST(3)", "NULLIF(1)", "NULLIF(1, 2, 3)"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::InvalidArgumentCount { .. })), "{expression}");
    }
    assert!(matches!(adapter.evaluate_expression("GREATEST(score, missing)", &data), Err(ExpressionError::ColumnNotFound(_))));
}

#[test]
fn scalar_logical_operators_reject_invalid_peers_even_with_absorbing_booleans() {
    use seaglass_sql::{adapters::{AdapterValue,ValidationAdapter},ExpressionError};
    let adapter = ValidationAdapter::new();
    for invalid in [AdapterValue::Integer(0),AdapterValue::Float(1.0),AdapterValue::String("true".into()),AdapterValue::Date("2024-01-02".into()),AdapterValue::DateTime("2024-01-02 03:04:05".into()),AdapterValue::List(vec![AdapterValue::Boolean(true)])] {
        let data = row(&[("invalid",invalid)]);
        for operator in ["AND","OR"] {
            for valid in ["TRUE","FALSE","NULL"] {
                for expression in [format!("{valid} {operator} invalid"),format!("invalid {operator} {valid}")] {
                    assert!(matches!(adapter.evaluate_expression(&expression,&data),Err(ExpressionError::TypeMismatch(_))),"{expression}: {data:?}");
                    assert!(adapter.validate_row(&expression,&data).is_err(),"{expression}");
                }
            }
        }
    }
    let empty = row(&[]);
    for expression in ["FALSE AND missing","missing AND FALSE","TRUE OR missing","missing OR TRUE"] {
        assert!(matches!(adapter.evaluate_expression(expression,&empty),Err(ExpressionError::ColumnNotFound(_))),"{expression}");
    }
}

#[test]
fn scalar_logical_operators_preserve_complete_boolean_null_truth_tables() {
    use seaglass_sql::adapters::AdapterValue::{Boolean,Null};
    let empty = row(&[]);
    for (left,right,and,or) in [
        ("TRUE","TRUE",Boolean(true),Boolean(true)),
        ("TRUE","FALSE",Boolean(false),Boolean(true)),
        ("TRUE","NULL",Null,Boolean(true)),
        ("FALSE","TRUE",Boolean(false),Boolean(true)),
        ("FALSE","FALSE",Boolean(false),Boolean(false)),
        ("FALSE","NULL",Boolean(false),Null),
        ("NULL","TRUE",Null,Boolean(true)),
        ("NULL","FALSE",Boolean(false),Null),
        ("NULL","NULL",Null,Null),
    ] {
        for (operator,expected) in [("AND",and),("OR",or)] {
            let expression = format!("{left} {operator} {right}");
            assert_eq!(evaluate_expression(&expression,&empty),expected,"{expression}");
        }
    }
}

// --- NULL checks ---

#[test]
fn validate_is_null() {
    let data = row(&[("val", seaglass_sql::adapters::AdapterValue::Null)]);
    assert!(validate_row("val IS NULL", &data));
}

#[test]
fn validate_is_not_null() {
    let data = row(&[("val", seaglass_sql::adapters::AdapterValue::Integer(5))]);
    assert!(validate_row("val IS NOT NULL", &data));
}

#[test]
fn scalar_truth_predicates_preserve_boolean_and_null_truth_tables() {
    use seaglass_sql::adapters::AdapterValue::{Boolean, Null};
    let predicates = ["IS TRUE", "IS NOT TRUE", "IS FALSE", "IS NOT FALSE", "IS UNKNOWN", "IS NOT UNKNOWN"];
    for (value, expected) in [
        (Boolean(true), [true, false, false, true, false, true]),
        (Boolean(false), [false, true, true, false, false, true]),
        (Null, [false, true, false, true, true, false]),
    ] {
        let data = row(&[("value", value)]);
        for (predicate, expected) in predicates.into_iter().zip(expected) {
            let expression = format!("value {predicate}");
            assert_eq!(evaluate_expression(&expression, &data), Boolean(expected), "{expression}: {data:?}");
        }
    }
    let empty = row(&[]);
    assert!(validate_row("(NULL IS NOT TRUE) AND (FALSE IS NOT UNKNOWN)", &empty));
    assert_eq!(evaluate_expression("CASE WHEN NULL IS UNKNOWN THEN 'missing' ELSE 'present' END", &empty), seaglass_sql::adapters::AdapterValue::String("missing".into()));
}

#[test]
fn scalar_truth_predicates_use_native_numeric_and_text_coercions() {
    use seaglass_sql::adapters::AdapterValue::{Boolean, Float, Integer, String as Text};
    for (value, is_true, is_false) in [
        (Integer(1), true, false), (Integer(0), false, true),
        (Integer(2), false, false), (Integer(-1), false, false),
        (Float(1.0), true, false), (Float(-0.0), false, true),
        (Float(1e-17), false, false), (Float(1.0 + f64::EPSILON), false, false),
        (Float(f64::NAN), false, false), (Float(f64::INFINITY), false, false),
        (Text("true".into()), true, false), (Text("false".into()), false, true),
        (Text("TRUE".into()), false, false), (Text(" false ".into()), false, false),
        (Text("1".into()), false, false), (Text("other".into()), false, false),
    ] {
        let data = row(&[("value", value)]);
        for (predicate, expected) in [
            ("IS TRUE", is_true), ("IS NOT TRUE", !is_true),
            ("IS FALSE", is_false), ("IS NOT FALSE", !is_false),
            ("IS UNKNOWN", false), ("IS NOT UNKNOWN", true),
        ] {
            let expression = format!("value {predicate}");
            assert_eq!(evaluate_expression(&expression, &data), Boolean(expected), "{expression}: {data:?}");
        }
    }
}

#[test]
fn scalar_truth_predicates_preserve_operand_and_type_errors() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    let empty = row(&[]);
    for predicate in ["IS TRUE", "IS NOT TRUE", "IS FALSE", "IS NOT FALSE", "IS UNKNOWN", "IS NOT UNKNOWN"] {
        assert!(matches!(adapter.evaluate_expression(&format!("missing {predicate}"), &empty), Err(ExpressionError::ColumnNotFound(_))));
        assert!(matches!(adapter.evaluate_expression(&format!("(1 / 0) {predicate}"), &empty), Err(ExpressionError::EvaluationError(_))));
    }
    for value in [AdapterValue::Date("1970-01-01".into()), AdapterValue::DateTime("1970-01-01 00:00:00".into()), AdapterValue::List(vec![AdapterValue::Null])] {
        let data = row(&[("value", value)]);
        for predicate in ["IS TRUE", "IS NOT TRUE", "IS FALSE", "IS NOT FALSE"] {
            assert!(matches!(adapter.evaluate_expression(&format!("value {predicate}"), &data), Err(ExpressionError::TypeMismatch(_))));
        }
        assert_eq!(evaluate_expression("value IS UNKNOWN", &data), AdapterValue::Boolean(false));
        assert_eq!(evaluate_expression("value IS NOT UNKNOWN", &data), AdapterValue::Boolean(true));
    }
}

#[test]
fn scalar_truth_predicates_enforce_the_depth_boundary() {
    use seaglass_sql::{adapters::{AdapterValue, validation_adapter::ValidationEvaluator}, ExpressionError};
    type Ast = sqlparser::ast::Expr;
    type Constructor = fn(Box<Ast>) -> Ast;
    let limit = seaglass_sql::MAX_VALIDATION_EXPRESSION_DEPTH;
    let constructors: [(Constructor, bool); 6] = [
        (Ast::IsTrue, true), (Ast::IsNotTrue, limit % 2 == 0),
        (Ast::IsFalse, limit % 2 == 0), (Ast::IsNotFalse, true),
        (Ast::IsUnknown, false), (Ast::IsNotUnknown, true),
    ];
    let empty = row(&[]);
    for (construct, expected) in constructors {
        for nesting in [limit, limit.saturating_add(1)] {
            let mut expression = Ast::Value(sqlparser::ast::Value::Boolean(true));
            for _ in 0..nesting { expression = construct(Box::new(expression)); }
            let result = ValidationEvaluator::evaluate(&expression, &empty);
            if nesting == limit {
                assert_eq!(must_ok(result, "truth predicate at depth boundary"), AdapterValue::Boolean(expected));
            } else {
                assert!(matches!(result, Err(ExpressionError::RecursionDepthExceeded(_))));
            }
        }
    }
}

#[test]
fn scalar_distinct_predicates_handle_nulls_without_nullable_results() {
    use seaglass_sql::adapters::AdapterValue;
    let empty = row(&[]);
    assert_eq!(evaluate_expression("NULL IS DISTINCT FROM NULL", &empty), AdapterValue::Boolean(false));
    assert_eq!(evaluate_expression("NULL IS NOT DISTINCT FROM NULL", &empty), AdapterValue::Boolean(true));
    for value in [
        AdapterValue::Boolean(true), AdapterValue::Integer(42), AdapterValue::Float(f64::NAN),
        AdapterValue::String("x".into()), AdapterValue::Date("2024-01-02".into()),
        AdapterValue::DateTime("2024-01-02 00:00:00".into()),
    ] {
        let data = row(&[("value", value)]);
        for (expression, expected) in [
            ("value IS DISTINCT FROM NULL", true), ("NULL IS DISTINCT FROM value", true),
            ("value IS NOT DISTINCT FROM NULL", false), ("NULL IS NOT DISTINCT FROM value", false),
        ] {
            assert_eq!(evaluate_expression(expression, &data), AdapterValue::Boolean(expected), "{expression}: {data:?}");
        }
    }
}

#[test]
fn scalar_distinct_predicates_reuse_numeric_and_temporal_equality() {
    use seaglass_sql::adapters::AdapterValue::{Boolean, Date, DateTime, Float, Integer, String as Text};
    for (left, right, distinct) in [
        (Boolean(true), Boolean(false), true), (Integer(1), Float(1.0), false),
        (Float(0.0), Float(1e-17), true), (Float(f64::INFINITY), Float(f64::INFINITY), false),
        (Float(f64::NAN), Float(f64::from_bits(0xfff8_0000_0000_1234)), false),
        (Text("same".into()), Text("same".into()), false),
        (Text("left".into()), Text("right".into()), true),
        (Date("2024-01-02".into()), DateTime("2024-01-02 00:00:00".into()), false),
        (Date("2024-01-02".into()), DateTime("2024-01-02 00:00:01".into()), true),
    ] {
        let data = row(&[("lhs", left), ("rhs", right)]);
        assert_eq!(evaluate_expression("lhs IS DISTINCT FROM rhs", &data), Boolean(distinct), "{data:?}");
        assert_eq!(evaluate_expression("lhs IS NOT DISTINCT FROM rhs", &data), Boolean(!distinct), "{data:?}");
    }
    let data = row(&[]);
    assert!(validate_row("NULL IS NOT DISTINCT FROM NULL", &data));
    assert_eq!(evaluate_expression("CASE WHEN NULL IS DISTINCT FROM 1 THEN 'different' ELSE 'same' END", &data), Text("different".into()));
}

#[test]
fn scalar_distinct_predicates_preserve_operand_errors() {
    use seaglass_sql::{adapters::ValidationAdapter, ExpressionError};
    let adapter = ValidationAdapter::new();
    let empty = row(&[]);
    for operator in ["IS DISTINCT FROM", "IS NOT DISTINCT FROM"] {
        for expression in [format!("NULL {operator} missing"), format!("missing {operator} NULL")] {
            assert!(matches!(adapter.evaluate_expression(&expression, &empty), Err(ExpressionError::ColumnNotFound(_))), "{expression}");
        }
        for expression in [format!("NULL {operator} (1 / 0)"), format!("(1 / 0) {operator} NULL")] {
            assert!(matches!(adapter.evaluate_expression(&expression, &empty), Err(ExpressionError::EvaluationError(_))), "{expression}");
        }
    }
}

#[test]
fn scalar_distinct_predicates_enforce_the_depth_boundary() {
    use seaglass_sql::{adapters::{AdapterValue, validation_adapter::ValidationEvaluator}, ExpressionError};
    type Ast = sqlparser::ast::Expr;
    type Constructor = fn(Box<Ast>, Box<Ast>) -> Ast;
    let constructors: [(Constructor, bool); 2] = [(Ast::IsDistinctFrom, true), (Ast::IsNotDistinctFrom, false)];
    let limit = seaglass_sql::MAX_VALIDATION_EXPRESSION_DEPTH;
    let empty = row(&[]);
    for (construct, expected) in constructors {
        for nesting in [limit, limit.saturating_add(1)] {
            let mut expression = Ast::Value(sqlparser::ast::Value::Number("1".into(), false));
            for _ in 0..nesting {
                expression = construct(Box::new(expression), Box::new(Ast::Value(sqlparser::ast::Value::Null)));
            }
            let result = ValidationEvaluator::evaluate(&expression, &empty);
            if nesting == limit {
                assert_eq!(must_ok(result, "null-safe predicate at depth boundary"), AdapterValue::Boolean(expected));
            } else {
                assert!(matches!(result, Err(ExpressionError::RecursionDepthExceeded(_))));
            }
        }
    }
}

// --- IN list ---

#[test]
fn validate_in_list() {
    let data = row(&[(
        "dept",
        seaglass_sql::adapters::AdapterValue::String("Eng".into()),
    )]);
    assert!(validate_row("dept IN ('Eng', 'Sales')", &data));
    assert!(!validate_row("dept IN ('HR', 'Finance')", &data));
}

#[test]
fn scalar_membership_does_not_hide_later_operand_errors() {
    use seaglass_sql::{adapters::ValidationAdapter, ExpressionError};
    let adapter = ValidationAdapter::new();
    let empty = row(&[]);
    for operator in ["IN", "NOT IN"] {
        for expression in [format!("1 {operator} (1, missing)"), format!("NULL {operator} (missing)"), format!("1 {operator} (NULL, 1, missing)")] {
            assert!(matches!(adapter.evaluate_expression(&expression, &empty), Err(ExpressionError::ColumnNotFound(_))), "{expression}");
        }
        for expression in [format!("1 {operator} (1, 1 / 0)"), format!("NULL {operator} (1 / 0)")] {
            assert!(matches!(adapter.evaluate_expression(&expression, &empty), Err(ExpressionError::EvaluationError(_))), "{expression}");
        }
        for expression in [format!("1 {operator} (1, NO_SUCH_FUNCTION())"), format!("NULL {operator} (NO_SUCH_FUNCTION())"), format!("1 {operator} (1, CAST('bad' AS DATE))")] {
            assert!(adapter.evaluate_expression(&expression, &empty).is_err(), "{expression}");
        }
        let expression = format!("DATE '2024-01-02' {operator} (DATE '2024-01-02', DATE 'invalid')");
        assert!(matches!(adapter.evaluate_expression(&expression, &empty), Err(ExpressionError::TypeMismatch(_))), "{expression}");
    }
}

#[test]
fn scalar_membership_preserves_match_precedence_and_three_valued_logic() {
    use seaglass_sql::adapters::AdapterValue::{Boolean, Null};
    let empty = row(&[]);
    for (expression, expected) in [
        ("1 IN (1, 2)", Boolean(true)), ("1 NOT IN (1, 2)", Boolean(false)),
        ("1 IN (1, NULL, 2)", Boolean(true)), ("1 NOT IN (1, NULL, 2)", Boolean(false)),
        ("1 IN (NULL, 1, 2)", Boolean(true)), ("1 NOT IN (NULL, 1, 2)", Boolean(false)),
        ("1 IN (2, NULL, 3)", Null), ("1 NOT IN (2, NULL, 3)", Null),
        ("1 IN (2, 3)", Boolean(false)), ("1 NOT IN (2, 3)", Boolean(true)),
        ("NULL IN (1, 2)", Null), ("NULL NOT IN (1, 2)", Null),
        ("NULL IN (NULL)", Null), ("NULL NOT IN (NULL)", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &empty), expected, "{expression}");
    }
}

#[test]
fn scalar_empty_membership_lists_are_boolean_even_for_null_inputs() {
    use seaglass_sql::adapters::{AdapterValue, validation_adapter::ValidationEvaluator};
    let empty = row(&[]);
    for negated in [false, true] {
        let expression = sqlparser::ast::Expr::InList {
            expr: Box::new(sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null)),
            list: Vec::new(), negated,
        };
        assert_eq!(must_ok(ValidationEvaluator::evaluate(&expression, &empty), "empty membership list"), AdapterValue::Boolean(negated));
    }
}

#[test]
fn scalar_membership_cannot_skip_deep_list_operands() {
    use seaglass_sql::{adapters::validation_adapter::ValidationEvaluator, ExpressionError};
    type Ast = sqlparser::ast::Expr;
    let empty = row(&[]);
    for null_input in [false, true] {
        for negated in [false, true] {
            let one = Ast::Value(sqlparser::ast::Value::Number("1".into(), false));
            let mut deep = one.clone();
            for _ in 0..seaglass_sql::MAX_VALIDATION_EXPRESSION_DEPTH { deep = Ast::Nested(Box::new(deep)); }
            let input = if null_input { Ast::Value(sqlparser::ast::Value::Null) } else { one.clone() };
            let expression = Ast::InList { expr: Box::new(input), list: vec![one, deep], negated };
            assert!(matches!(ValidationEvaluator::evaluate(&expression, &empty), Err(ExpressionError::RecursionDepthExceeded(_))));
        }
    }
}

// --- BETWEEN ---

#[test]
fn validate_between() {
    let data = row(&[("age", seaglass_sql::adapters::AdapterValue::Integer(25))]);
    assert!(validate_row("age BETWEEN 18 AND 65", &data));
    assert!(!validate_row("age BETWEEN 30 AND 40", &data));
}

#[test]
fn scalar_between_does_not_hide_upper_comparison_errors() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    let data = row(&[
        ("date_value", AdapterValue::Date("2024-01-01".into())),
        ("timestamp_value", AdapterValue::DateTime("2024-01-01 00:00:00".into())),
    ]);
    for input in ["date_value", "timestamp_value"] {
        for operator in ["BETWEEN", "NOT BETWEEN"] {
            for upper in ["1", "TRUE", "DATE 'invalid'"] {
                let expression = format!("{input} {operator} DATE '2024-02-01' AND {upper}");
                assert!(matches!(adapter.evaluate_expression(&expression, &data), Err(ExpressionError::TypeMismatch(_))), "{expression}");
            }
        }
    }
}

#[test]
fn scalar_between_preserves_false_and_unknown_results() {
    use seaglass_sql::adapters::AdapterValue::{Boolean, Null};
    let empty = row(&[]);
    for (expression, expected) in [
        ("5 BETWEEN 10 AND NULL", Boolean(false)), ("5 NOT BETWEEN 10 AND NULL", Boolean(true)),
        ("5 BETWEEN NULL AND 0", Boolean(false)), ("5 NOT BETWEEN NULL AND 0", Boolean(true)),
        ("5 BETWEEN NULL AND 10", Null), ("5 NOT BETWEEN NULL AND 10", Null),
        ("5 BETWEEN 0 AND 10", Boolean(true)), ("5 NOT BETWEEN 0 AND 10", Boolean(false)),
        ("NULL BETWEEN 0 AND 10", Null), ("NULL NOT BETWEEN 0 AND 10", Null),
        ("5 BETWEEN NULL AND NULL", Null), ("5 NOT BETWEEN NULL AND NULL", Null),
    ] {
        assert_eq!(evaluate_expression(expression, &empty), expected, "{expression}");
    }
}

#[test]
fn negating_unknown_preserves_sql_null() {
    let data = row(&[]);
    assert_eq!(evaluate_expression("NOT NULL", &data), seaglass_sql::adapters::AdapterValue::Null);
    assert!(!validate_row("NOT NULL", &data));
}

// --- CASE expression ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn validate_case_expression() {
    let data = row(&[("score", seaglass_sql::adapters::AdapterValue::Integer(85))]);
    let result = evaluate_expression(
        "CASE WHEN score > 90 THEN 'A' WHEN score > 80 THEN 'B' ELSE 'C' END",
        &data,
    );
    assert_eq!(
        result,
        seaglass_sql::adapters::AdapterValue::String("B".into())
    );
}

// --- Arithmetic ---

#[test]
fn unary_numeric_nulls_propagate_without_accepting_nonnumeric_operands() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let empty = row(&[]);
    for expression in ["+NULL", "-NULL", "+CAST(NULL AS BIGINT)", "-CAST(NULL AS FLOAT)"] {
        assert_eq!(evaluate_expression(expression, &empty), AdapterValue::Null, "{expression}");
    }
    for value in [
        AdapterValue::Boolean(true), AdapterValue::String("7".into()),
        AdapterValue::Date("2024-01-01".into()),
        AdapterValue::DateTime("2024-01-01 12:00:00".into()),
        AdapterValue::List(vec![AdapterValue::Integer(7)]),
    ] {
        let data = row(&[("value", value)]);
        for expression in ["+value", "-value"] {
            let error = must_err(ValidationAdapter::new().evaluate_expression(expression, &data), "nonnumeric unary operand");
            assert!(matches!(error, seaglass_sql::ExpressionError::TypeMismatch(_)), "{expression}: {error}");
        }
    }
}

#[test]
fn scalar_negative_integer_literals_keep_precision_and_checked_negation() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let empty = row(&[]);
    for expression in ["-9223372036854775808", "-(9223372036854775808)", "-(+(9223372036854775808))"] {
        assert_eq!(evaluate_expression(expression, &empty), AdapterValue::Integer(i64::MIN), "{expression}");
        assert_eq!(evaluate_expression(&format!("{expression} + 1"), &empty), AdapterValue::Integer(i64::MIN + 1), "{expression}");
    }
    for expression in ["ABS(-9223372036854775808)", "-(-9223372036854775808)", "-(+(-9223372036854775808))", "-(-(-9223372036854775808))", "-9223372036854775808 - 1", "-9223372036854775808 * -1"] {
        let error = must_err(ValidationAdapter::new().evaluate_expression(expression, &empty), "signed minimum overflow");
        assert!(matches!(error, seaglass_sql::ExpressionError::EvaluationError(_)), "{expression}: {error}");
    }
    for (expression, expected) in [("-1.5", -1.5), ("-(+1.5)", -1.5), ("-(-1.5)", 1.5), ("-1e3", -1000.0)] {
        assert_eq!(evaluate_expression(expression, &empty), AdapterValue::Float(expected), "{expression}");
    }
}

#[test]
fn exact_negative_literal_parsing_preserves_the_scalar_depth_boundary() {
    use seaglass_sql::adapters::{AdapterValue, validation_adapter::ValidationEvaluator};
    let empty = row(&[]);
    let limit = seaglass_sql::MAX_VALIDATION_EXPRESSION_DEPTH;
    for nesting in [limit.saturating_sub(1), limit] {
        let mut operand = sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number("9223372036854775808".to_string(), false));
        for _ in 0..nesting {
            operand = sqlparser::ast::Expr::Nested(Box::new(operand));
        }
        let expression = sqlparser::ast::Expr::UnaryOp { op: sqlparser::ast::UnaryOperator::Minus, expr: Box::new(operand) };
        let result = ValidationEvaluator::evaluate(&expression, &empty);
        if nesting < limit {
            assert_eq!(must_ok(result, "negative literal at depth boundary"), AdapterValue::Integer(i64::MIN));
        } else {
            assert!(matches!(result, Err(seaglass_sql::ExpressionError::RecursionDepthExceeded(depth)) if depth == limit));
        }
    }
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn evaluate_arithmetic() {
    let data = row(&[
        ("a", seaglass_sql::adapters::AdapterValue::Integer(10)),
        ("b", seaglass_sql::adapters::AdapterValue::Integer(3)),
    ]);

    assert_eq!(
        evaluate_expression("a + b", &data),
        seaglass_sql::adapters::AdapterValue::Integer(13)
    );
    assert_eq!(
        evaluate_expression("a - b", &data),
        seaglass_sql::adapters::AdapterValue::Integer(7)
    );
    assert_eq!(
        evaluate_expression("a * b", &data),
        seaglass_sql::adapters::AdapterValue::Integer(30)
    );
}

#[test]
fn binary_arithmetic_propagates_numeric_nulls() {
    use seaglass_sql::adapters::AdapterValue;
    let data = row(&[("nil", AdapterValue::Null)]);
    for operator in ["+", "-", "*", "/", "%"] {
        for expression in [
            format!("nil {operator} nil"), format!("nil {operator} 7"), format!("7 {operator} nil"),
            format!("nil {operator} 7.5"), format!("7.5 {operator} nil"),
        ] {
            assert_eq!(evaluate_expression(&expression, &data), AdapterValue::Null, "{expression}");
        }
    }
    for expression in ["NULL / 0", "NULL / 0.0", "NULL % 0", "NULL % 0.0", "0 / NULL", "0 % NULL"] {
        assert_eq!(evaluate_expression(expression, &data), AdapterValue::Null, "{expression}");
    }
    assert_eq!(evaluate_expression("COALESCE(nil + 7, 42)", &data), AdapterValue::Integer(42));
}

#[test]
fn arithmetic_nulls_do_not_hide_operand_or_evaluation_errors() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = row(&[("nil", AdapterValue::Null)]);
    for operator in ["+", "-", "*", "/", "%"] {
        for invalid in ["'x'", "TRUE", "DATE '2024-01-02'", "TIMESTAMP '2024-01-02 03:04:05'", "missing", "1 / 0", "9223372036854775807 + 1"] {
            // Native `+` treats text/Boolean as concatenation, where a NULL peer yields NULL.
            if operator == "+" && matches!(invalid, "'x'" | "TRUE") {
                continue;
            }
            for expression in [format!("nil {operator} ({invalid})"), format!("({invalid}) {operator} nil")] {
                assert!(adapter.evaluate_expression(&expression, &data).is_err(), "{expression}");
            }
        }
    }
    for expression in ["nil + 'x'", "'x' + nil", "nil + TRUE", "TRUE + nil"] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect("native NULL concatenation"), AdapterValue::Null, "{expression}");
    }
    for expression in ["1 / 0", "1 % 0", "1.0 / 0.0", "1.0 % 0.0", "9223372036854775807 + 1"] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn evaluate_mixed_int_float() {
    let data = row(&[
        ("x", seaglass_sql::adapters::AdapterValue::Integer(10)),
        ("y", seaglass_sql::adapters::AdapterValue::Float(2.5)),
    ]);
    let result = evaluate_expression("x + y", &data);
    assert_eq!(result, seaglass_sql::adapters::AdapterValue::Float(12.5));
}

// --- String concat ---

#[test]
fn evaluate_string_concat() {
    let data = row(&[
        (
            "first",
            seaglass_sql::adapters::AdapterValue::String("John".into()),
        ),
        (
            "last",
            seaglass_sql::adapters::AdapterValue::String("Doe".into()),
        ),
    ]);
    let result = evaluate_expression("first || last", &data);
    assert_eq!(
        result,
        seaglass_sql::adapters::AdapterValue::String("JohnDoe".into())
    );
}

#[test]
fn evaluate_nullable_string_concat() {
    use seaglass_sql::adapters::AdapterValue as Value;
    for (first, last, expected) in [
        (Value::String("é".into()), Value::String("界".into()), Value::String("é界".into())),
        (Value::String(String::new()), Value::String("界".into()), Value::String("界".into())),
        (Value::Null, Value::String("x".into()), Value::Null),
        (Value::String("x".into()), Value::Null, Value::Null),
        (Value::Null, Value::Null, Value::Null),
    ] {
        let data = row(&[("first", first), ("last", last)]);
        assert_eq!(evaluate_expression("first || last", &data), expected);
    }
    let data = row(&[("first", Value::Null), ("last", Value::String("x".into()))]);
    assert_eq!(evaluate_expression("COALESCE(first || last, 'missing')", &data), Value::String("missing".into()));
}

#[test]
fn concat_converts_primitives_like_native_and_keeps_missing_column_errors() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = row(&[("quantity", AdapterValue::Integer(42)), ("active", AdapterValue::Boolean(true)), ("ratio", AdapterValue::Float(2.5))]);
    for (expression, expected) in [
        ("quantity || 'x'", AdapterValue::String("42x".into())),
        ("'x' || active", AdapterValue::String("xtrue".into())),
        ("ratio || DATE '2024-01-01'", AdapterValue::String("2.52024-01-01".into())),
        ("TIMESTAMP '2024-01-01 00:00:00' || quantity", AdapterValue::String("2024-01-01 00:00:00.00000042".into())),
        ("quantity || NULL", AdapterValue::Null),
        ("NULL || active", AdapterValue::Null),
        ("'3' + active", AdapterValue::String("3true".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect("native concatenation"), expected, "{expression}");
    }
    for expression in ["missing || NULL", "NULL || missing", "missing || 'x'", "'x' || missing"] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn all_null_ordering_comparisons_return_null() {
    let data = row(&[]);
    for expression in ["NULL < NULL", "NULL <= NULL", "NULL > NULL", "NULL >= NULL"] {
        assert_eq!(evaluate_expression(expression, &data), seaglass_sql::adapters::AdapterValue::Null, "{expression}");
    }
}

// --- Scalar functions ---

#[test]
fn case_unifies_string_branches_like_the_engine() {
    let data = row(&[("i", seaglass_sql::adapters::AdapterValue::Integer(1))]);
    assert_eq!(
        evaluate_expression("CASE WHEN i = 1 THEN i ELSE 'a' END", &data),
        seaglass_sql::adapters::AdapterValue::String("1".to_string())
    );
}

#[test]
fn regex_replace_and_extract_in_rules_match_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let texts = ["x=1, y=22", "no digits", "", "AbC=7"];
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("s" => texts).expect("frame")).expect("register");
    let adapter = ValidationAdapter::new();
    for expression in [
        "REGEXP_REPLACE(s, '(\\w)=(\\d+)', '\\2=\\1', 'g')",
        "REGEXP_REPLACE(s, '(\\w)=(\\d+)', '${2}=${1}')",
        "REGEXP_REPLACE(s, 'abc', '<\\&>', 'gi')",
        "REGEXP_EXTRACT(s, '(\\d+)', 1)",
        "REGEXP_EXTRACT(s, '[a-z]+')",
    ] {
        let native = engine.execute_sql(&format!("SELECT {expression} AS v FROM t")).expect(expression);
        let native: Vec<Option<String>> = native.column("v").expect("v").str().expect("text").iter().map(|value| value.map(String::from)).collect();
        let rules: Vec<Option<String>> = texts
            .iter()
            .map(|text| {
                let row = std::collections::HashMap::from([("s".to_string(), AdapterValue::String((*text).to_string()))]);
                match adapter.evaluate_expression(expression, &row).expect(expression) {
                    AdapterValue::String(value) => Some(value),
                    AdapterValue::Null => None,
                    other => panic!("{expression}: {other:?}"),
                }
            })
            .collect();
        assert_eq!(rules, native, "{expression}");
    }
}

#[test]
fn regexp_substr_rules_reject_capture_group_arguments() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    assert_eq!(
        adapter.evaluate_expression("REGEXP_SUBSTR('abc123', '[0-9]+')", &row).expect("whole match"),
        AdapterValue::String("123".to_string())
    );
    for expression in [
        "REGEXP_SUBSTR('abc123', '([0-9]+)', 1)",
        "REGEXP_SUBSTR(NULL, '([0-9]+)', 0)",
        "REGEXP_SUBSTR('abc123')",
    ] {
        assert!(adapter.evaluate_expression(expression, &row).is_err(), "{expression}");
    }
}

#[test]
fn regex_extract_rules_require_literal_capture_groups() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::from([("g".to_string(), AdapterValue::Integer(1))]);
    for function in ["REGEXP_EXTRACT", "REGEX_EXTRACT"] {
        for group in ["1", "+1"] {
            let expression = format!("{function}('abc123', '([0-9]+)', {group})");
            assert_eq!(adapter.evaluate_expression(&expression, &row).expect("literal group"), AdapterValue::String("123".to_string()));
        }
        for group in ["g", "1 + 0", "(1)", "-1", "NULL", "1.5"] {
            let expression = format!("{function}('abc123', '([0-9]+)', {group})");
            assert!(adapter.evaluate_expression(&expression, &row).is_err(), "{expression}");
        }
    }
}

#[test]
fn regex_count_and_extract_all_rules_reject_nontext_sources() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &polars::df!("s" => ["abc"]).expect("frame")).expect("register");
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    for function in ["REGEXP_COUNT", "REGEX_COUNT", "REGEXP_EXTRACT_ALL", "REGEX_EXTRACT_ALL"] {
        for source in ["42", "2.5", "TRUE"] {
            let expression = format!("{function}({source}, '[0-9]+')");
            assert!(adapter.evaluate_expression(&expression, &row).is_err(), "{expression}");
            assert!(engine.execute_sql(&format!("SELECT {expression} FROM t")).is_err(), "native: {expression}");
        }
        let expression = format!("{function}(NULL, '[0-9]+')");
        assert_eq!(adapter.evaluate_expression(&expression, &row).expect("NULL source"), AdapterValue::Null);
    }
    assert_eq!(adapter.evaluate_expression("REGEXP_COUNT('a1b22', '[0-9]+')", &row).expect("count"), AdapterValue::Integer(2));
    assert_eq!(adapter.evaluate_expression("REGEXP_EXTRACT_ALL('a1b22', '[0-9]+')", &row).expect("matches"), AdapterValue::List(vec![AdapterValue::String("1".to_string()), AdapterValue::String("22".to_string())]));
}

#[test]
fn regex_split_rules_reject_nontext_sources() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &polars::df!("s" => ["abc"]).expect("frame")).expect("register");
    for (function, extra) in [
        ("REGEXP_SPLIT", ""), ("REGEX_SPLIT", ""),
        ("STR_SPLIT_REGEX", ""), ("REGEXP_SPLIT_TO_ARRAY", ""),
        ("REGEXP_SPLIT_PART", ", 1"), ("REGEX_SPLIT_PART", ", 1"),
    ] {
        for source in ["42", "2.5", "TRUE"] {
            let expression = format!("{function}({source}, ','{extra})");
            assert!(adapter.evaluate_expression(&expression, &row).is_err(), "{expression}");
            assert!(engine.execute_sql(&format!("SELECT {expression} FROM t")).is_err(), "native: {expression}");
        }
        let expression = format!("{function}(NULL, ','{extra})");
        assert_eq!(adapter.evaluate_expression(&expression, &row).expect("NULL source"), AdapterValue::Null);
        let expression = format!("{function}('a,b', ','{extra})");
        let expected = if extra.is_empty() {
            AdapterValue::List(vec![AdapterValue::String("a".to_string()), AdapterValue::String("b".to_string())])
        } else {
            AdapterValue::String("a".to_string())
        };
        assert_eq!(adapter.evaluate_expression(&expression, &row).expect("text source"), expected);
    }
}

#[test]
fn regex_replace_rules_require_literal_flags() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::from([("flags".to_string(), AdapterValue::String("gi".to_string()))]);
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &polars::df!("flags" => ["gi"]).expect("frame")).expect("register");
    for function in ["REGEXP_REPLACE", "REGEX_REPLACE"] {
        for flags in ["flags", "CONCAT('g', 'i')", "NULL", "42"] {
            let expression = format!("{function}('Aa', 'a', 'x', {flags})");
            assert!(adapter.evaluate_expression(&expression, &row).is_err(), "{expression}");
            assert!(engine.execute_sql(&format!("SELECT {expression} FROM t")).is_err(), "native: {expression}");
        }
        for (flags, expected) in [("g", "Ax"), ("gi", "xx"), ("gic", "Ax"), ("gci", "xx")] {
            let expression = format!("{function}('Aa', 'a', 'x', '{flags}')");
            assert_eq!(adapter.evaluate_expression(&expression, &row).expect("literal flags"), AdapterValue::String(expected.to_string()));
        }
    }
}

#[test]
fn null_regex_sources_do_not_hide_invalid_pattern_types() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &polars::df!("s" => ["abc"]).expect("frame")).expect("register");
    for (function, extra) in [
        ("REGEXP_COUNT", ""), ("REGEX_COUNT", ""),
        ("REGEXP_EXTRACT_ALL", ""), ("REGEX_EXTRACT_ALL", ""),
        ("REGEXP_SPLIT", ""), ("REGEX_SPLIT", ""),
        ("STR_SPLIT_REGEX", ""), ("REGEXP_SPLIT_TO_ARRAY", ""),
        ("REGEXP_SPLIT_PART", ", 1"), ("REGEX_SPLIT_PART", ", 1"),
    ] {
        for pattern in ["42", "2.5", "TRUE"] {
            let expression = format!("{function}(NULL, {pattern}{extra})");
            assert!(adapter.evaluate_expression(&expression, &row).is_err(), "{expression}");
            assert!(engine.execute_sql(&format!("SELECT {expression} FROM t")).is_err(), "native: {expression}");
        }
        for pattern in ["NULL", "'[0-9]'"] {
            let expression = format!("{function}(NULL, {pattern}{extra})");
            assert_eq!(adapter.evaluate_expression(&expression, &row).expect("nullable pattern"), AdapterValue::Null);
        }
    }
}

#[test]
fn scalar_functions_in_rules_match_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let s: [Option<&str>; 5] = [Some("Hello World"), Some("12"), Some(""), None, Some("ünïcode o")];
    let n: [Option<i64>; 5] = [Some(12), Some(-8), Some(0), None, Some(255)];
    let x: [Option<f64>; 5] = [Some(2.5), Some(-1.25), Some(0.0), None, Some(f64::NAN)];
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("s" => s, "n" => n, "x" => x).expect("frame")).expect("register");
    let adapter = ValidationAdapter::new();
    for expression in [
        "POSITION('o' IN s)",
        "TRY_CAST(s AS INTEGER)",
        "NVL2(n, 'y', 'n')",
        "GCD(n, 18)",
        "LCM(n, 18)",
        "BIT_COUNT(n)",
        "ATAN2(x, 1)",
        "FMOD(x, -0.7)",
        "NEXTAFTER(x, 0)",
        "PI()",
        "ISNAN(x)",
        "MD5(s)",
        "SHA1(s)",
        "SHA256(s)",
        "MD5(n)",
        "MD5(x)",
        "TO_BASE64(s)",
        "FROM_BASE64(TO_BASE64(s))",
        "URL_ENCODE(s)",
        "URL_DECODE(URL_ENCODE(s))",
        "SOUNDEX(s)",
        "SOUNDEX(n)",
        "STRIP_ACCENTS(s)",
        "NFC_NORMALIZE(s)",
        "FORMAT_BYTES(n * 300)",
        "FACTORIAL(ABS(n) % 21)",
        "WIDTH_BUCKET(n, -2, 3, 5)",
        "WIDTH_BUCKET(n, 300, 0, 4)",
        "JARO_WINKLER_SIMILARITY(s, 'Hello')",
        "FORMAT('{} / {:>6.2f} / {:+,d} / {:#x}', s, x, n, n)",
        "FORMAT('{1}-{0}-{:*^9}', s, x)",
        "FORMAT('[{:<5}] {:e}', n, x)",
        "FORMAT('no fields')",
        "PRINTF('%d|%5s|%-6.2f|%x|%%', n, s, x, n)",
        "PRINTF('%e %d', x, n)",
        "PRINTF('%i:%X', n, n)",
        "PRINTF('100%%')",
    ] {
        let sql = format!("CAST({expression} AS VARCHAR)");
        let native = engine.execute_sql(&format!("SELECT {sql} AS v FROM t")).expect(expression);
        let native: Vec<Option<String>> = native.column("v").expect("v").str().expect("text").iter().map(|value| value.map(String::from)).collect();
        let rules: Vec<Option<String>> = (0..5)
            .map(|index| {
                let row = std::collections::HashMap::from([
                    ("s".to_string(), s[index].map_or(AdapterValue::Null, |text| AdapterValue::String(text.to_string()))),
                    ("n".to_string(), n[index].map_or(AdapterValue::Null, AdapterValue::Integer)),
                    ("x".to_string(), x[index].map_or(AdapterValue::Null, AdapterValue::Float)),
                ]);
                match adapter.evaluate_expression(&sql, &row).expect(expression) {
                    AdapterValue::String(value) => Some(value),
                    AdapterValue::Null => None,
                    other => panic!("{expression}: {other:?}"),
                }
            })
            .collect();
        assert_eq!(rules, native, "{expression}");
    }
}

#[test]
fn calendar_functions_in_rules_match_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("k" => [1]).expect("frame")).expect("register");
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    for value in ["DATE '2024-02-10'", "DATE '2023-12-31'", "TIMESTAMP '2024-03-05 23:42:17.123456'"] {
        for template in [
            "LAST_DAY({v})",
            "DAYNAME({v})",
            "MONTHNAME({v})",
            "ERA({v})",
            "DATE_TRUNC('quarter', {v})",
            "DATE_TRUNC('week', {v})",
            "DATE_TRUNC('hour', {v})",
            "DATE_TRUNC('decade', {v})",
            "DATE_TRUNC('century', {v})",
            "DATE_TRUNC('millennium', {v})",
            "DATE_TRUNC('weekofyear', {v})",
            "DATE_TRUNC('dow', {v})",
            "DATE_TRUNC('isodow', {v})",
            "DATE_TRUNC('dayofweek', {v})",
            "DATE_TRUNC('weekday', {v})",
            "DATE_TRUNC('yr', {v})",
            "DATE_TRUNC('mon', {v})",
            "DATE_TRUNC('dayofmonth', {v})",
            "DATE_TRUNC('hr', {v})",
            "DATE_TRUNC('min', {v})",
            "DATE_TRUNC('sec', {v})",
            "DATE_TRUNC('millisecond', {v})",
            "DATE_TRUNC('msec', {v})",
            "DATE_TRUNC('microsecond', {v})",
            "DATE_TRUNC('usec', {v})",
            "DATE_TRUNC('ms', {v})",
            "DATE_TRUNC('us', {v})",
            "STRFTIME({v}, '%Y/%m/%d %H:%M:%S.%f %a %j')",
            "TO_CHAR({v}, '%Y-%m-%d')",
            "TO_CHAR({v}, '%H:%M:%S')",
            "TO_CHAR({v}, 'YYYY-MM-DD HH24:MI:SS')",
            "TO_CHAR({v}, 'FMDD Mon YYYY')",
            "DATE_FORMAT({v}, '%d.%m.%Y %H')",
            "DATE_FORMAT({v}, '%H:%i:%s')",
            "TIME_FORMAT({v}, '%H:%i:%s')",
            "CAST(CAST(DATEADD('day', 1, {v}) AS DATE) AS VARCHAR)",
            "CAST(CAST(DATEADD('month', 1, {v}) AS DATE) AS VARCHAR)",
            "CAST(CAST(DATEADD('year', 1, {v}) AS DATE) AS VARCHAR)",
            "CAST(CAST(DATEADD('d', -1, {v}) AS DATE) AS VARCHAR)",
            "DATE_DIFF('day', {v}, TIMESTAMP '2024-12-25 01:00:00')",
            "DATE_DIFF('week', DATE '2023-11-30', {v})",
            "DATE_DIFF('hour', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('ms', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('usec', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('sec', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('min', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('hr', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('yr', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('mon', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('d', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('w', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('h', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('s', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('m', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('y', {v}, TIMESTAMP '2024-03-06 00:10:00')",
            "DATE_DIFF('month', DATE '2023-11-30', {v})",
        ] {
            let expression = format!("CAST({} AS VARCHAR)", template.replace("{v}", value));
            let native = engine.execute_sql(&format!("SELECT {expression} AS v FROM t")).expect(&expression);
            let native = native.column("v").expect("v").str().expect("text").get(0).map(String::from);
            let rule = match adapter.evaluate_expression(&expression, &row).expect(&expression) {
                AdapterValue::String(text) => Some(text),
                AdapterValue::Null => None,
                other => panic!("{expression}: {other:?}"),
            };
            assert_eq!(rule, native, "{expression}");
        }
    }
    // A DATE formats its time fields as midnight, as in DuckDB.
    let native = engine.execute_sql("SELECT STRFTIME(DATE '2024-02-10', '%H:%M') AS v FROM t").expect("strftime on date");
    assert_eq!(native.column("v").expect("v").str().expect("text").get(0), Some("00:00"));
}

#[test]
fn glob_and_side_only_trim_work_in_rules() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::from([("s".to_string(), AdapterValue::String("  Hello  ".into()))]);
    for (expression, expected) in [
        ("s GLOB '*ell*'", AdapterValue::Boolean(true)),
        ("s NOT GLOB '*ell*'", AdapterValue::Boolean(false)),
        ("s GLOB '*[!a-z ]'", AdapterValue::Boolean(false)),
        ("TRIM(LEADING FROM s)", AdapterValue::String("Hello  ".into())),
        ("TRIM(TRAILING FROM s)", AdapterValue::String("  Hello".into())),
        // Text inside a string literal is not rewritten.
        ("'a GLOB b'", AdapterValue::String("a GLOB b".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &row).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_list_sums_error_on_integer_overflow() {
    use seaglass_sql::adapters::ValidationAdapter;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LIST_SUM([9223372036854775807, 1])",
        "LIST_AGGREGATE([9223372036854775807, 1], 'sum')",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn scalar_error_function_fails_with_its_message() {
    use seaglass_sql::adapters::ValidationAdapter;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let error = adapter.evaluate_expression("ERROR('bad')", &data).expect_err("error function");
    assert!(error.to_string().contains("bad"), "{error}");
}

#[test]
fn scalar_array_value_requires_an_argument() {
    use seaglass_sql::adapters::ValidationAdapter;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    assert!(adapter.evaluate_expression("ARRAY_VALUE()", &data).is_err());
    assert_eq!(adapter.evaluate_expression("LIST_VALUE()", &data), Ok(seaglass_sql::adapters::AdapterValue::List(Vec::new())));
}

#[test]
fn scalar_array_remove_rejects_incompatible_needles() {
    use seaglass_sql::adapters::ValidationAdapter;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    assert!(adapter.evaluate_expression("ARRAY_REMOVE([1,2], '1')", &data).is_err());
}

#[test]
fn scalar_list_count_rejects_incompatible_needles() {
    use seaglass_sql::adapters::ValidationAdapter;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    assert!(adapter.evaluate_expression("LIST_COUNT([1,2], '1')", &data).is_err());
}

#[test]
fn scalar_round_decimal_literals_are_exact() {
    use seaglass_sql::{adapters::{AdapterValue::Float, ValidationAdapter}};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("ROUND(1.005, 2)", 1.01),
        ("ROUND(2.675, 2)", 2.68),
        ("ROUND(-1.005, 2)", -1.01),
        ("ROUND(1.0005, 3)", 1.001),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), Float(expected), "{expression}");
    }
}

#[test]
fn scalar_list_bool_aggregates_match_native() {
    use seaglass_sql::adapters::{AdapterValue::{Boolean, Null}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("LIST_BOOL_AND([true, true])", Boolean(true)),
        ("LIST_BOOL_AND([true, NULL])", Boolean(true)),
        ("LIST_BOOL_AND([false, NULL])", Boolean(false)),
        ("LIST_BOOL_AND([NULL, NULL])", Null),
        ("LIST_BOOL_AND([])", Null),
        ("LIST_BOOL_OR([false, TRUE])", Boolean(true)),
        ("LIST_BOOL_OR([false, NULL])", Boolean(false)),
        ("LIST_BOOL_OR([NULL])", Null),
        ("RANGE(1, 5, 0)", seaglass_sql::adapters::AdapterValue::List(Vec::new())),
        ("GENERATE_SERIES(1, 5, 0)", seaglass_sql::adapters::AdapterValue::List(Vec::new())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
    assert!(adapter.evaluate_expression("LIST_BOOL_AND([1, 0])", &data).is_err());
    assert_eq!(adapter.evaluate_expression("LIST_BOOL_AND(NULL)", &data).expect("null list"), Null);
}

#[test]
fn scalar_date_trunc_of_date_returns_datetime() {
    use seaglass_sql::adapters::{AdapterValue::DateTime, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    assert_eq!(
        adapter.evaluate_expression("DATE_TRUNC('day', DATE '2024-05-15')", &data).expect("date trunc"),
        DateTime("2024-05-15 00:00:00".into())
    );
}

#[test]
fn scalar_list_append_supports_nested_list_elements() {
    use seaglass_sql::adapters::{AdapterValue::{Integer, List}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let expected = List(vec![
        List(vec![Integer(1), Integer(2)]),
        List(vec![Integer(3), Integer(4)]),
    ]);
    assert_eq!(adapter.evaluate_expression("LIST_APPEND([[1,2]], [3,4])", &data).expect("nested append"), expected);
    let expected = List(vec![
        List(vec![Integer(3), Integer(4)]),
        List(vec![Integer(1), Integer(2)]),
    ]);
    assert_eq!(adapter.evaluate_expression("ARRAY_PREPEND([3,4], [[1,2]])", &data).expect("nested prepend"), expected);
    assert!(adapter.evaluate_expression("LIST_APPEND([1,2], [3,4])", &data).is_err());
    assert!(adapter.evaluate_expression("LIST_APPEND([[1,2]], 3)", &data).is_err());
}

#[test]
fn interval_date_add_matches_native_units() {
    use seaglass_sql::adapters::{AdapterValue::DateTime, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("DATE_ADD(DATE '2024-01-31', INTERVAL 1 MONTH)", DateTime("2024-02-29 00:00:00".into())),
        ("DATE_ADD(DATE '2024-01-31', INTERVAL '1 month')", DateTime("2024-02-29 00:00:00".into())),
        ("DATE_SUB(DATE '2024-01-31', INTERVAL 1 DAY)", DateTime("2024-01-30 00:00:00".into())),
        ("DATE_ADD(DATE '2024-01-31', INTERVAL 1 HOUR)", DateTime("2024-01-31 01:00:00".into())),
        ("DATE_ADD(DATE '2024-01-31', INTERVAL 1 YEAR)", DateTime("2025-01-31 00:00:00".into())),
        ("DATE_ADD(DATE '2024-01-31', INTERVAL '1 year 2 days')", DateTime("2025-02-02 00:00:00".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn interval_date_arithmetic_matches_native_units() {
    use seaglass_sql::adapters::{AdapterValue::DateTime, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("DATE '2024-01-31' + INTERVAL 1 MONTH", DateTime("2024-02-29 00:00:00".into())),
        ("DATE '2024-01-31' - INTERVAL 1 DAY", DateTime("2024-01-30 00:00:00".into())),
        ("INTERVAL 1 HOUR + TIMESTAMP '2024-01-31 00:00:00'", DateTime("2024-01-31 01:00:00".into())),
        ("TIMESTAMP '2024-01-31 00:00:00' + INTERVAL '1 hour'", DateTime("2024-01-31 01:00:00".into())),
        ("DATE '2024-01-31' + INTERVAL '1 year 2 days'", DateTime("2025-02-02 00:00:00".into())),
        ("DATE '2024-01-31' + INTERVAL '2 days 1 month'", DateTime("2024-03-02 00:00:00".into())),
        ("TIMESTAMP '2024-01-31 00:00:00' + INTERVAL '500 nanoseconds'", DateTime("2024-01-31 00:00:00".into())),
        ("INTERVAL 1 DAY + DATE '2024-01-31'", DateTime("2024-02-01 00:00:00".into())),
        ("INTERVAL 1 MONTH + DATE '2024-01-31'", DateTime("2024-02-29 00:00:00".into())),
        ("DATE '2024-01-31' - INTERVAL '1 year 2 days'", DateTime("2023-01-29 00:00:00".into())),
        ("TIMESTAMP '2024-01-31 00:00:00' - INTERVAL '500 nanoseconds'", DateTime("2024-01-31 00:00:00".into())),
        ("TIMESTAMP '2024-01-31 00:00:00' - INTERVAL '1500 nanoseconds'", DateTime("2024-01-30 23:59:59.999999".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
    for expression in [
        "DATE '2024-01-31' + INTERVAL '1 year two days'",
        "DATE '2024-01-31' + INTERVAL -1 DAY",
        "DATE '2024-01-31' + INTERVAL '-1 day'",
        "DATE '2024-01-31' + INTERVAL '1 day -2 hours'",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn scalar_dateadd_keeps_microsecond_precision() {
    use seaglass_sql::adapters::{AdapterValue::DateTime, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("DATEADD('microsecond', 500, TIMESTAMP '2024-01-31 00:00:00')", "2024-01-31 00:00:00.0005"),
        ("DATEADD('microsecond', 1500, TIMESTAMP '2024-01-31 00:00:00')", "2024-01-31 00:00:00.0015"),
        ("DATEADD('nanosecond', 1500, TIMESTAMP '2024-01-31 00:00:00')", "2024-01-31 00:00:00.000001"),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), DateTime(expected.into()), "{expression}");
    }
}

#[test]
fn scalar_date_function_parses_text_and_timestamps() {
    use seaglass_sql::adapters::{AdapterValue::{Date, Null}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("DATE('2024-01-31')", Date("2024-01-31".into())),
        ("DATE('2024-01-31 12:30:45')", Date("2024-01-31".into())),
        ("DATE(TIMESTAMP '2024-01-31 12:30:45')", Date("2024-01-31".into())),
        ("DATE(NULL)", Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
    assert!(adapter.evaluate_expression("DATE('bad')", &data).is_err());
}

#[test]
fn scalar_to_timestamp_parses_datetime_text() {
    use seaglass_sql::adapters::{AdapterValue::DateTime, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("TO_TIMESTAMP('2024-01-31 12:30:45')", DateTime("2024-01-31 12:30:45".into())),
        ("TO_DATETIME('2024-01-31')", DateTime("2024-01-31 00:00:00".into())),
        ("TO_TIMESTAMP('2024-01-31 12:30:45.123456')", DateTime("2024-01-31 12:30:45.123456".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_conversion_helpers_match_native() {
    use seaglass_sql::adapters::{AdapterValue::{Boolean, Float, Integer, Null}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("TO_INT('42')", Integer(42)),
        ("TO_INT('bad')", Null),
        ("TO_INT(1.5)", Integer(1)),
        ("TO_INT(TRUE)", Integer(1)),
        ("TO_FLOAT('1.5')", Float(1.5)),
        ("TO_FLOAT('bad')", Null),
        ("TO_FLOAT(1)", Float(1.0)),
        ("TO_BOOLEAN('true')", Boolean(true)),
        ("TO_BOOLEAN('bad')", Null),
        ("TO_BOOLEAN(0)", Boolean(false)),
        ("TO_BOOLEAN(2)", Boolean(true)),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_json_arrow_access_matches_native() {
    use seaglass_sql::adapters::{AdapterValue::{Null, String as Text}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("'{\"a\":1}'->'a'", Text("1".into())),
        ("'{\"a\":{\"b\":2}}'->'a'->'b'", Text("2".into())),
        ("'{\"a\":\"x\"}'->'a'", Text("\"x\"".into())),
        ("'{\"a\":\"x\"}'->>'a'", Text("x".into())),
        ("'{\"a\":null}'->'a'", Text("null".into())),
        ("'{\"a\":1}'->'missing'", Null),
        ("'{\"a\":[{\"b\":1},{\"b\":2}]}'->'a'->1->'b'", Text("2".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_even_matches_native() {
    use seaglass_sql::adapters::{AdapterValue::{Float, Null}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("EVEN(2)", Float(2.0)),
        ("EVEN(3)", Float(4.0)),
        ("EVEN(2.5)", Float(4.0)),
        ("EVEN(-2.5)", Float(-4.0)),
        ("EVEN(-3)", Float(-4.0)),
        ("EVEN(0)", Float(0.0)),
        ("EVEN(0.5)", Float(2.0)),
        ("EVEN(-0.5)", Float(-2.0)),
        ("EVEN('2.5')", Float(4.0)),
        ("EVEN(TRUE)", Float(2.0)),
        ("EVEN(NULL)", Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_bit_length_matches_native() {
    use seaglass_sql::adapters::{AdapterValue::{Integer, Null}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("BIT_LENGTH('a')", Integer(8)),
        ("BIT_LENGTH('é')", Integer(16)),
        ("BIT_LENGTH('')", Integer(0)),
        ("BIT_LENGTH(NULL)", Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_format_readable_size_matches_native() {
    use seaglass_sql::adapters::{AdapterValue::{Null, String as Text}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("FORMAT_READABLE_SIZE(0)", Text("0 bytes".into())),
        ("FORMAT_READABLE_SIZE(1023)", Text("1023 bytes".into())),
        ("FORMAT_READABLE_SIZE(1024)", Text("1.0 KiB".into())),
        ("FORMAT_READABLE_SIZE(1536)", Text("1.5 KiB".into())),
        ("FORMAT_READABLE_SIZE(2047)", Text("1.9 KiB".into())),
        ("FORMAT_READABLE_SIZE(1048575)", Text("1023.9 KiB".into())),
        ("FORMAT_READABLE_SIZE(-1024)", Text("-1.0 KiB".into())),
        ("FORMAT_READABLE_SIZE(1099511627776)", Text("1.0 TiB".into())),
        ("FORMAT_READABLE_SIZE(NULL)", Null),
        ("FORMATREADABLEDECIMALSIZE(1536)", Text("1.5 kB".into())),
        ("FORMATREADABLEDECIMALSIZE(1126)", Text("1.1 kB".into())),
        ("FORMATREADABLEDECIMALSIZE(1000000)", Text("1.0 MB".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_encode_decode_roundtrip() {
    use seaglass_sql::adapters::{AdapterValue::{Null, String as Text}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("ENCODE('abc')", Text("abc".into())),
        ("ENCODE('é')", Text("é".into())),
        ("DECODE(ENCODE('abc'))", Text("abc".into())),
        ("ENCODE(NULL)", Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_url_and_path_helpers_match_native() {
    use seaglass_sql::adapters::{AdapterValue::{List, String as Text}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("URL_ENCODE('a b')", Text("a%20b".into())),
        ("URL_DECODE('a%20b')", Text("a b".into())),
        ("PARSE_PATH('/a/b.txt')", List(vec![Text("/".into()), Text("a".into()), Text("b.txt".into())])),
        ("PARSE_FILENAME('/a/b.txt')", Text("b.txt".into())),
        ("PARSE_DIRNAME('/a/b.txt')", Text("/".into())),
        ("PARSE_DIRPATH('/a/b.txt')", Text("/a".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_list_aggregate_boolean_names_accept_numeric_lists() {
    use seaglass_sql::adapters::{AdapterValue::{Boolean, Integer}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("LIST_AGGREGATE([1,0,2],'count_if')", Integer(2)),
        ("LIST_AGGREGATE([1,0],'bool_and')", Boolean(false)),
        ("LIST_AGGREGATE([0,1],'bool_or')", Boolean(true)),
        ("LIST_AGGREGATE([1,2],'bool_and')", Boolean(true)),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_list_aggregate_edge_cases() {
    use seaglass_sql::adapters::{AdapterValue::{Float, Integer, List, Null, String as Text}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("LIST_AGGREGATE([], 'sum')", Null),
        ("LIST_AGGREGATE([NULL, NULL], 'sum')", Null),
        ("LIST_AGGREGATE([1, NULL, 2], 'sum')", Integer(3)),
        ("LIST_AGGREGATE([1, NULL, 2], 'product')", Float(2.0)),
        ("LIST_AGGREGATE([1, NULL, 2], 'avg')", Float(1.5)),
        ("LIST_AGGREGATE(['b', 'a'], 'min')", Text("a".into())),
        ("LIST_AGGREGATE(['b', 'a'], 'max')", Text("b".into())),
        ("LIST_AGGREGATE([NULL, 'a'], 'first')", Text("a".into())),
        ("LIST_AGGREGATE([NULL, NULL], 'first')", Null),
        ("LIST_AGGREGATE([], 'bit_and')", Null),
        ("LIST_AGGREGATE([], 'bool_and')", Null),
        ("LIST_AGGREGATE([], 'count_if')", Null),
        ("LIST_AGGREGATE([1, 2], 'string_agg')", Text("1,2".into())),
        ("LIST_AGGREGATE(['a', NULL, 'b'], 'string_agg')", Text("a,b".into())),
        ("LIST_AGGREGATE(['', NULL, ''], 'string_agg')", Text(",".into())),
        ("LIST_AGGREGATE([], 'string_agg')", Null),
        ("LIST_AGGREGATE([NULL, NULL], 'string_agg')", Null),
        ("LIST_AGGREGATE([1, 2], 'list')", List(vec![Integer(1), Integer(2)])),
        ("LIST_AGGREGATE([], 'list')", Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_date_boundary_helpers_match_native() {
    use seaglass_sql::adapters::{AdapterValue::{Date, DateTime}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("MONTH_START(DATE '2024-05-15')", Date("2024-05-01".into())),
        ("MONTH_END(DATE '2024-02-15')", Date("2024-02-29".into())),
        ("WEEK_START(DATE '2024-01-01')", Date("2024-01-01".into())),
        ("WEEK_END(DATE '2024-01-01')", Date("2024-01-07".into())),
        ("YEAR_START(DATE '2024-05-15')", Date("2024-01-01".into())),
        ("YEAR_END(DATE '2024-05-15')", Date("2024-12-31".into())),
        ("QUARTER_START(DATE '2024-05-15')", Date("2024-04-01".into())),
        ("QUARTER_END(DATE '2024-05-15')", Date("2024-06-30".into())),
        ("MONTH_START(TIMESTAMP '2024-05-15 12:34:56')", DateTime("2024-05-01 12:34:56".into())),
        ("MONTH_END(TIMESTAMP '2024-05-15 12:34:56')", DateTime("2024-05-31 12:34:56".into())),
        ("WEEK_END(TIMESTAMP '2024-05-15 12:34:56')", DateTime("2024-05-19 00:00:00".into())),
        ("QUARTER_END(TIMESTAMP '2024-05-15 12:34:56')", DateTime("2024-06-30 00:00:00".into())),
        ("MONTH_START(TIMESTAMP '2024-05-15 12:34:56.123456')", DateTime("2024-05-01 12:34:56.123456".into())),
        ("MONTH_END(TIMESTAMP '2024-05-15 12:34:56.123456')", DateTime("2024-05-31 12:34:56.123456".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_time_values_and_helpers_match_native() {
    use seaglass_sql::adapters::{AdapterValue::{Boolean, Float, Integer, Time}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("TIME '12:30:45'", Time("12:30:45".into())),
        ("TIME '12:30:45.0000005'", Time("12:30:45.000000500".into())),
        ("CAST('12:30:45.5' AS TIME)", Time("12:30:45.500".into())),
        ("TO_TIME('12:30:45')", Time("12:30:45".into())),
        ("MAKE_TIME(12, 30, 45)", Time("12:30:45".into())),
        ("MAKE_TIME(12, 30, 45.5)", Time("12:30:45.500".into())),
        ("MAKE_TIME(12, 30, 60)", Time("12:31:00".into())),
        ("TIME_TO_SEC(TIME '12:30:45.5')", Float(45045.5)),
        ("SEC_TO_TIME(45045.5)", Time("12:30:45.500".into())),
        ("TIME '12:30:45' + INTERVAL '1 hour'", Time("13:30:45".into())),
        ("TIME '01:00:00' - INTERVAL '2 hours'", Time("23:00:00".into())),
        ("TIME '12:30:45' = TIME '12:30:45'", Boolean(true)),
        ("TIME '12:30:45' < TIME '12:30:46'", Boolean(true)),
        ("CAST(TIME '12:30:45' AS BIGINT)", Integer(45_045_000_000_000)),
        ("CAST(TIME '12:30:45' AS DOUBLE)", Float(45_045_000_000_000.0)),
        ("DATEADD('hour', 2, TIME '12:30:45')", Time("14:30:45".into())),
        ("DATEADD('minute', -90, TIME '01:00:00')", Time("23:30:00".into())),
        ("DATEADD('second', 30, TIME '23:59:45')", Time("00:00:15".into())),
        ("DATEADD('day', 1, TIME '12:30:45')", Time("12:30:45".into())),
        ("DATEADD('nanosecond', 500, TIME '00:00:00')", Time("00:00:00".into())),
        ("DATEADD('nanosecond', -500, TIME '00:00:00')", Time("23:59:59.999999".into())),
        ("DATEADD('nanosecond', 1500, TIME '00:00:00')", Time("00:00:00.000001".into())),
        ("TYPEOF(TIME '12:30:45')", seaglass_sql::adapters::AdapterValue::String("TIME".into())),
        ("CAST(TIME '12:30:45' AS VARCHAR)", seaglass_sql::adapters::AdapterValue::String("12:30:45".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_time_extraction_and_diff_match_native() {
    use seaglass_sql::adapters::{AdapterValue::{Float, Integer}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("EXTRACT(HOUR FROM TIME '12:30:45')", Integer(12)),
        ("DATE_PART('minute', TIME '12:30:45')", Integer(30)),
        ("DATE_PART('second', TIME '12:30:45')", Integer(45)),
        ("DATE_PART('millisecond', TIME '12:30:45.5')", Integer(45500)),
        ("DATE_PART('microsecond', TIME '12:30:45.5')", Integer(45500000)),
        ("DATE_PART('epoch', TIME '12:30:45')", Float(45045.0)),
        ("DATE_DIFF('hour', TIME '01:00:00', TIME '03:30:00')", Integer(2)),
        ("DATE_DIFF('minute', TIME '03:30:00', TIME '01:00:00')", Integer(-150)),
        ("DATE_DIFF('second', TIME '01:00:00', TIME '01:00:01')", Integer(1)),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_time_bucket_matches_native() {
    use seaglass_sql::adapters::{AdapterValue::{Date, DateTime}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("TIME_BUCKET(INTERVAL 1 HOUR, DATE '2024-05-15')", Date("2024-05-15".into())),
        ("TIME_BUCKET(INTERVAL 1 MONTH, DATE '2024-05-15')", Date("2024-05-01".into())),
        ("TIME_BUCKET(INTERVAL 1 MONTH, DATE '1969-05-15')", Date("1969-05-01".into())),
        ("TIME_BUCKET(INTERVAL 1 HOUR, TIMESTAMP '1969-12-31 23:30:00')", DateTime("1969-12-31 23:00:00.000000".into())),
        ("TIME_BUCKET(INTERVAL 1 HOUR, TIMESTAMP '2024-05-15 12:34:56', TIMESTAMP '2024-05-15 00:30:00')", DateTime("2024-05-15 12:30:00.000000".into())),
        ("TIME_BUCKET(INTERVAL 1 DAY, TIMESTAMP '2024-05-15 12:34:56')", DateTime("2024-05-15 00:00:00.000000".into())),
        ("TIME_BUCKET(INTERVAL 2 MONTH, DATE '2024-05-15')", Date("2024-05-01".into())),
        ("TIME_BUCKET(INTERVAL 1 YEAR, DATE '2024-05-15')", Date("2024-01-01".into())),
        ("TIME_BUCKET(INTERVAL 1 MONTH, DATE '2024-05-15', DATE '2024-03-15')", Date("2024-05-01".into())),
        ("TIME_BUCKET(INTERVAL 2 MONTH, DATE '2024-05-15', DATE '2024-03-15')", Date("2024-05-01".into())),
        ("TIME_BUCKET(INTERVAL 1 WEEK, TIMESTAMP '2024-05-15 12:34:56')", DateTime("2024-05-13 00:00:00.000000".into())),
        ("TIME_BUCKET(INTERVAL 1 WEEK, DATE '2024-05-15')", Date("2024-05-13".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_list_sort_supports_time_values() {
    use seaglass_sql::adapters::{AdapterValue::{Integer, List, Time}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("LIST_SORT([TIME '12:00:00', TIME '10:00:00'])", List(vec![Time("10:00:00".into()), Time("12:00:00".into())])),
        ("LIST_REVERSE_SORT([TIME '12:00:00', TIME '10:00:00'])", List(vec![Time("12:00:00".into()), Time("10:00:00".into())])),
        ("LIST_GRADE_UP([TIME '12:00:00', TIME '10:00:00'])", List(vec![Integer(2), Integer(1)])),
        ("LIST_DISTINCT([TIME '12:00:00', TIME '12:00:00'])", List(vec![Time("12:00:00".into())])),
        ("LIST_UNION([TIME '12:00:00'], [TIME '10:00:00'])", List(vec![Time("12:00:00".into()), Time("10:00:00".into())])),
        ("LIST_INTERSECT([TIME '12:00:00'], [TIME '12:00:00'])", List(vec![Time("12:00:00".into())])),
        ("LIST_COUNT([TIME '12:00:00', TIME '12:00:00'], TIME '12:00:00')", Integer(2)),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_time_list_text_and_join() {
    use seaglass_sql::adapters::{AdapterValue::String as Text, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("ARRAY_TO_STRING([TIME '12:00:00', TIME '10:00:00'], ',')", Text("12:00:00,10:00:00".into())),
        ("LIST_JOIN([TIME '12:00:00', TIME '10:00:00'], ',')", Text("12:00:00,10:00:00".into())),
        ("CAST([TIME '12:00:00'] AS VARCHAR)", Text("[12:00:00]".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_list_text_cast_matches_native() {
    use seaglass_sql::adapters::{AdapterValue::String as Text, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("CAST([1, 2] AS VARCHAR)", "[1, 2]"),
        ("CAST(['a', 'b'] AS VARCHAR)", "[a, b]"),
        ("CAST([TRUE, FALSE] AS VARCHAR)", "[true, false]"),
        ("CAST([NULL, 1] AS VARCHAR)", "[NULL, 1]"),
        ("CAST([DATE '2024-01-01'] AS VARCHAR)", "[2024-01-01]"),
        ("CAST([TIMESTAMP '2024-01-01 12:00:00'] AS VARCHAR)", "[2024-01-01 12:00:00.000000]"),
        ("CAST([[1, 2], [3]] AS VARCHAR)", "[[1, 2], [3]]"),
        ("CAST([] AS VARCHAR)", "[]"),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), Text(expected.into()), "{expression}");
    }
}

#[test]
fn scalar_printf_formats_temporal_values_like_native() {
    use seaglass_sql::adapters::{AdapterValue::String as Text, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("PRINTF('%s', DATE '2024-01-31')", "2024-01-31"),
        ("PRINTF('%s', TIMESTAMP '2024-01-31 12:00:00')", "2024-01-31 12:00:00"),
        ("PRINTF('%s', TIME '12:30:45')", "12:30:45"),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), Text(expected.into()), "{expression}");
    }
    for expression in ["PRINTF('%d', DATE '2024-01-31')", "PRINTF('%d', TIME '12:00:00')"] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn scalar_format_temporal_values_like_native() {
    use seaglass_sql::adapters::{AdapterValue::String as Text, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("FORMAT('{}', DATE '2024-01-31')", "2024-01-31"),
        ("FORMAT('{}', TIMESTAMP '2024-01-31 12:00:00')", "2024-01-31 12:00:00"),
        ("FORMAT('{}', TIME '12:30:45')", "12:30:45"),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), Text(expected.into()), "{expression}");
    }
    for (expression, expected) in [
        ("FORMAT('{}', [1, 2])", "[1, 2]"),
        ("FORMAT('{}', ['a', 'b'])", "[\"a\", \"b\"]"),
        ("FORMAT('{}', [[1, 2], [3]])", "[[1, 2], [3]]"),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), Text(expected.into()), "{expression}");
    }
    for expression in ["FORMAT('{:.2f}', DATE '2024-01-31')", "FORMAT('{:.2f}', TIME '12:00:00')"] {
        let error = adapter.evaluate_expression(expression, &data).expect_err(expression).to_string();
        assert!(error.contains("does not format a date value") || error.contains("does not format a time value"), "{expression}: {error}");
    }
}

#[test]
fn scalar_nested_list_sort_and_rejections() {
    use seaglass_sql::adapters::{AdapterValue::{Integer, List}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let sorted = List(vec![List(vec![Integer(1)]), List(vec![Integer(2)])]);
    assert_eq!(adapter.evaluate_expression("LIST_SORT([[2],[1]])", &data).expect("nested sort"), sorted);
    let reversed = List(vec![List(vec![Integer(2)]), List(vec![Integer(1)])]);
    assert_eq!(adapter.evaluate_expression("LIST_SORT([[2],[1]], 'DESC')", &data).expect("nested reverse sort"), reversed);
    assert_eq!(
        adapter.evaluate_expression("LIST_GRADE_UP([[2],[1]])", &data).expect("nested grade up"),
        List(vec![Integer(2), Integer(1)])
    );
    assert_eq!(
        adapter.evaluate_expression("LIST_DISTINCT([[1],[1]])", &data).expect("nested distinct"),
        List(vec![List(vec![Integer(1)])])
    );
    let true_value = seaglass_sql::adapters::AdapterValue::Boolean(true);
    assert_eq!(adapter.evaluate_expression("LIST_CONTAINS([[1]], [1])", &data).expect("nested contains"), true_value);
    assert_eq!(adapter.evaluate_expression("LIST_POSITION([[1]], [1])", &data).expect("nested position"), Integer(1));
    assert_eq!(adapter.evaluate_expression("LIST_COUNT([[1]], [1])", &data).expect("nested count"), Integer(1));
    for expression in [
        "LIST_MIN([[2],[1]])",
        "LIST_MAX([[2],[1]])",
        "LIST_AGGREGATE([[2],[1]], 'min')",
        "LIST_AGGREGATE([[2],[1]], 'max')",
        "LIST_CONTAINS([[1]],[[1]])",
        "LIST_POSITION([[1]],[[1]])",
        "LIST_UNION([[1]],[[2]])",
        "LIST_INTERSECT([[1]],[[1]])",
        "LIST_DIFFERENCE([[1]],[[2]])",
        "LIST_SYMMETRIC_DIFFERENCE([[1]],[[2]])",
        "LIST_JOIN([[1],[2]], '-')",
        "ARRAY_TO_STRING([[1],[2]], '-')",
        "LIST_CONTAINS([[1]], [[1]])",
        "LIST_POSITION([[1]], [[1]])",
        "LIST_COUNT([[1]], [[1]])",
        "LIST_CONTAINS([[1]], 1)",
        "LIST_COUNT([[1]], 1)",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn scalar_empty_nested_list_edges() {
    use seaglass_sql::adapters::{AdapterValue::{Integer, List}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let inner = || List(vec![Integer(1)]);
    let empty = || List(Vec::new());
    for (expression, expected) in [
        ("LIST_RESIZE([[1]], 3, [])", List(vec![inner(), empty(), empty()])),
        ("LIST_APPEND([[1]], [])", List(vec![inner(), empty()])),
        ("LIST_PREPEND([], [[1]])", List(vec![empty(), inner()])),
        ("LIST_FILL_NULL([[1], NULL], [])", List(vec![inner(), empty()])),
        ("LIST_CONCAT([[1]], [])", List(vec![inner()])),
        ("ARRAY_CONCAT([[1]], [])", List(vec![inner()])),
        ("LIST_SORT([[]])", List(vec![empty()])),
        ("LIST_DISTINCT([[]])", List(vec![empty()])),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn scalar_list_zip_builds_structs() {
    use seaglass_sql::adapters::{AdapterValue::{List, Null, String as Text, Struct, Integer}, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let expected = List(vec![
        Struct(vec![Integer(1), Text("a".into())]),
        Struct(vec![Integer(2), Text("b".into())]),
    ]);
    assert_eq!(adapter.evaluate_expression("LIST_ZIP([1,2], ['a','b'])", &data).expect("zip"), expected);
    let padded = List(vec![
        Struct(vec![Integer(1), Text("a".into())]),
        Struct(vec![Null, Text("b".into())]),
    ]);
    assert_eq!(adapter.evaluate_expression("LIST_ZIP([1], ['a','b'])", &data).expect("padded zip"), padded);
    assert_eq!(
        adapter.evaluate_expression("LIST_ZIP(NULL, ['a'])", &data).expect("null zip"),
        List(vec![Struct(vec![Null, Text("a".into())])])
    );
    assert_eq!(
        adapter.evaluate_expression("CAST(LIST_ZIP([1,2], ['a','b']) AS VARCHAR)", &data).expect("zip text"),
        Text("[(1, a), (2, b)]".into())
    );
    assert_eq!(
        adapter.evaluate_expression("CAST(LIST_ZIP([TIME '12:00:00'], [DATE '2024-01-01']) AS VARCHAR)", &data).expect("temporal zip text"),
        Text("[(43200000000000, 19723)]".into())
    );
    assert!(adapter.evaluate_expression("LIST_ZIP([[1]], [['a']])", &data).is_err());
}

#[test]
fn scalar_typeof_reports_nested_list_and_struct_types() {
    use seaglass_sql::adapters::{AdapterValue::String as Text, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("TYPEOF(LIST_ZIP([1],[2]))", "STRUCT[2][]"),
        ("TYPEOF([[1]])", "INTEGER[][]"),
        ("TYPEOF([[]])", "\"NULL\"[][]"),
        ("TYPEOF([])", "\"NULL\"[]"),
        ("TYPEOF([TIME '12:00:00'])", "TIME[]"),
        ("TYPEOF(CAST(1 AS BIGINT))", "BIGINT"),
        ("TYPEOF(CAST(1 AS INT))", "BIGINT"),
        ("TYPEOF(CAST(1 AS SMALLINT))", "INTEGER"),
        ("TYPEOF(CAST(1 AS TINYINT))", "TINYINT"),
        ("TYPEOF(CAST(1 AS REAL))", "FLOAT"),
        ("TYPEOF(CAST(1 AS DECIMAL(5,2)))", "DECIMAL(5,2)"),
        ("TYPEOF(CAST(1 AS DECIMAL(5)))", "DECIMAL(5,0)"),
        ("TYPEOF(CAST(1 AS DECIMAL))", "DECIMAL(18,3)"),
        ("TYPEOF(CAST(1 AS NUMERIC))", "DECIMAL(18,3)"),
        ("TYPEOF(CAST('a' AS BLOB))", "BLOB"),
        ("TYPEOF(CAST('a' AS BINARY))", "BLOB"),
        ("TYPEOF(CAST([1] AS BIGINT[]))", "BIGINT[]"),
        ("TYPEOF(CAST([[1]] AS BIGINT[][]))", "BIGINT[][]"),
        ("TYPEOF(CAST([1] AS DECIMAL(5,2)[]))", "DECIMAL(5,2)[]"),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), Text(expected.into()), "{expression}");
    }
}

#[test]
fn trim_with_characters_matches_native_frontends() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("TRIM(BOTH 'xy' FROM 'xyxhiyy')", AdapterValue::String("hi".into())),
        ("TRIM(LEADING 'xy' FROM 'xyxhiyy')", AdapterValue::String("hiyy".into())),
        ("TRIM(TRAILING 'xy' FROM 'xyxhiyy')", AdapterValue::String("xyxhi".into())),
        ("TRIM('xyxhiyy', 'xy')", AdapterValue::String("hi".into())),
        ("TRIM('\t', ' \t')", AdapterValue::String(String::new())),
        ("TRIM(NULL FROM 'x')", AdapterValue::Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn overlay_matches_native_string_semantics() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("OVERLAY('abcdef' PLACING 'XY' FROM 3)", AdapterValue::String("abXYef".into())),
        ("OVERLAY('abcdef' PLACING 'XY' FROM 3 FOR 1)", AdapterValue::String("abXYdef".into())),
        ("OVERLAY('abcdef' PLACING 'XY' FROM 3 FOR 0)", AdapterValue::String("abXYcdef".into())),
        ("OVERLAY('abc' PLACING 'XY' FROM 9)", AdapterValue::String("abcXY".into())),
        ("OVERLAY(NULL PLACING 'XY' FROM 1)", AdapterValue::Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
    assert!(adapter.evaluate_expression("OVERLAY('abc' PLACING 'x' FROM 0)", &data).is_err());
    assert!(adapter.evaluate_expression("OVERLAY('abc' PLACING 'x' FROM 1 FOR -1)", &data).is_err());
}

#[test]
fn tuple_in_lists_compare_componentwise() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("(1,2) IN ((1,2),(3,4))", AdapterValue::Boolean(true)),
        ("(1,2) IN ((1,3),(3,4))", AdapterValue::Boolean(false)),
        ("(1,'a') NOT IN ((2,'b'))", AdapterValue::Boolean(true)),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn row_comparisons_order_nulls_last_like_duckdb() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("(1,NULL) = (1,NULL)", true),
        ("(1,NULL) <> (1,NULL)", false),
        ("(1,NULL) < (1,2)", false),
        ("(1,NULL) > (1,2)", true),
        ("(1,2) < (1,NULL)", true),
        ("(1,NULL) <= (1,NULL)", true),
        ("(NULL,1) = (NULL,1)", true),
    ] {
        assert_eq!(
            adapter.evaluate_expression(expression, &data).expect(expression),
            AdapterValue::Boolean(expected),
            "{expression}"
        );
    }
}

#[test]
fn ltrim_and_rtrim_accept_custom_character_sets() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("LTRIM('xxabcxx', 'x')", AdapterValue::String("abcxx".into())),
        ("RTRIM('xxabcxx', 'x')", AdapterValue::String("xxabc".into())),
        ("LTRIM('  abc  ')", AdapterValue::String("abc  ".into())),
        ("RTRIM('  abc  ')", AdapterValue::String("  abc".into())),
        ("LTRIM('xxabc', '')", AdapterValue::String("xxabc".into())),
        ("LTRIM('xxabc', NULL)", AdapterValue::Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
}

#[test]
fn hash_matches_native_unsigned_values() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "HASH(1)",
        "HASH(0)",
        "HASH(1, 2)",
        "HASH(NULL)",
        "HASH(TRUE)",
        "HASH('abc')",
        "HASH('')",
        "HASH('hello world!')",
        "HASH(DATE '2020-01-01')",
        "HASH(TIMESTAMP '2020-01-01 12:00:00')",
        "HASH(TIME '12:00:00')",
        "HASH('a', 2, TRUE)",
        "HASH(CAST(1 AS DECIMAL(5,2)))",
        "HASH(CAST('1.23' AS DECIMAL(5,2)))",
        "HASH(CAST(1.239 AS DECIMAL(5,2)))",
        "HASH(CAST(HASH(1) AS DECIMAL(38,0)))",
        "HASH(CAST(-1 AS DECIMAL(5,2)))",
        "HASH(CAST('-1.23' AS DECIMAL(5,2)))",
        "HASH(CAST(-0.005 AS DECIMAL(5,2)))",
        "HASH(CAST(0.005 AS DECIMAL(5,2)))",
        "HASH(CAST(0.015 AS DECIMAL(5,2)))",
        "HASH(CAST(0.025 AS DECIMAL(5,2)))",
        "HASH(CAST(0.005 AS DECIMAL(5,2)))",
        "HASH(CAST(0.015 AS DECIMAL(5,2)))",
        "HASH(CAST(0.025 AS DECIMAL(5,2)))",
        "HASH(CAST(1.245 AS DECIMAL(5,2)))",
        "HASH(CAST(1.235 AS DECIMAL(5,2)))",
        "HASH(CAST(1 AS REAL))",
        "HASH(CAST(1.5 AS FLOAT))",
        "HASH(CAST(1.1 AS REAL))",
        "HASH(CAST(-0.0 AS REAL))",
        "HASH(CAST('NaN' AS REAL))",
        "HASH(CAST(1e-5 AS REAL))",
        "HASH(CAST(1 AS REAL), 2)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one hash")
            .to_string();
        match adapter.evaluate_expression(expression, &data).expect(expression) {
            AdapterValue::Unsigned(hash) => assert_eq!(hash.to_string(), expected, "{expression}"),
            other => panic!("{expression} produced {other:?}"),
        }
    }
    assert_eq!(
        adapter.evaluate_expression("TYPEOF(HASH(1))", &data).expect("typeof"),
        AdapterValue::String("UBIGINT".to_string())
    );
    let hash = adapter.evaluate_expression("HASH(1)", &data).expect("hash");
    let AdapterValue::Unsigned(hash) = hash else { panic!("hash is unsigned") };
    let expected = engine
        .execute_sql("SELECT CAST(HASH(1) AS BIGINT) AS v")
        .expect("native cast")
        .column("v")
        .expect("v")
        .i64()
        .expect("bigint")
        .get(0);
    assert_eq!(
        adapter.evaluate_expression("CAST(HASH(1) AS BIGINT)", &data).expect("cast"),
        expected.map_or(AdapterValue::Null, AdapterValue::Integer)
    );
    assert!(i64::try_from(hash).is_ok(), "fixture hash fits BIGINT");
}

#[test]
fn md5_number_matches_native_unsigned_128_values() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["MD5_NUMBER('abc')", "MD5_NUMBER(1)", "MD5_NUMBER(NULL)", "MD5_NUMBER(DATE '2020-01-01')"] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        let actual = match adapter.evaluate_expression(expression, &data).expect(expression) {
            AdapterValue::Null => None,
            AdapterValue::Unsigned128(value) => Some(value.to_string()),
            other => panic!("{expression} produced {other:?}"),
        };
        assert_eq!(actual, expected, "{expression}");
    }
    assert_eq!(
        adapter.evaluate_expression("TYPEOF(MD5_NUMBER('a'))", &data).expect("typeof"),
        AdapterValue::String("UHUGEINT".to_string())
    );
    assert_eq!(
        engine
            .execute_sql("SELECT CAST(TYPEOF(MD5_NUMBER('a')) AS VARCHAR) AS v")
            .expect("native typeof")
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0),
        Some("UHUGEINT")
    );
}

#[test]
fn unsigned_arithmetic_matches_native_values() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "HASH(1) + 1",
        "HASH(1) - 1",
        "HASH(1) * 3",
        "HASH(1) / 7",
        "HASH(1) % 10",
        "MD5_NUMBER('a') + 1",
        "MD5_NUMBER('a') / 7",
        "MD5_NUMBER('a') % 10",
        "HASH('a') + MD5_NUMBER('b')",
        "HASH(1) & 255",
        "HASH(1) | 1",
        "HASH(1) >> 4",
        "MD5_NUMBER('a') & 255",
        "MD5_NUMBER('a') | 1",
        "HASH(1) + (-1)",
        "HASH(1) - (-1)",
        "1 + HASH(1)",
        "ROUND(HASH(1))",
        "ROUND(HASH(1), 2)",
        "ROUND(HASH(1), -2)",
        "TRUNC(HASH(1), -2)",
        "FLOOR(HASH(1))",
        "CEIL(HASH(1))",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        let actual = match adapter.evaluate_expression(expression, &data).expect(expression) {
            AdapterValue::Unsigned(value) => value.to_string(),
            AdapterValue::Unsigned128(value) => value.to_string(),
            other => panic!("{expression} produced {other:?}"),
        };
        assert_eq!(actual, expected, "{expression}");
    }
    assert_eq!(
        adapter.evaluate_expression("SIGN(HASH(1))", &data).expect("sign hash"),
        AdapterValue::Integer(1)
    );
    assert_eq!(
        adapter.evaluate_expression("SIGN(MD5_NUMBER('a'))", &data).expect("sign digest"),
        AdapterValue::Integer(1)
    );
    for (expression, expected) in [
        ("TYPEOF(HASH(1) + 1)", "UBIGINT"),
        ("TYPEOF(MD5_NUMBER('a') + 1)", "UHUGEINT"),
        ("TYPEOF(HASH(1) & 255)", "UBIGINT"),
    ] {
        assert_eq!(
            adapter.evaluate_expression(expression, &data).expect(expression),
            AdapterValue::String(expected.to_string()),
            "{expression}"
        );
    }
}

#[test]
fn unsigned_integer_divide_truncates_exactly() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let AdapterValue::Unsigned(hash) = adapter.evaluate_expression("HASH(1)", &data).expect("hash") else {
        panic!("hash is unsigned");
    };
    assert_eq!(
        adapter.evaluate_expression("HASH(1) // 7", &data).expect("hash // 7"),
        AdapterValue::Unsigned(hash / 7)
    );
    let AdapterValue::Unsigned128(digest) = adapter.evaluate_expression("MD5_NUMBER('a')", &data).expect("digest") else {
        panic!("digest is unsigned 128");
    };
    assert_eq!(
        adapter.evaluate_expression("MD5_NUMBER('a') // 7", &data).expect("digest // 7"),
        AdapterValue::Unsigned128(digest / 7)
    );
}

#[test]
fn unsigned_formatting_and_casts_match_native_text() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "CAST(HASH(1) AS VARCHAR)",
        "FORMAT('{}', HASH(1))",
        "FORMAT('{:x}', HASH(1))",
        "TYPEOF(CAST(HASH(1) AS DOUBLE))",
        "TYPEOF(MD5_NUMBER('a'))",
        "TYPEOF(HASH(1) // 7)",
        "TYPEOF(MD5_NUMBER('a') // 7)",
        "TYPEOF(LEAST(HASH(1), 1.5))",
        "TYPEOF(GREATEST(HASH(1), 0.5))",
        "PRINTF('%d', HASH(1))",
        "PRINTF('%x', HASH(1))",
        "PRINTF('%d', MD5_NUMBER('a'))",
        "FORMAT('{}', MD5_NUMBER('a'))",
        "FORMAT('{:x}', MD5_NUMBER('a'))",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        let actual = match adapter.evaluate_expression(expression, &data).expect(expression) {
            AdapterValue::String(text) => text,
            AdapterValue::Float(value) => value.to_string(),
            other => panic!("{expression} produced {other:?}"),
        };
        assert_eq!(actual, expected, "{expression}");
    }
}

#[test]
fn float_text_casts_match_native_small_values() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "CAST(1e-5 AS VARCHAR)",
        "CAST(1.234e-5 AS VARCHAR)",
        "CAST(0.0000999 AS VARCHAR)",
        "CAST(1e-6 AS VARCHAR)",
        "CAST(1e-4 AS VARCHAR)",
        "CAST(1e20 AS VARCHAR)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(expression, &data).expect(expression),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn unsigned_math_functions_match_native_results() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "SQRT(HASH(1))",
        "HASH(1) + 0.5",
        "HASH(1) - 0.5",
        "HASH(1) * 0.5",
        "HASH(1) / 0.5",
        "MD5_NUMBER('a') + 0.5",
        "LOG10(HASH(1))",
        "LN(HASH(1))",
        "EXP(HASH(1))",
        "POWER(HASH(1), 2)",
        "DEGREES(HASH(1))",
        "SQRT(MD5_NUMBER('a'))",
        "ATAN2(HASH(1), 2)",
        "LOG(HASH(1))",
        "LOG(10, HASH(1))",
        "BIT_COUNT(HASH(1))",
        "CBRT(HASH(1))",
        "MOD(HASH(1), 7)",
        "MOD(-7, 3)",
        "GCD(HASH(1), 7)",
        "WIDTH_BUCKET(HASH(1), 0, 10000000000000000000, 10)",
        "GREATEST(HASH(1), 0)",
        "LEAST(HASH(1), 1.5)",
        "GREATEST(MD5_NUMBER('a'), HASH(1))",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn round_even_matches_native_ties() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "ROUND_EVEN(2.5)",
        "ROUND_EVEN(3.5)",
        "ROUND_EVEN(0.125, 2)",
        "ROUND_EVEN(0.375, 2)",
        "ROUND_EVEN(-2.5)",
        "ROUND_EVEN(HASH(1), -2)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn factorial_unsigned_matches_native_range_error() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let ours = adapter
        .evaluate_expression("FACTORIAL(HASH(1))", &data)
        .expect_err("hash is larger than 20")
        .to_string();
    let native = engine
        .execute_sql("SELECT FACTORIAL(HASH(1))")
        .expect_err("hash is larger than 20")
        .to_string();
    assert!(ours.contains("needs 0 through 20"), "{ours}");
    assert!(native.contains("needs 0 through 20"), "{native}");
}

#[test]
fn date_constructors_and_week_truncation_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "MAKE_DATE(2020, 1, 2)",
        "MAKE_TIME(12, 34, 56)",
        "MAKE_TIMESTAMP(2020, 1, 2, 12, 34, 56)",
        "DATE_TRUNC('week', DATE '2020-01-05')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn text_to_integer_casts_round_decimal_and_scientific_forms() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "CAST('1e3' AS BIGINT)",
        "CAST('1.5' AS BIGINT)",
        "CAST('-2.7' AS BIGINT)",
        "CAST(' 1e3 ' AS BIGINT)",
        "CAST('12abc' AS BIGINT)",
        "CAST('1e30' AS BIGINT)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn unsigned_coalesce_and_case_promote_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "COALESCE(HASH(1), 0)",
        "COALESCE(0, HASH(1))",
        "COALESCE(HASH(1), 1.5)",
        "CASE WHEN true THEN HASH(1) ELSE 0 END",
        "CASE WHEN true THEN HASH(1) ELSE 1.5 END",
        "COALESCE(MD5_NUMBER('a'), HASH(1))",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn abs_preserves_unsigned_widths() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected_type) in [
        ("ABS(HASH(1))", "UBIGINT"),
        ("ABS(MD5_NUMBER('a'))", "UHUGEINT"),
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let native = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        let actual = match adapter.evaluate_expression(expression, &data).expect(expression) {
            AdapterValue::Unsigned(value) => value.to_string(),
            AdapterValue::Unsigned128(value) => value.to_string(),
            other => panic!("{expression} produced {other:?}"),
        };
        assert_eq!(actual, native, "{expression}");
        let type_sql = format!("SELECT CAST(TYPEOF({expression}) AS VARCHAR) AS v");
        let native_type = engine
            .execute_sql(&type_sql)
            .expect(&type_sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        assert_eq!(native_type, expected_type, "{expression}");
    }
}

#[test]
fn arithmetic_function_forms_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "ADD(HASH(1), 1)",
        "SUBTRACT(HASH(1), 1)",
        "MULTIPLY(HASH(1), 2)",
        "DIVIDE(HASH(1), 7)",
        "DIVIDE(MD5_NUMBER('a'), 7)",
        "DIVIDE(7, 0)",
        "DIVIDE(7.5, 2)",
        "TYPEOF(DIVIDE(HASH(1), 7))",
        "TYPEOF(DIVIDE(MD5_NUMBER('a'), 7))",
        "XOR(5, 3)",
        "XOR(HASH(1), 255)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn padding_errors_use_the_native_message() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["LPAD('abc', 10, '')", "RPAD('abc', 10, '')"] {
        let ours = adapter.evaluate_expression(expression, &data).expect_err(expression).to_string();
        let native = engine.execute_sql(&format!("SELECT {expression}")).expect_err(expression).to_string();
        assert!(ours.contains("Insufficient padding"), "{expression}: {ours}");
        assert!(native.contains("Insufficient padding"), "{expression}: {native}");
    }
}

#[test]
fn text_numeric_predicates_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "ISNAN('nan')",
        "ISNAN('bad')",
        "ISINF('inf')",
        "ISINF('bad')",
        "ISFINITE('1.5')",
        "ISFINITE('bad')",
        "ATAN2('1','2')",
        "ATAN2('bad',2)",
        "FMOD('7','3')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn json_text_errors_match_native_null_and_parse_messages() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("JSON_TYPE(NULL)", "JSON_TYPE expects text, got null"),
        ("JSON_VALID(NULL)", "JSON_VALID expects text, got null"),
        ("JSON_ARRAY_LENGTH(NULL)", "JSON_ARRAY_LENGTH expects text, got null"),
        ("JSON_ARRAY_LENGTH('bad')", "JSON_ARRAY_LENGTH cannot parse 'bad'"),
        ("JSON_TYPE('bad')", "JSON_TYPE cannot parse 'bad'"),
    ] {
        let ours = adapter.evaluate_expression(expression, &data).expect_err(expression).to_string();
        let native = engine.execute_sql(&format!("SELECT {expression}")).expect_err(expression).to_string();
        assert!(ours.contains(expected), "{expression}: {ours}");
        assert!(native.contains(expected), "{expression}: {native}");
    }
}

#[test]
fn json_object_text_functions_reject_null_like_native() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["JSON_STRUCTURE(NULL)", "JSON_PRETTY(NULL)", "JSON_KEYS(NULL)"] {
        let expected = format!("{} expects text, got null", expression.split('(').next().unwrap_or_default());
        let ours = adapter.evaluate_expression(expression, &data).expect_err(expression).to_string();
        let native = engine.execute_sql(&format!("SELECT {expression}")).expect_err(expression).to_string();
        assert!(ours.contains(&expected), "{expression}: {ours}");
        assert!(native.contains(&expected), "{expression}: {native}");
    }
}

#[test]
fn list_lambdas_match_native_transform_and_filter() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LIST_TRANSFORM([1,2,3], x -> x * 2)",
        "LIST_APPLY([1,2,3], x -> x + 1)",
        "ARRAY_TRANSFORM([1,2,3], x -> x * 2)",
        "LIST_FILTER([1,2,3], x -> x > 1)",
        "ARRAY_FILTER([1,2,3], x -> x < 3)",
        "LIST_FILTER([1,2,3], x -> CASE WHEN x = 1 THEN NULL ELSE TRUE END)",
        "LIST_FILTER([1,NULL,3], x -> x > 1)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn list_filter_rejects_non_boolean_predicates() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LIST_FILTER([1,2], x -> x)",
        "LIST_FILTER([1,2], x -> 'yes')",
        "LIST_FILTER([1,2], x -> NULL)",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
}

#[test]
fn list_lambdas_reject_outer_columns() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::from([("v".to_string(), AdapterValue::Integer(1))]);
    for expression in ["LIST_TRANSFORM([1,2], x -> x + v)", "LIST_FILTER([1,2], x -> v > 0)"] {
        let error = adapter.evaluate_expression(expression, &data).expect_err(expression).to_string();
        assert!(error.contains("lambda may read only its parameter"), "{expression}: {error}");
    }
}

#[test]
fn try_cast_edges_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "TRY_CAST('bad' AS BIGINT)",
        "TRY_CAST('1e3' AS BIGINT)",
        "TRY_CAST(1e30 AS BIGINT)",
        "TRY_CAST('bad' AS DATE)",
        "TRY_CAST('bad' AS DOUBLE)",
        "TRY_CAST('12' AS BIGINT)",
        "TRY_CAST('nan' AS DOUBLE)",
        "TRY_CAST('inf' AS DOUBLE)",
        "TRY_CAST('bad' AS BOOLEAN)",
        "CAST(1e30 AS BIGINT)",
        "CAST(9223372036854775808 AS BIGINT)",
        "CAST(127 AS TINYINT)",
        "CAST(128 AS TINYINT)",
        "CAST(-129 AS TINYINT)",
        "CAST(32768 AS SMALLINT)",
        "CAST('300' AS TINYINT)",
        "CAST(1e10 AS INTEGER)",
        "CAST(-9223372036854775808 AS BIGINT)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn format_printf_and_regex_functions_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "FORMAT('{}', 1)",
        "FORMAT('{:5d}', 1)",
        "FORMAT('{:<5d}', 1)",
        "FORMAT('{:^5d}', 1)",
        "FORMAT('{:05d}', 1)",
        "FORMAT('{:+d}', 1)",
        "FORMAT('{: d}', 1)",
        "FORMAT('{:,}', 1234567)",
        "FORMAT('{:x}', 255)",
        "FORMAT('{:#X}', 255)",
        "FORMAT('{:o}', 8)",
        "FORMAT('{:#b}', 5)",
        "FORMAT('{:.2f}', 1.234)",
        "FORMAT('{:08.3f}', 1.2)",
        "FORMAT('{:e}', 1234.5)",
        "FORMAT('{:E}', 1234.5)",
        "FORMAT('{:*>10}', 42)",
        "FORMAT('{{}}', 1)",
        "FORMAT('{} {}', 1, 2)",
        "FORMAT('{1}', 1, 2)",
        "PRINTF('%d', 42)",
        "PRINTF('%x', 255)",
        "PRINTF('%#x', 255)",
        "PRINTF('%05d', 42)",
        "PRINTF('%-6s', 'ab')",
        "PRINTF('%.2f', 1.239)",
        "PRINTF('%.3e', 1234.5)",
        "PRINTF('%c', 65)",
        "PRINTF('%u', -1)",
        "PRINTF('%n', -1)",
        "REGEXP_REPLACE('abc123def','[0-9]+','', 'g')",
        "REGEXP_REPLACE('abc','(a)(b)','\\2\\1', 'g')",
        "REGEXP_REPLACE('abc','','X', 'g')",
        "REGEXP_REPLACE('a.b','.','X', 'g')",
        "REGEXP_MATCHES('abc','b')",
        "REGEXP_EXTRACT('abc123','([0-9]+)',1)",
        "STRFTIME(TIMESTAMP '2020-06-15 12:34:56.789', '%Y-%m-%d %H:%M:%S.%f')",
        "STRFTIME(TIMESTAMP '2020-06-15 12:34:56', '%z')",
        "STRFTIME(TIMESTAMP '2020-06-15 12:34:56', '%Z')",
        "STRFTIME(TIMESTAMP '2020-06-15 12:34:56', '%%z')",
        "STRFTIME(TIMESTAMP '2020-06-15 12:34:56', '%x')",
        "STRFTIME(TIMESTAMP '2020-06-15 12:34:56', '%c')",
        "TO_CHAR(TIMESTAMP '2020-06-15 12:34:56', 'YYYY-MM-DD HH24:MI:SS')",
        "TO_CHAR(TIMESTAMP '2020-06-15 12:34:56', 'Mon DD, YYYY')",
        "TO_CHAR(TIMESTAMP '2020-06-15 12:34:56', 'HH12:MI AM')",
        "TO_CHAR(TIMESTAMP '2020-06-15 12:34:56', 'FXYYYY-MM-DD')",
        "JSON_EXTRACT('[{\"a\":1},{\"a\":2}]', '$[*].a')",
        "JSON_EXTRACT('[{\"b\":1}]', '$[*].a')",
        "JSON_EXTRACT('{\"a\":1}', '$.*')",
        "JSON_EXTRACT('[]', '$[*]')",
        "JSON_EXTRACT('[{\"a\":1},{\"b\":2}]', '$[*]')",
        "JSON_EXTRACT('{\"a\":{\"b\":1}}', '$.*')",
        "JSON_EXISTS('[]', '$[*]')",
        "JSON_EXTRACT('[1,2,3]', '$[1]')",
        "JSON_EXTRACT('[1,2,3]', '$[9]')",
        "JSON_EXTRACT('{\"a\":1}', '$')",
        "JSON_EXTRACT_STRING('[{\"a\":1},{\"a\":2}]', '$[*].a')",
        "REGEXP_EXTRACT('abc','([0-9]+)',1)",
        "JSON_EXTRACT('{\"a\":1}', 'a')",
        "JSON_EXTRACT_STRING('{\"a\":\"x\"}', 'a')",
        "JSON_EXTRACT_STRING('{\"a\":1}', 'a')",
        "JSON_EXISTS('{\"a\":1}', 'a')",
        "STRPOS('abc','')",
        "CHAR(65)",
        "CHR(65)",
        "CHAR(0)",
        "UNICODE('A')",
        "UNICODE('')",
        "ASCII('A')",
        "SPLIT_PART('a:b:c',':',0)",
        "SPLIT_PART('a:b:c',':',4)",
        "SPLIT_PART('a:b:c',':',-1)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn array_casts_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "CAST([] AS INT[])",
        "CAST([1,2] AS BIGINT[])",
        "CAST([1.5,2.5] AS BIGINT[])",
        "CAST(['1','2'] AS BIGINT[])",
        "CAST([[1],[2]] AS BIGINT[][])",
        "CAST([1,NULL] AS BIGINT[])",
        "CAST([1,2] AS VARCHAR[])",
        "CAST([NULL] AS DATE[])",
        "CAST(['1','bad'] AS BIGINT[])",
        "CAST([1,'bad'] AS BIGINT[])",
        "CAST([1.9] AS BIGINT[])",
        "CAST([-1] AS BIGINT[])",
        "TYPEOF(CAST(['1','2'] AS DATE[]))",
        "TYPEOF(CAST([] AS INT[]))",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn unsigned_if_and_iif_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "IF(TRUE, 0, HASH(1))",
        "IF(FALSE, 0, HASH(1))",
        "IF(TRUE, HASH(1), 0)",
        "IIF(TRUE, 0, HASH(1))",
        "IF(TRUE, 1.5, HASH(1))",
        "IF(TRUE, HASH(1), 1.5)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn interval_before_temporal_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "INTERVAL '1 day' + DATE '2020-01-01'",
        "INTERVAL '1 month 2 hours' + TIMESTAMP '2020-01-31 12:00:00'",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
    assert!(adapter.evaluate_expression("INTERVAL '1 day'", &data).is_err());
}

#[test]
fn datetrunc_alias_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "DATETRUNC('month', DATE '2020-05-17')",
        "DATETRUNC('week', DATE '2020-01-05')",
        "DATETRUNC('hour', TIMESTAMP '2020-01-01 12:34:56')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn list_reduce_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LIST_REDUCE([5], (x,y) -> x + y)",
        "LIST_REDUCE([1,2,3], (x,y) -> x + y)",
        "LIST_REDUCE([1,2,3], (x,y) -> x + y, 10)",
        "LIST_REDUCE([5], (x,y) -> x + y, 10)",
        "LIST_REDUCE([], (x,y) -> x + y, 10)",
        "LIST_REDUCE([1,2], (x,y) -> x + y, NULL)",
        "LIST_REDUCE([1,2], (x,y) -> x * y)",
        "LIST_REDUCE([1,NULL,3], (x,y) -> x + y)",
        "ARRAY_REDUCE([1,2], (x,y) -> x + y)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
    let expression = "LIST_REDUCE([], (x,y) -> x + y)";
    assert!(adapter.evaluate_expression(expression, &data).is_err());
    assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err());
}

#[test]
fn strptime_iso_date_format_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["STRPTIME('2020-06-15', '%F')", "TRY_STRPTIME('2020-06-15', '%F')"] {
        let native = engine
            .execute_sql(&format!("SELECT CAST({expression} AS VARCHAR) AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        let ours = match adapter.evaluate_expression(expression, &data).expect(expression) {
            AdapterValue::DateTime(text) => text,
            other => panic!("{expression} produced {other:?}"),
        };
        assert!(native.starts_with("2020-06-15 00:00:00"), "{expression}: {native}");
        assert!(ours.starts_with("2020-06-15 00:00:00"), "{expression}: {ours}");
    }
}


#[test]
fn list_lambda_typeof_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "TYPEOF(LIST_TRANSFORM([1,2], x -> x * 2))",
        "TYPEOF(LIST_FILTER([1,2], x -> x > 1))",
        "TYPEOF(LIST_REDUCE([1,2], (x,y) -> x + y))",
        "TYPEOF(LIST_REDUCE([1.5,2.5], (x,y) -> x + y))",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn additional_aggregates_use_validation_context() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::adapters::validation_adapter::ValidationContext;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut context = ValidationContext::new();
    context.set_aggregate("ARRAY_AGG(x)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)]));
    context.set_aggregate("STRING_AGG(x, ',')", AdapterValue::String("1,2".to_string()));
    context.set_aggregate("BOOL_AND(x)", AdapterValue::Boolean(true));
    context.set_aggregate("PRODUCT(x)", AdapterValue::Integer(24));
    context.set_aggregate("LIST(x)", AdapterValue::List(vec![AdapterValue::Integer(3)]));
    context.set_aggregate("ANY_VALUE(x)", AdapterValue::Integer(7));
    context.set_aggregate("ARBITRARY(x)", AdapterValue::Integer(7));
    context.set_aggregate("COUNTIF(x)", AdapterValue::Integer(2));
    context.set_aggregate("FSUM(x)", AdapterValue::Float(1.5));
    context.set_aggregate("KAHAN_SUM(x)", AdapterValue::Float(1.5));
    context.set_aggregate("SUMKAHAN(x)", AdapterValue::Float(1.5));
    context.set_aggregate("ARG_MAX_NULL(x, y)", AdapterValue::Integer(1));
    context.set_aggregate("COUNT_STAR()", AdapterValue::Integer(3));
    context.set_aggregate("COVAR_POP(x, y)", AdapterValue::Float(0.5));
    context.set_aggregate("FAVG(x)", AdapterValue::Float(1.5));
    context.set_aggregate("MEAN(x)", AdapterValue::Float(1.5));
    context.set_aggregate("PERCENTILE_CONT(x, 0.5)", AdapterValue::Float(2.5));
    context.set_aggregate("STDDEV_POP(x)", AdapterValue::Float(1.0));
    context.set_aggregate("VAR_SAMP(x)", AdapterValue::Float(1.0));
    context.set_aggregate("SEM(x)", AdapterValue::Float(0.5));
    context.set_aggregate("COUNT_BIG(x)", AdapterValue::Integer(3));
    context.set_aggregate("ARG_MIN(x, y)", AdapterValue::Integer(1));
    context.set_aggregate("JSON_GROUP_ARRAY(x)", AdapterValue::String("[1,2]".to_string()));
    context.set_aggregate("JSON_GROUP_OBJECT(x, y)", AdapterValue::String("{\"a\":1}".to_string()));
    context.set_aggregate("BIT_AND(x)", AdapterValue::Integer(4));
    context.set_aggregate("BIT_OR(x)", AdapterValue::Integer(7));
    context.set_aggregate("BIT_XOR(x)", AdapterValue::Integer(3));
    context.set_aggregate("SKEWNESS(x)", AdapterValue::Float(0.5));
    context.set_aggregate("KURTOSIS(x)", AdapterValue::Float(1.5));
    context.set_aggregate("APPROX_QUANTILE(x, 0.5)", AdapterValue::Float(2.5));
    context.set_aggregate("COUNT_IF(x)", AdapterValue::Integer(2));
    context.set_aggregate("FIRST(x)", AdapterValue::Integer(1));
    context.set_aggregate("LAST(x)", AdapterValue::Integer(9));
    context.set_aggregate("EVERY(x)", AdapterValue::Boolean(true));
    for (expression, expected) in [
        ("ARRAY_AGG(x)", AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("STRING_AGG(x, ',')", AdapterValue::String("1,2".to_string())),
        ("BOOL_AND(x)", AdapterValue::Boolean(true)),
        ("PRODUCT(x)", AdapterValue::Integer(24)),
        ("LIST(x)", AdapterValue::List(vec![AdapterValue::Integer(3)])),
        ("ANY_VALUE(x)", AdapterValue::Integer(7)),
        ("ARBITRARY(x)", AdapterValue::Integer(7)),
        ("COUNTIF(x)", AdapterValue::Integer(2)),
        ("FSUM(x)", AdapterValue::Float(1.5)),
        ("KAHAN_SUM(x)", AdapterValue::Float(1.5)),
        ("SUMKAHAN(x)", AdapterValue::Float(1.5)),
        ("ARG_MAX_NULL(x, y)", AdapterValue::Integer(1)),
        ("COUNT_STAR()", AdapterValue::Integer(3)),
        ("COVAR_POP(x, y)", AdapterValue::Float(0.5)),
        ("FAVG(x)", AdapterValue::Float(1.5)),
        ("MEAN(x)", AdapterValue::Float(1.5)),
        ("PERCENTILE_CONT(x, 0.5)", AdapterValue::Float(2.5)),
        ("STDDEV_POP(x)", AdapterValue::Float(1.0)),
        ("VAR_SAMP(x)", AdapterValue::Float(1.0)),
        ("SEM(x)", AdapterValue::Float(0.5)),
        ("COUNT_BIG(x)", AdapterValue::Integer(3)),
        ("ARG_MIN(x, y)", AdapterValue::Integer(1)),
        ("JSON_GROUP_ARRAY(x)", AdapterValue::String("[1,2]".to_string())),
        ("JSON_GROUP_OBJECT(x, y)", AdapterValue::String("{\"a\":1}".to_string())),
        ("BIT_AND(x)", AdapterValue::Integer(4)),
        ("BIT_OR(x)", AdapterValue::Integer(7)),
        ("BIT_XOR(x)", AdapterValue::Integer(3)),
        ("SKEWNESS(x)", AdapterValue::Float(0.5)),
        ("KURTOSIS(x)", AdapterValue::Float(1.5)),
        ("APPROX_QUANTILE(x, 0.5)", AdapterValue::Float(2.5)),
        ("COUNT_IF(x)", AdapterValue::Integer(2)),
        ("FIRST(x)", AdapterValue::Integer(1)),
        ("LAST(x)", AdapterValue::Integer(9)),
        ("EVERY(x)", AdapterValue::Boolean(true)),
    ] {
        assert_eq!(
            adapter.evaluate_expression_with_context(expression, &data, &context).expect(expression),
            expected,
            "{expression}"
        );
    }
}

#[test]
fn unsigned_text_equality_fails_like_native() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "HASH(1) = CAST(HASH(1) AS VARCHAR)",
        "CAST(HASH(1) AS VARCHAR) = HASH(1)",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
}

#[test]
fn integer_functions_coerce_numeric_text() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "GCD('12',18)",
        "LCM('4','6')",
        "BIT_COUNT('7')",
        "XOR('5','3')",
        "FACTORIAL('5')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn string_list_lambdas_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LIST_TRANSFORM(['a','b'], x -> UPPER(x))",
        "LIST_FILTER(['a','bb','c'], x -> LENGTH(x) > 1)",
        "LIST_REDUCE(['a','b','c'], (x,y) -> x || y)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
}

#[test]
fn aggregates_without_context_fail_closed() {
    use seaglass_sql::adapters::ValidationAdapter;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["ARRAY_AGG(x)", "COUNT_IF(x)", "BIT_AND(x)", "SKEWNESS(x)"] {
        let error = adapter.evaluate_expression(expression, &data).expect_err(expression).to_string();
        assert!(error.contains("Aggregate expressions require a ValidationContext"), "{expression}: {error}");
    }
}

#[test]
fn strptime_trailing_zone_names_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, prefix) in [
        ("STRPTIME('2020-06-15 12:34:56 UTC','%Y-%m-%d %H:%M:%S %Z')", "2020-06-15 12:34:56"),
        ("STRPTIME('2020-06-15 12:34:56 PST','%Y-%m-%d %H:%M:%S %Z')", "2020-06-15 12:34:56"),
        ("STRPTIME('2020-06-15 12:34:56','%Y-%m-%d %H:%M:%S %Z')", "2020-06-15 12:34:56"),
        ("STRPTIME('2020-06-15 UTC','%Y-%m-%d %Z')", "2020-06-15 00:00:00"),
    ] {
        let ours = match adapter.evaluate_expression(expression, &data).expect(expression) {
            AdapterValue::DateTime(text) => text,
            other => panic!("{expression} produced {other:?}"),
        };
        assert!(ours.starts_with(prefix), "{expression}: {ours}");
        let native = engine
            .execute_sql(&format!("SELECT CAST({expression} AS VARCHAR) AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        assert!(native.starts_with(prefix), "{expression}: {native}");
    }
}

#[test]
fn nullif_preserves_unsigned_widths() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "NULLIF(HASH(1), 0)",
        "NULLIF(HASH(1), -1)",
        "NULLIF(MD5_NUMBER('a'), 0)",
        "NULLIF(HASH(1), HASH(1))",
        "NULLIF(HASH(1), 1.5)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let sql = format!("SELECT {wrapped} AS v");
        let expected = engine
            .execute_sql(&sql)
            .expect(&sql)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            expected.map_or(AdapterValue::Null, AdapterValue::String),
            "{expression}"
        );
    }
    for (expression, expected) in [
        ("NULLIF(HASH(1), 0)", "UBIGINT"),
        ("NULLIF(MD5_NUMBER('a'), 0)", "UHUGEINT"),
        ("NULLIF(HASH(1), -1)", "UBIGINT"),
        ("NULLIF(HASH(1), 1.5)", "DOUBLE"),
    ] {
        let wrapped = format!("CAST(TYPEOF({expression}) AS VARCHAR)");
        let native = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .expect("one value")
            .to_string();
        assert_eq!(native, expected, "{expression}");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected.to_string()),
            "{expression}"
        );
    }
}

#[test]
fn nullif_promotes_non_equal_results() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["NULLIF(1, 1.2)", "NULLIF(1, 2)", "NULLIF(1.5, 2)"] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn date_trunc_rejects_plural_units_like_native() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for unit in ["millennia", "centuries", "decades", "quarters", "weeks", "days", "hours", "minutes", "seconds"] {
        let expression = format!("DATE_TRUNC('{unit}', TIMESTAMP '2020-05-17 12:34:56')");
        let ours = adapter.evaluate_expression(&expression, &data).expect_err(&expression).to_string();
        let native = engine.execute_sql(&format!("SELECT {expression}")).expect_err(&expression).to_string();
        assert!(ours.contains("expected millennium, century"), "{unit}: {ours}");
        assert!(native.contains("expected millennium, century"), "{unit}: {native}");
    }
}

#[test]
fn date_part_plural_units_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "DATE_PART('millennia', DATE '2020-05-17')",
        "DATE_PART('milliseconds', TIMESTAMP '2020-05-17 12:34:56.789')",
        "DATE_PART('microseconds', TIMESTAMP '2020-05-17 12:34:56.789123')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
    for unit in ["years", "days", "months", "hours", "minutes", "seconds", "weeks", "quarters", "centuries", "decades", "epochs"] {
        let expression = format!("DATE_PART('{unit}', DATE '2020-05-17')");
        assert!(adapter.evaluate_expression(&expression, &data).is_err(), "{unit}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{unit}");
    }
}

#[test]
fn date_part_aliases_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for unit in ["yr", "y", "mon", "m", "d", "dayofmonth", "w", "weekofyear", "h", "hr", "min", "s", "sec", "ms", "msec", "us", "usec", "isoweekday", "dayofweek"] {
        let expression = format!("DATE_PART('{unit}', TIMESTAMP '2020-05-17 12:34:56.789123')");
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(unit)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{unit}"
        );
    }
}

#[test]
fn date_trunc_aliases_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for unit in ["yr", "y", "mon", "d", "dayofmonth", "w", "weekofyear", "hr", "h", "min", "s", "sec", "ms", "msec", "us", "usec"] {
        let expression = format!("DATE_TRUNC('{unit}', TIMESTAMP '2020-05-17 12:34:56.789123')");
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(unit)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{unit}"
        );
    }
}

#[test]
fn two_argument_date_add_and_sub_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "DATE_ADD(DATE '2020-01-01', INTERVAL '1 day')",
        "DATE_SUB(DATE '2020-01-01', INTERVAL '1 day')",
        "DATE_ADD(TIMESTAMP '2020-01-01', INTERVAL '2 hours')",
        "DATE_ADD(TIMESTAMP '2020-01-01 12:34:56.789123', INTERVAL '1 second')",
        "DATE_SUB(TIMESTAMP '2020-01-01 12:34:56.789123', INTERVAL '1 millisecond')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn dateadd_preserves_microseconds() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "DATEADD('day', 1, TIMESTAMP '2020-01-01 12:34:56.789123')",
        "DATEADD('hour', 1, TIMESTAMP '2020-01-01 12:34:56.789123')",
        "DATEADD('second', 1, TIMESTAMP '2020-01-01 12:34:56.789123')",
        "DATEADD('millisecond', 1, TIMESTAMP '2020-01-01 12:34:56.789123')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn dateadd_bare_identifier_units_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "DATEADD(day, 1, DATE '2020-01-01')",
        "TIMESTAMPADD(day, 1, DATE '2020-01-01')",
        "TIMESTAMPADD(hour, 2, TIMESTAMP '2020-01-01 00:00:00')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
    let expression = "TIMESTAMPADD(SQL_TSI_DAY, 1, DATE '2020-01-01')";
    let ours = adapter.evaluate_expression(expression, &data).expect_err(expression).to_string();
    let native = engine.execute_sql(&format!("SELECT {expression}")).expect_err(expression).to_string();
    assert!(ours.contains("expected day, week, hour"), "{ours}");
    assert!(native.contains("expected day, week, hour"), "{native}");
}

#[test]
fn date_part_bare_identifier_parts_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "DATE_PART(day, DATE '2020-05-17')",
        "DATEPART(month, DATE '2020-05-17')",
        "DATE_PART(isodow, DATE '2020-05-17')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn date_trunc_bare_units_fail_like_native() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "DATE_TRUNC(day, TIMESTAMP '2020-05-17 12:34:56')",
        "DATETRUNC(day, TIMESTAMP '2020-05-17 12:34:56')",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
}

#[test]
fn list_aggregate_named_reducers_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for name in ["sum", "avg", "min", "max", "count", "product", "any_value", "first", "last", "stddev_samp", "stddev_pop", "variance", "var_pop", "list", "string_agg"] {
        let expression = format!("LIST_AGGREGATE([1,2,3], '{name}')");
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(name)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{name}"
        );
    }
}

#[test]
fn date_trunc_plural_millisecond_and_microsecond_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for unit in ["milliseconds", "microseconds"] {
        let expression = format!("DATE_TRUNC('{unit}', TIMESTAMP '2020-05-17 12:34:56.789123')");
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(unit)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{unit}"
        );
    }
}

#[test]
fn date_part_unsupported_units_match_native() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("DATE_PART('foo', DATE '2020-01-01')", "DATE_PART part 'foo' is not supported"),
        ("DATE_PART('YeArS', DATE '2020-01-01')", "DATE_PART part 'years' is not supported"),
        ("DATEPART('bad', DATE '2020-01-01')", "DATE_PART part 'bad' is not supported"),
    ] {
        let ours = adapter.evaluate_expression(expression, &data).expect_err(expression).to_string();
        let native = engine.execute_sql(&format!("SELECT {expression}")).expect_err(expression).to_string();
        assert!(ours.contains(expected), "{expression}: {ours}");
        assert!(native.contains(expected), "{expression}: {native}");
    }
}

#[test]
fn time_dateadd_wrapping_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "DATEADD('microsecond', 1, TIME '23:59:59.999999')",
        "DATEADD('second', -1, TIME '00:00:00')",
        "DATEADD('hour', -1, TIME '00:30:00')",
        "DATEADD('nanosecond', -500, TIME '00:00:00')",
        "DATEADD('millisecond', -1, TIME '00:00:00')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn strftime_time_values_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "STRFTIME(TIME '12:34:56', '%H:%M:%S')",
        "STRFTIME(TIME '12:34:56.789', '%H:%M:%S.%f')",
        "DATE_FORMAT(TIME '12:34:56', '%H:%i:%s')",
        "TIME_FORMAT(TIME '12:34:56', '%H:%i:%s')",
        "TO_CHAR(TIME '12:34:56', 'HH24:MI:SS')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn sec_to_time_bounds_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["SEC_TO_TIME(1)", "SEC_TO_TIME(3661)", "SEC_TO_TIME(86399)"] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
    for expression in ["SEC_TO_TIME(-1)", "SEC_TO_TIME(-0.5)", "SEC_TO_TIME(86400)"] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
}

#[test]
fn sec_to_time_fractional_text_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["SEC_TO_TIME(0.5)", "SEC_TO_TIME(0.0005)", "SEC_TO_TIME(0.0000005)", "SEC_TO_TIME(86399.9999999)"] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn time_to_sec_nanoseconds_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "TIME_TO_SEC(TIME '12:30:45.0000005')",
        "TIME_TO_SEC(TIME '12:30:45.123456789')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn dateadd_nanoseconds_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "DATEADD('nanosecond', 1500, TIME '00:00:00')",
        "DATEADD('nanosecond', -500, TIME '00:00:00')",
        "DATEADD('nanosecond', 1500, TIMESTAMP '2024-01-01 00:00:00')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn iff_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["IFF(TRUE, 1, 2)", "IFF(FALSE, 1, 2)", "IFF(NULL, 1, 2)", "IFF(1, 'yes', 'no')"] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn abs_minimum_integer_reports_the_native_error() {
    use seaglass_sql::adapters::ValidationAdapter;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let error = adapter
        .evaluate_expression("ABS(-9223372036854775808)", &data)
        .expect_err("ABS must reject the minimum signed integer");
    assert!(
        error.to_string().contains("ABS cannot represent the minimum signed integer"),
        "{error}"
    );
}

#[test]
fn cast_timestamp_offsets_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for text in [
        "2024-01-01 12:00:00+02",
        "2024-01-01T12:00:00Z",
        "2024-01-01 12:00:00+02:30",
        "2024-01-01 12:00:00-05",
    ] {
        let expression = format!("CAST('{text}' AS TIMESTAMP)");
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(text)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{text}"
        );
    }
    assert!(adapter
        .evaluate_expression("CAST('2024-01-01 12:00:00+0530' AS TIMESTAMP)", &data)
        .is_err());
}

#[test]
fn date_and_time_conversions_accept_offsets_like_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "CAST('2024-01-01T12:00:00+02' AS DATE)",
        "CAST('2024-01-01 12:00:00+02' AS TIME)",
        "CAST('2024-01-01T12:00:00Z' AS TIME)",
        "TO_DATE('2024-01-01T12:00:00+02')",
        "TO_TIME('2024-01-01 12:00:00+02')",
        "TO_TIME('12:00:00+02')",
        "TO_TIME('12:00:00Z')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
    assert!(adapter
        .evaluate_expression("TO_TIMESTAMP('2024-01-01 12:00:00+02')", &data)
        .is_err());
}

#[test]
fn hex_decoding_rejects_unicode_without_panicking() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["UNHEX('aéx')", "FROM_HEX('a🙂x')", "UNHEX('é')", "FROM_HEX('0g')"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::EvaluationError(message)) if message.contains("requires hexadecimal text")), "{expression}");
    }
    for (expression, expected) in [
        ("UNHEX('f')", "\u{f}"),
        ("FROM_HEX('F61')", "\u{f}a"),
        ("UNHEX('c3a9')", "é"),
        ("FROM_HEX('')", ""),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::String(expected.to_string()), "{expression}");
    }
}

#[test]
fn substring_index_count_types_match_native_before_null_propagation() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for arguments in [
        "'a,b,c', ',', TRUE",
        "'a,b,c', ',', 1.5",
        "'a,b,c', ',', '2'",
        "NULL, '', TRUE",
        "NULL, '', 1.5",
        "NULL, '', '2'",
        "123, ',', NULL",
        "NULL, '', MD5_NUMBER('a')",
    ] {
        let expression = format!("SUBSTRING_INDEX({arguments})");
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "SQL: {expression}");
        assert!(adapter.evaluate_expression(&expression, &data).is_err(), "rule: {expression}");
    }
    for (arguments, expected) in [
        ("'a,b,c', ',', (HASH(1) & 0) | 2", Some("a,b")),
        ("'a,b,c', ',', (MD5_NUMBER('a') & 0) | 2", Some("a,b")),
        ("'a,b,c', ',', NULL", None),
        ("NULL, ',', 2", None),
        ("'a,b,c', '', 2", Some("")),
    ] {
        let expression = format!("SUBSTRING_INDEX({arguments})");
        let result = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        assert_eq!(result.column("v").expect("v").str().expect("text").get(0), expected, "SQL: {expression}");
        let expected_rule = expected.map_or(AdapterValue::Null, |value| AdapterValue::String(value.to_string()));
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect(&expression), expected_rule, "rule: {expression}");
    }
}

#[test]
fn mysql_style_scalar_functions_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "LCASE('ABC')",
        "UCASE('abc')",
        "NCHAR(65)",
        "REPLICATE('ab', 2)",
        "STR_TO_DATE('2024-01-01', '%Y-%m-%d')",
        "SUBSTRING_INDEX('a.b.c', '.', 2)",
        "SUBSTRING_INDEX('a.b.c', '.', -2)",
        "SUBSTRING_INDEX('a.b.c', '.', 9)",
        "SUBSTRING_INDEX('a.b.c', '', 2)",
        "SUBSTRING_INDEX('a.b.c', '.', 0)",
        "SUBSTRING_INDEX('ééé', 'éé', 1)",
        "SUBSTRING_INDEX('ééé', 'éé', -1)",
        "SUBSTRING_INDEX('ééé', 'éé', -2)",
        "SUBSTRING_INDEX('🙂🙂🙂🙂🙂', '🙂🙂', -2)",
        "SUBSTRING_INDEX('a::b::', '::', -1)",
        "SUBSTRING_INDEX('a.b.c', '.', -9223372036854775808)",
        "REGEXP_INSTR('abc', 'b')",
        "REGEXP_INSTR('abc', 'z')",
        "REGEXP_INSTR('éa', 'a')",
        "REGEXP_INSTR('abc', '')",
        "REGEXP_EXTRACT('abc123', '([0-9]+)', 1)",
        "REGEXP_EXTRACT('abc123', '([a-z]+)([0-9]+)', 2)",
        "REGEXP_EXTRACT('abc123', '([0-9]+)', 0)",
        "REGEXP_REPLACE('abc', '', '-')",
        "REGEXP_REPLACE('abc', 'a*', '-')",
        "REGEXP_REPLACE('abc', '(a)|(b)', '[$1$2]')",
        "REGEXP_REPLACE('abc', 'b', '$0$0')",
        "FORMAT('{}', -0.0)",
        "FORMAT('{:f}', 1e20)",
        "FORMAT('{:,}', 1e20)",
        "FORMAT('{}', 1e-7)",
        "UNIX_TIMESTAMP(TIMESTAMP '2024-01-01 00:00:00.5')",
        "UNIX_TIMESTAMP(DATE '2024-01-01')",
        "IS_ALPHA('abc')",
        "IS_ALPHA('a1')",
        "IS_ALPHA(NULL)",
        "IS_ALPHA(123)",
        "IS_ALPHANUMERIC('a1')",
        "IS_ALPHANUMERIC('a-')",
        "IS_EMAIL('a@b.com')",
        "IS_EMAIL('bad')",
        "IS_PHONE('(555) 123-4567')",
        "IS_PHONE('+15550100')",
        "IS_PHONE('+1 555 0100')",
        "IS_URL('https://a.b')",
        "IS_URL('ftp://x')",
        "IS_URL('not a url')",
        "IS_UUID('550e8400-e29b-41d4-a716-446655440000')",
        "IS_UUID('not-a-uuid')",
        "SEC_TO_TIME(TRUE)",
        "SEC_TO_TIME('60')",
        "SEC_TO_TIME('1e3')",
        "SEC_TO_TIME(1.9)",
        "FROM_HEX('f')",
        "FROM_HEX('0')",
        "FROM_HEX('616263')",
        "TO_HEX(TRUE)",
        "BIN(TRUE)",
        "TO_HEX(1.5)",
        "BIN(1.5)",
        "TO_HEX(DATE '2024-01-01')",
        "TO_HEX(TIMESTAMP '2024-01-01 00:00:00')",
        "URL_ENCODE(TRUE)",
        "TO_BASE64(TRUE)",
        "MD5(TRUE)",
        "SHA256(1.5)",
        "TO_BASE64(TIME '12:34:56.5')",
        "URL_ENCODE(TIME '12:34:56.5')",
        "MD5(TIME '12:34:56.5')",
        "NFC_NORMALIZE(TIME '12:34:56.5')",
        "STRIP_ACCENTS(TIME '12:34:56.5')",
        "CONCAT('', TIME '12:34:56.5')",
        "CONCAT_WS('-', 'x', TIME '12:34:56.5')",
        "LIST_JOIN([TIME '12:34:56.5'], ',')",
        "LIST_STRING_AGG([TIME '12:34:56.5'])",
        "LIST_AGGREGATE([TIME '12:34:56.5'], 'string_agg')",
        "LIST_JOIN([NULL], ',', TIME '12:34:56.5')",
        "COALESCE(NULL, TIME '12:34:56.5')",
        "NVL(NULL, TIME '12:34:56.5')",
        "GREATEST(TIME '12:00:00', TIME '13:00:00.5')",
        "LEAST(TIME '12:00:00', TIME '13:00:00.5')",
        "GREATEST(NULL, TIME '12:00:00.5')",
        "COALESCE(TIME '12:00:00', TIME '13:00:00.5')",
        "TIME '12:00:00' < TIME '13:00:00.5'",
        "COALESCE(TIME '12:00:00.5', 'x')",
        "COALESCE(TIME '12:00:00.5', 1)",
        "COALESCE(TIME '12:00:00.5', 1.5)",
        "IF(TRUE, TIME '12:00:00.5', 1)",
        "IF(FALSE, TIME '12:00:00.5', 1)",
        "IFF(TRUE, TIME '12:00:00.5', 1)",
        "CASE WHEN TRUE THEN TIME '12:00:00.5' ELSE 1 END",
        "CASE WHEN FALSE THEN TIME '12:00:00.5' ELSE 1 END",
        "CASE WHEN TRUE THEN TIME '12:00:00.5' ELSE 1.5 END",
        "CASE WHEN TRUE THEN TIME '12:00:00.5' ELSE 'x' END",
        "IF(1 = 1, TIME '12:00:00.5', 1)",
        "IF(1 = 0, TIME '12:00:00.5', 1)",
        "CASE WHEN 1 = 1 THEN TIME '12:00:00.5' ELSE 1 END",
        "CASE WHEN 1 = 0 THEN TIME '12:00:00.5' ELSE 1 END",
        "IF(NOT FALSE, TIME '12:00:00.5', 1)",
        "CASE WHEN NOT FALSE THEN TIME '12:00:00.5' ELSE 1 END",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn array_binary_and_timezone_functions_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "ARRAY_REPEAT('a', 3)",
        "ARRAY_REPEAT('a', 0)",
        "ARRAY_REPEAT(NULL, 2)",
        "ARRAY_REPEAT([1, 2], 2)",
        "FROM_BINARY('01100001')",
        "FROM_BINARY('1100001')",
        "FROM_BINARY('100000101100010')",
        "FROM_BINARY('101100001')",
        "FROM_BINARY('1100001110101001')",
        "FROM_BINARY('')",
        "UNBIN('01100001')",
        "LIST_TO_ARRAY([1, 2], 2)",
        "ARRAY_TO_LIST(LIST_TO_ARRAY([1, 2], 2))",
        "LIST_PREPEND(1, [2, 3])",
        "LIST_PREPEND(NULL, [2, 3])",
        "LIST_PREPEND(1, NULL)",
        "TIMEZONE('UTC', TIMESTAMP '2024-01-01 12:00:00')",
        "TIMEZONE('utc', DATE '2024-01-01')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
    assert!(matches!(
        adapter.evaluate_expression("ARRAY_TO_LIST(NULL)", &data),
        Ok(AdapterValue::Null)
    ));
    for expression in [
        "ARRAY_REPEAT('a', -1)",
        "FROM_BINARY('abc')",
        "FROM_BINARY('01100001é')",
        "UNBIN('🙂')",
        "FROM_BINARY('11111111')",
        "LIST_TO_ARRAY([1, 2], 3)",
        "TIMEZONE('America/New_York', TIMESTAMP '2024-01-01 12:00:00')",
        "TIMEZONE('UTC', TIME '12:00:00')",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(
            engine
                .execute_sql(&format!("SELECT CAST({expression} AS VARCHAR)"))
                .is_err(),
            "{expression}"
        );
    }
}

#[test]
fn timezone_components_and_to_string_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "TIMEZONE_HOUR(TIMESTAMP '2024-01-01 12:00:00')",
        "TIMEZONE_MINUTE(TIMESTAMP '2024-01-01 12:00:00')",
        "TO_STRING(TIMESTAMP '2024-01-01 12:00:00.5')",
        "TO_STRING(DATE '2024-01-01')",
        "TO_STRING(TIME '12:00:00.5')",
        "TO_STRING(1.5)",
        "TO_STRING(TRUE)",
        "TO_STRING(NULL)",
        "WEEKOFYEAR(DATE '2024-01-03')",
        "ISOWEEK(DATE '2024-01-03')",
        "ISOWEEK(DATE '2023-01-01')",
        "ISOWEEK(TIMESTAMP '2024-01-03 12:00:00')",
        "YEARWEEK(DATE '2024-01-03')",
        "YEARWEEK(TIMESTAMP '2024-01-03 12:00:00')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        let actual = match adapter.evaluate_expression(&wrapped, &data).expect(&wrapped) {
            AdapterValue::String(text) => Some(text),
            AdapterValue::Null => None,
            other => panic!("{expression}: unexpected {other:?}"),
        };
        assert_eq!(actual, expected, "{expression}");
    }
    for expression in [
        "TO_STRING(['a', 'b'])",
        "TO_STRING([1, 2])",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
    for expression in [
        "TIMEZONE_HOUR('abc')",
        "TIMEZONE_HOUR(DATE '2024-01-01')",
        "TIMEZONE_MINUTE(TIME '12:00:00')",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
}

#[test]
fn list_text_quoting_matches_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "STRING_SPLIT_REGEX('a1b2', '[0-9]')",
        "CAST(['a', '', 'it''s', 'a,b', '[x]', ' a ', 'NULL', 'a.b'] AS VARCHAR)",
        r#"CAST(['a\b', 'it''s\path', '\', 'é🙂\'''] AS VARCHAR)"#,
        "CAST([MD5_NUMBER('a'), NULL] AS VARCHAR)",
        "CAST([[MD5_NUMBER('a')], []] AS VARCHAR)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
}

#[test]
fn charindex_and_timestampdiff_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "CHARINDEX('b', 'abc')",
        "CHARINDEX('z', 'abc')",
        "CHARINDEX(NULL, 'abc')",
        "TIMESTAMPDIFF('day', DATE '2024-01-01', DATE '2024-01-03')",
        "TIMESTAMPDIFF('hour', TIMESTAMP '2024-01-01 00:00:00', TIMESTAMP '2024-01-01 05:30:00')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        let actual = match adapter.evaluate_expression(&wrapped, &data).expect(&wrapped) {
            AdapterValue::String(text) => Some(text),
            AdapterValue::Null => None,
            other => panic!("{expression}: unexpected {other:?}"),
        };
        assert_eq!(actual, expected, "{expression}");
    }
}

#[test]
fn blob_casts_and_unsupported_try_cast_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "CAST(CAST('x' AS BLOB) AS VARCHAR)",
        "CAST(CAST('abc' AS BLOB) AS VARCHAR)",
        "TRY_CAST('x' AS BLOB)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        let actual = match adapter.evaluate_expression(&wrapped, &data).expect(&wrapped) {
            AdapterValue::String(text) => Some(text),
            AdapterValue::Null => None,
            other => panic!("{expression}: unexpected {other:?}"),
        };
        assert_eq!(actual, expected, "{expression}");
    }
    for expression in ["TRY_CAST('x' AS UUID)", "TRY_CAST('x' AS JSON)"] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
    assert_eq!(
        adapter.evaluate_expression("TRY_CAST('x' AS INTEGER)", &data).expect("try cast"),
        AdapterValue::Null
    );
}

#[test]
fn additional_validation_aliases_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "ACOSH(2)",
        "ASINH(1)",
        "ATANH(0.5)",
        "BYTE_LENGTH('abc')",
        "CHARACTER_LENGTH('abc')",
        "CEILING(1.2)",
        "GREATEST_COMMON_DIVISOR(12, 18)",
        "LEAST_COMMON_MULTIPLE(4, 6)",
        "IS_NULL(NULL)",
        "IS_NULL(1)",
        "IS_NOT_NULL(1)",
        "IS_NOT_NULL(NULL)",
        "SUBSTRING_GRAPHEME('abc', 1, 1)",
        "SUBSTRING_GRAPHEME('abc', 2)",
        "SUBSTRING_GRAPHEME('abc', 0, 1)",
        "SUBSTRING_GRAPHEME('abc', -1, 1)",
        "SUBSTRING_GRAPHEME('abc', 2, 99)",
        "SUBSTRING_GRAPHEME('abc', 2, 0)",
        "SUBSTRING_GRAPHEME('é😊a', 2, 1)",
        "SUBSTRING_GRAPHEME('abcdef', 4, -2)",
        "SUBSTRING_GRAPHEME('abc', 3, -1)",
        "SUBSTRING_GRAPHEME('abc', 1, -1)",
        "SUBSTRING_GRAPHEME('abcdef', -2, -1)",
        "APPLY([1, 2], x -> x + 1)",
        "FILTER([1, 2, 3], x -> x > 1)",
        "REDUCE([1, 2], (x, y) -> x + y)",
        "LIST_REDUCE([1, 2], (x, y) -> x + y)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string);
        let actual = match adapter.evaluate_expression(&wrapped, &data).expect(&wrapped) {
            AdapterValue::String(text) => Some(text),
            AdapterValue::Null => None,
            other => panic!("{expression}: unexpected {other:?}"),
        };
        assert_eq!(actual, expected, "{expression}");
    }
}

#[test]
fn typed_columns_recent_functions_match_native() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let mut engine = seaglass_sql::engine::create_engine();
    let s = Series::new("s".into(), ["Hello World", "", "abc"]);
    let n = Series::new("n".into(), [Some(12i64), None, Some(-7)]);
    let x = Series::new("x".into(), [Some(2.5f64), None, Some(-1.25)]);
    let flag = Series::new("b".into(), [Some(true), None, Some(false)]);
    let d = Series::new("d".into(), &[Some(19723i32), None, Some(19724)])
        .cast(&DataType::Date)
        .expect("date");
    let ts = Series::new(
        "ts".into(),
        &[Some(1704067200000000i64), None, Some(1704153600500000)],
    )
    .cast(&DataType::Datetime(TimeUnit::Microseconds, None))
    .expect("timestamp");
    let frame = DataFrame::new(
        3,
        vec![
            s.into_column(),
            n.into_column(),
            x.into_column(),
            flag.into_column(),
            d.into_column(),
            ts.into_column(),
        ],
    )
    .expect("frame");
    engine.register_table("t", &frame).expect("register");
    let adapter = ValidationAdapter::new();
    let ss = ["Hello World", "", "abc"];
    let nn = [Some(12i64), None, Some(-7)];
    let xx = [Some(2.5f64), None, Some(-1.25)];
    let bb = [Some(true), None, Some(false)];
    let dd = [Some("2024-01-01"), None, Some("2024-01-02")];
    let tt = [
        Some("2024-01-01 00:00:00"),
        None,
        Some("2024-01-02 00:00:00.5"),
    ];
    for expression in [
        "TO_STRING(ts)",
        "TO_STRING(n)",
        "TO_STRING(x)",
        "UNIX_TIMESTAMP(ts)",
        "DATE_PART('epoch', ts)",
        "TIMEZONE('UTC', ts)",
        "YEAR(d)",
        "WEEKOFYEAR(d)",
        "ISOWEEK(d)",
        "REGEXP_INSTR(s, 'l')",
        "SUBSTRING_INDEX(s, ' ', 1)",
        "IS_ALPHA(s)",
        "IS_ALPHANUMERIC(s)",
        "SUBSTRING_GRAPHEME(s, 2, 1)",
        "CHARINDEX('o', s)",
        "TIMESTAMPDIFF('day', d, DATE '2024-01-03')",
        "FORMAT('{:.2f}', x)",
        "ROUND(x, 3)",
        "TRUNC(x, 1)",
        "ABS(n)",
        "MD5(s)",
        "TO_BASE64(s)",
        "URL_ENCODE(s)",
        "DATE_TRUNC('day', d)",
        "LAST_DAY(d)",
        "STRFTIME(d, '%Y-%m-%d')",
        "DATEADD('day', 1, d)",
        "DATEDIFF('day', d, DATE '2024-01-03')",
        "DATE_PART('week', ts)",
        "TIME_BUCKET(INTERVAL 1 HOUR, ts)",
        "TIME_BUCKET(INTERVAL 1 MONTH, TIMESTAMP '2024-05-15 12:34:56')",
        "TIME_BUCKET(INTERVAL 1 YEAR, TIMESTAMP '2024-05-15 12:34:56')",
        "TIME_BUCKET(INTERVAL 1 WEEK, TIMESTAMP '2024-05-15 12:34:56')",
        "TIME_BUCKET(INTERVAL 90 MINUTE, TIMESTAMP '2024-05-15 12:34:56')",
        "TIME_BUCKET(INTERVAL 1 HOUR, TIMESTAMP '2024-05-15 12:34:56', TIMESTAMP '2024-05-15 00:07:00')",
        "EPOCH(d)",
        "JULIAN(d)",
        "FORMAT('{}', d)",
        "FORMAT('{}', ts)",
        "TO_STRING(d)",
        "DATE_FORMAT(d, '%Y-%m-%d')",
        "TIME_FORMAT(ts, '%H:%i:%s')",
        "TO_TIMESTAMP(n)",
        "TO_TIMESTAMP(x)",
        "TO_TIMESTAMP(ts)",
        "TO_TIMESTAMP(d)",
        "TO_TIMESTAMP(b)",
        "CAST(b AS VARCHAR)",
        "NOT b",
        "b AND TRUE",
        "TO_DATETIME(ts)",
        "TO_DATETIME(d)",
        "TO_TIME(d)",
        "TO_CHAR(d, 'YYYY-MM-DD')",
        "TO_HEX(d)",
        "TO_HEX(ts)",
        "TO_CHAR(ts, 'YYYY-MM-DD HH24:MI:SS')",
        "TO_DATE(d)",
        "TO_TIME(ts)",
        "FROM_UNIXTIME(ts)",
    ] {
        let sql = format!("CAST({expression} AS VARCHAR)");
        let native = engine
            .execute_sql(&format!("SELECT {sql} AS v FROM t"))
            .expect(expression);
        let native: Vec<Option<String>> = native
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .iter()
            .map(|value| value.map(String::from))
            .collect();
        for index in 0..3 {
            let row = std::collections::HashMap::from([
                ("s".to_string(), AdapterValue::String(ss[index].to_string())),
                (
                    "n".to_string(),
                    nn[index].map_or(AdapterValue::Null, AdapterValue::Integer),
                ),
                (
                    "x".to_string(),
                    xx[index].map_or(AdapterValue::Null, AdapterValue::Float),
                ),
                (
                    "b".to_string(),
                    bb[index].map_or(AdapterValue::Null, AdapterValue::Boolean),
                ),
                (
                    "d".to_string(),
                    dd[index].map_or(AdapterValue::Null, |value| AdapterValue::Date(value.to_string())),
                ),
                (
                    "ts".to_string(),
                    tt[index].map_or(AdapterValue::Null, |value| AdapterValue::DateTime(value.to_string())),
                ),
            ]);
            let actual = match adapter.evaluate_expression(&sql, &row) {
                Ok(AdapterValue::String(value)) => Some(value),
                Ok(AdapterValue::Null) => None,
                Ok(other) => panic!("{expression}: {other:?}"),
                Err(error) => Some(format!("ERR {error}")),
            };
            assert_eq!(actual, native[index], "{expression} row {index}");
        }
    }
}

#[test]
fn typed_time_column_functions_match_native() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let mut engine = seaglass_sql::engine::create_engine();
    let t = Series::new(
        "t".into(),
        &[Some(43_200_000_000_000_i64), None, Some(45_296_500_000_000)],
    )
    .cast(&DataType::Time)
    .expect("time");
    let frame = DataFrame::new(3, vec![t.into_column()]).expect("frame");
    engine.register_table("tbl", &frame).expect("register");
    let adapter = ValidationAdapter::new();
    let tt = [Some("12:00:00"), None, Some("12:34:56.5")];
    for expression in [
        "TIME_TO_SEC(t)",
        "DATE_PART('hour', t)",
        "STRFTIME(t, '%H:%M:%S')",
        "TO_STRING(t)",
        "DATE_PART('epoch', t)",
        "HOUR(t)",
        "SEC_TO_TIME(TIME_TO_SEC(t))",
        "TO_TIMESTAMP(t)",
        "FROM_UNIXTIME(t)",
        "TO_HEX(t)",
        "BIN(t)",
    ] {
        let sql = format!("CAST({expression} AS VARCHAR)");
        let native = engine
            .execute_sql(&format!("SELECT {sql} AS v FROM tbl"))
            .expect(expression);
        let native: Vec<Option<String>> = native
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .iter()
            .map(|value| value.map(String::from))
            .collect();
        for index in 0..3 {
            let row = std::collections::HashMap::from([(
                "t".to_string(),
                tt[index].map_or(AdapterValue::Null, |value| AdapterValue::Time(value.to_string())),
            )]);
            let actual = match adapter.evaluate_expression(&sql, &row) {
                Ok(AdapterValue::String(value)) => Some(value),
                Ok(AdapterValue::Null) => None,
                Ok(other) => Some(format!("{other:?}")),
                Err(error) => Some(format!("ERR {error}")),
            };
            assert_eq!(actual, native[index], "{expression} row {index}");
        }
    }
}

#[test]
fn to_datetime_rejects_numeric_inputs_like_native() {
    use seaglass_sql::adapters::ValidationAdapter;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "TO_DATETIME(19723)",
        "TO_DATETIME(1704067200.5)",
        "TO_DATETIME(TRUE)",
        "TO_DATETIME('1704067200')",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn make_time_constructor_edges_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "MAKE_TIME(12, 30, 60)",
        "MAKE_TIME(12.5, 30, 45)",
        "MAKE_TIME(12, 30, 45.5)",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
    for expression in ["MAKE_TIME(25, 0, 0)", "MAKE_TIME(24, 0, 0)", "MAKE_TIME(12, 60, 0)", "MAKE_TIME(12, 30, -1)"] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
}

#[test]
fn make_date_rejects_float_and_boolean_parts_like_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "MAKE_DATE(2024.9, 1.9, 1.9)",
        "MAKE_DATE(2024, 1.9, 1)",
        "MAKE_DATE(2024, 1, 1.9)",
        "MAKE_DATE(2024.0, 1, 1)",
        "MAKE_DATE(TRUE, 1, 1)",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
    assert_eq!(
        adapter
            .evaluate_expression("MAKE_DATE('2024', '1', '1')", &data)
            .expect("integer text is accepted"),
        AdapterValue::Date("2024-01-01".to_string())
    );
}

#[test]
fn make_timestamp_rejects_float_and_boolean_parts_like_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "MAKE_TIMESTAMP(2024.9, 1, 1, 0, 0, 0)",
        "MAKE_TIMESTAMP(TRUE, 1, 1, 0, 0, 0)",
        "MAKE_TIMESTAMP(2024, 1.9, 1, 0, 0, 0)",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
    assert_eq!(
        adapter
            .evaluate_expression("MAKE_TIMESTAMP('2024', '1', '1', '0', '0', '0')", &data)
            .expect("integer text is accepted"),
        AdapterValue::DateTime("2024-01-01 00:00:00".to_string())
    );
    assert_eq!(
        adapter
            .evaluate_expression("MAKE_TIMESTAMP(2024, 1, 1, 0, 0, 0.5)", &data)
            .expect("fractional seconds are accepted"),
        AdapterValue::DateTime("2024-01-01 00:00:00.5".to_string())
    );
}

#[test]
fn make_timestamp_bounds_and_second_rollover_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "MAKE_TIMESTAMP(2024, 1, 1, 0, 0, -1)",
        "MAKE_TIMESTAMP(2024, 1, 1, -1, 0, 0)",
        "MAKE_TIMESTAMP(2024, 1, 1, 0, -1, 0)",
        "MAKE_TIMESTAMP(2024, 1, 1, 24, 0, 0)",
        "MAKE_TIMESTAMP(2024, 1, 1, 0, 60, 0)",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
    assert_eq!(
        adapter
            .evaluate_expression("MAKE_TIMESTAMP(2024, 1, 1, 23, 59, 60)", &data)
            .expect("60 seconds rolls into the next day"),
        AdapterValue::DateTime("2024-01-02 00:00:00".to_string())
    );
}

#[test]
fn overlay_and_text_search_edges_match_native() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "OVERLAY('abcdef' PLACING 'XY' FROM 2 FOR 3)",
        "OVERLAY('abcdef' PLACING 'XY' FROM 2)",
        "OVERLAY('abc' PLACING '' FROM 2 FOR 1)",
        "OVERLAY('abcdef' PLACING 'XY' FROM 10)",
        "OVERLAY('abcdef' PLACING 'XY' FROM 5 FOR 99)",
        "OVERLAY('abcdef' PLACING 'XY' FROM 1 FOR 0)",
        "OVERLAY('é🙂中x' PLACING 'Ωλ' FROM 2)",
        "OVERLAY('é🙂中x' PLACING 'Ω' FROM 2 FOR 0)",
        "OVERLAY('é🙂中x' PLACING '' FROM 3 FOR 99)",
        "OVERLAY('é🙂' PLACING 'Z' FROM 9223372036854775807 FOR 9223372036854775807)",
        "OVERLAY('' PLACING '🙂' FROM 1 FOR 0)",
        "POSITION('b' IN 'abcabc')",
    ] {
        let wrapped = format!("CAST({expression} AS VARCHAR)");
        let expected = engine
            .execute_sql(&format!("SELECT {wrapped} AS v"))
            .expect(expression)
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .get(0)
            .map(str::to_string)
            .expect("one value");
        assert_eq!(
            adapter.evaluate_expression(&wrapped, &data).expect(&wrapped),
            AdapterValue::String(expected),
            "{expression}"
        );
    }
    for expression in [
        "OVERLAY('abcdef' PLACING 'XY' FROM 0)",
        "OVERLAY('abcdef' PLACING 'XY' FROM -1)",
        "INSTR('abcabc', 'b', 2)",
        "LOCATE('b', 'abcabc', 2)",
        "CHARINDEX('b', 'abcabc', 2)",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
}

#[test]
fn mixed_time_and_date_coalesce_errors_like_native() {
    use seaglass_sql::adapters::ValidationAdapter;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "COALESCE(TIME '12:00:00.5', TIMESTAMP '2024-01-01 13:00:00')",
        "COALESCE(TIME '12:00:00.5', DATE '2024-01-01')",
        "COALESCE(DATE '2024-01-01', TIME '12:00:00.5')",
        "NVL(TIME '12:00:00.5', DATE '2024-01-01')",
        "COALESCE(TIME '12:00:00.5', TRUE)",
        "IF(TRUE, TIME '12:00:00.5', TRUE)",
        "IF(FALSE, TIME '12:00:00.5', TRUE)",
        "CASE WHEN TRUE THEN TIME '12:00:00.5' ELSE TRUE END",
        "CASE WHEN TRUE THEN TIME '12:00:00.5' ELSE DATE '2024-01-01' END",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn dynamic_case_time_branches_match_native() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let mut engine = seaglass_sql::engine::create_engine();
    let flag = Series::new("b".into(), [Some(true), Some(false)]);
    let time = Series::new(
        "t".into(),
        &[Some(43_200_500_000_000_i64), Some(43_200_500_000_000)],
    )
    .cast(&DataType::Time)
    .expect("time");
    let frame = DataFrame::new(2, vec![flag.into_column(), time.into_column()]).expect("frame");
    engine.register_table("tbl", &frame).expect("register");
    let adapter = ValidationAdapter::new();
    for expression in [
        "CASE WHEN b THEN t ELSE 1 END",
        "CASE WHEN b THEN t ELSE 1.5 END",
        "CASE WHEN b THEN t ELSE 'x' END",
        "IF(b, t, 1)",
        "IF(b, t, 1.5)",
        "IF(b, t, 'x')",
        "IFF(b, t, 1)",
    ] {
        let sql = format!("CAST({expression} AS VARCHAR)");
        let native = engine
            .execute_sql(&format!("SELECT {sql} AS v FROM tbl"))
            .expect(expression);
        let native: Vec<Option<String>> = native
            .column("v")
            .expect("v")
            .str()
            .expect("text")
            .iter()
            .map(|value| value.map(String::from))
            .collect();
        for (index, expected) in native.iter().enumerate() {
            let row = std::collections::HashMap::from([
                ("b".to_string(), AdapterValue::Boolean(index == 0)),
                ("t".to_string(), AdapterValue::Time("12:00:00.5".to_string())),
            ]);
            let actual = match adapter.evaluate_expression(&sql, &row) {
                Ok(AdapterValue::String(value)) => Some(value),
                Ok(AdapterValue::Null) => None,
                Ok(other) => Some(format!("{other:?}")),
                Err(error) => Some(format!("ERR {error}")),
            };
            assert_eq!(actual, *expected, "{expression} row {index}");
        }
    }
}

#[test]
fn json_pretty_preserves_nested_indentation_and_scalar_values() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine as _;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("JSON_PRETTY('{\"a\":[{\"b\":\"é😊\\nline\"},[],{}]}')", "{\n    \"a\": [\n        {\n            \"b\": \"é😊\\nline\"\n        },\n        [],\n        {}\n    ]\n}"),
        ("JSON_PRETTY('null')", "null"),
        ("JSON_PRETTY('42')", "42"),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::String(expected.into()), "{expression}");
        let native = engine.execute_sql(&format!("SELECT {expression} AS value")).expect(expression);
        assert_eq!(native.column("value").expect("value column").str().expect("JSON text").get(0), Some(expected), "native {expression}");
    }
}

#[test]
fn json_merge_patch_preserves_recursive_replacement_and_deletion_semantics() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine as _;
    let adapter = ValidationAdapter::new();
    let mut engine = seaglass_sql::engine::create_engine();
    for (target, patch, expected) in [
        (r#"{"a":{"keep":[1,{"x":2}],"drop":3},"sibling":true}"#, r#"{"a":{"drop":null,"new":4}}"#, r#"{"a":{"keep":[1,{"x":2}],"new":4},"sibling":true}"#),
        (r#"{"a":[1,2,3]}"#, r#"{"a":[4]}"#, r#"{"a":[4]}"#),
        (r#"{"a":1}"#, r#"{"a":{"b":2,"absent":null}}"#, r#"{"a":{"b":2}}"#),
        (r#"[1,2]"#, r#"{"a":1}"#, r#"{"a":1}"#),
        (r#"{"a":1}"#, "null", "null"),
    ] {
        let data = row(&[("target", AdapterValue::String(target.into())), ("patch", AdapterValue::String(patch.into()))]);
        let result = adapter.evaluate_expression("JSON_MERGE_PATCH(target, patch)", &data).expect("merge patch");
        let AdapterValue::String(result) = result else { panic!("expected JSON text, got {result:?}"); };
        assert_eq!(serde_json::from_str::<serde_json::Value>(&result).expect("valid result"), serde_json::from_str::<serde_json::Value>(expected).expect("valid expectation"), "target={target}, patch={patch}");
        let frame = polars::df!("target" => [target], "patch" => [patch]).expect("merge inputs");
        engine.register_table("merge_inputs", &frame).expect("register merge inputs");
        let native = engine.execute_sql("SELECT JSON_MERGE_PATCH(target, patch) AS result FROM merge_inputs").expect("native merge patch");
        let native = native.column("result").expect("result column").str().expect("JSON text").get(0).expect("merge result");
        assert_eq!(serde_json::from_str::<serde_json::Value>(native).expect("valid native result"), serde_json::from_str::<serde_json::Value>(expected).expect("valid expectation"), "native target={target}, patch={patch}");
    }
}

#[test]
fn json_path_wildcards_preserve_branch_order_through_indexed_selection() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine as _;
    let adapter = ValidationAdapter::new();
    let document = r#"[[{"v":"a"},{"v":"b"}],[],null,[{"v":"c"},{"missing":true}],[{"v":"d"},{"v":"e"}]]"#;
    let data = row(&[("document", AdapterValue::String(document.into()))]);
    let mut engine = seaglass_sql::engine::create_engine();
    let frame = polars::df!("document" => [document]).expect("JSON input");
    engine.register_table("path_inputs", &frame).expect("register JSON input");
    for (path, expected) in [
        ("$[*][1].v", r#"["b","e"]"#),
        ("$[*][0][\"v\"]", r#"["a","c","d"]"#),
        ("$[*][*].v", r#"["a","b","c","d","e"]"#),
        ("$[*][9].v", "[]"),
    ] {
        let expression = format!("JSON_EXTRACT(document, '{path}')");
        let result = adapter.evaluate_expression(&expression, &data).expect(&expression);
        let AdapterValue::String(result) = result else { panic!("expected JSON text, got {result:?}"); };
        assert_eq!(serde_json::from_str::<serde_json::Value>(&result).expect("valid result"), serde_json::from_str::<serde_json::Value>(expected).expect("valid expectation"), "{path}");
        let native = engine.execute_sql(&format!("SELECT {expression} AS result FROM path_inputs")).expect("native JSON path");
        let native = native.column("result").expect("result column").str().expect("JSON text").get(0).expect("path result");
        assert_eq!(serde_json::from_str::<serde_json::Value>(native).expect("valid native result"), serde_json::from_str::<serde_json::Value>(expected).expect("valid expectation"), "native {path}");
    }
    let escaped = engine.execute_sql(r#"SELECT JSON_EXTRACT('{"a]b":{"quote\"key":7}}', '$["a]b"]["quote\"key"]') AS result"#).expect("quoted JSON keys");
    assert_eq!(escaped.column("result").expect("result").str().expect("JSON text").get(0), Some("7"));
    let quoted_data = row(&[("document", AdapterValue::String(r#"{"a]b":{"quote\"key":7}}"#.into()))]);
    assert_eq!(adapter.evaluate_expression(r#"JSON_EXTRACT(document, '$["a]b"]["quote\"key"]')"#, &quoted_data).expect("quoted validation keys"), AdapterValue::String("7".into()));
    for path in [r#"$["v""#, r#"$["bad\q"]"#, r#"$["v"]suffix"#, "$[0]suffix", "$v", "$v[0]", "$.", "$..v", "$.v.", "$.[0]", "$.v.[0]", "$[+1]"] {
        for function in ["JSON_EXTRACT", "JSON_VALUE", "JSON_EXTRACT_STRING", "JSON_EXISTS"] {
            let expression = format!("{function}(document, '{path}')");
            assert!(engine.execute_sql(&format!("SELECT {expression} FROM path_inputs")).is_err(), "invalid native {expression}");
            assert!(adapter.evaluate_expression(&expression, &data).is_err(), "invalid validation {expression}");
        }
    }
    for (path, expected) in [("$", r#"{"v":1}"#), ("v", "1"), ("$.v", "1"), (r#"$["v"]"#, "1")] {
        let expression = format!("JSON_EXTRACT('{{\"v\":1}}', '{path}')");
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect("valid validation path"), AdapterValue::String(expected.into()), "validation {path}");
        let native = engine.execute_sql(&format!("SELECT {expression} AS result")).expect("valid native path");
        assert_eq!(native.column("result").expect("result").str().expect("JSON text").get(0), Some(expected), "native {path}");
    }
    let empty_key = r#"JSON_EXTRACT('{"":2}', '$[""]')"#;
    assert_eq!(adapter.evaluate_expression(empty_key, &data).expect("empty quoted key"), AdapterValue::String("2".into()));
    let native = engine.execute_sql(&format!("SELECT {empty_key} AS result")).expect("native empty quoted key");
    assert_eq!(native.column("result").expect("result").str().expect("JSON text").get(0), Some("2"));
}

#[test]
fn json_constructors_preserve_nested_values_and_key_conversion() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = row(&[("items", AdapterValue::List(vec![
        AdapterValue::String("é😊\n\"quoted\"".into()),
        AdapterValue::List(vec![AdapterValue::Null, AdapterValue::Integer(i64::MIN), AdapterValue::Unsigned(u64::MAX)]),
    ]))]);
    for (expression, expected) in [
        ("JSON_ARRAY(items, 'tail')", r#"[["é😊\n\"quoted\"",[null,-9223372036854775808,18446744073709551615]],"tail"]"#),
        ("JSON_OBJECT(42, items)", r#"{"42":["é😊\n\"quoted\"",[null,-9223372036854775808,18446744073709551615]]}"#),
        ("JSON_OBJECT('same', items, 'same', 'last')", r#"{"same":"last"}"#),
    ] {
        let result = adapter.evaluate_expression(expression, &data).expect(expression);
        let AdapterValue::String(result) = result else { panic!("expected JSON text, got {result:?}"); };
        assert_eq!(serde_json::from_str::<serde_json::Value>(&result).expect("valid result"), serde_json::from_str::<serde_json::Value>(expected).expect("valid expectation"), "{expression}");
    }
}

#[test]
fn json_quote_keeps_unsigned_integers_as_json_numbers() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for value in [0, 42, u64::MAX] {
        let data = row(&[("number", AdapterValue::Unsigned(value))]);
        assert_eq!(adapter.evaluate_expression("JSON_QUOTE(number)", &data).expect("quote unsigned"), AdapterValue::String(value.to_string()), "{value}");
    }
}

#[test]
fn json_structure_preserves_nested_keys_and_distinct_array_schemas() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (document, expected) in [
        (r#"{"é":{"items":[1,2,-1,1.5,2.5,true,false,"x","y"]},"empty":[]}"#, r#"{"é":{"items":["UBIGINT","BIGINT","DOUBLE","BOOLEAN","VARCHAR"]},"empty":[]}"#),
        (r#"[{"a":1},{"a":2},{"a":"x"},{"b":true}]"#, r#"[{"a":"UBIGINT"},{"a":"VARCHAR"},{"b":"BOOLEAN"}]"#),
    ] {
        let data = row(&[("document", AdapterValue::String(document.into()))]);
        let result = adapter.evaluate_expression("JSON_STRUCTURE(document)", &data).expect("JSON structure");
        let AdapterValue::String(result) = result else { panic!("expected JSON text, got {result:?}"); };
        assert_eq!(serde_json::from_str::<serde_json::Value>(&result).expect("valid result"), serde_json::from_str::<serde_json::Value>(expected).expect("valid expectation"), "{document}");
    }
}

#[test]
fn json_constructors_do_not_hide_argument_errors() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::ExpressionError;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in [
        "JSON_OBJECT(NULL, 1, 'later', missing_column)",
        "JSON_OBJECT('same', missing_column, 'same', 2)",
        "JSON_ARRAY(NULL, missing_column)",
    ] {
        let error = adapter.evaluate_expression(expression, &data).expect_err(expression);
        assert!(error.to_string().contains("missing_column"), "{expression}: {error}");
    }
    assert!(matches!(adapter.evaluate_expression("JSON_OBJECT('key', 1, 'unpaired')", &data), Err(ExpressionError::InvalidArgumentCount { expected: 2, actual: 3, .. })));
}

#[test]
fn json_contains_preserves_recursive_array_candidate_semantics() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (document, candidate, expected) in [
        (r#"[{"a":[1,2],"extra":true},3]"#, r#"[{"a":[2]}]"#, true),
        (r#"[{"a":[1,2]}]"#, r#"[{"a":[4]}]"#, false),
        (r#"{"first":[1,2],"second":3}"#, "[2,3]", true),
        ("[1]", "[1,1]", true),
        ("[]", "[]", true),
        ("{}", "[]", true),
        ("1", "[]", false),
        (r#"{"outer":{"value":1}}"#, r#"{"value":1}"#, true),
        (r#"{"outer":{"value":1}}"#, r#"{"value":2}"#, false),
        (r#"[{"value":1,"extra":true}]"#, r#"{"value":1}"#, true),
        (r#"[{"value":1}]"#, r#"{"value":2}"#, false),
    ] {
        let data = row(&[("document", AdapterValue::String(document.into())), ("candidate", AdapterValue::String(candidate.into()))]);
        assert_eq!(adapter.evaluate_expression("JSON_CONTAINS(document, candidate)", &data).expect("JSON containment"), AdapterValue::Boolean(expected), "document={document}, candidate={candidate}");
    }
}

#[test]
fn regexp_escape_keeps_arbitrary_text_literal_in_full_matches() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for text in ["", ".*+?()[]{}^$|\\", "é😊", "first\nsecond", "a-b # spaced"] {
        let data = row(&[("text", AdapterValue::String(text.into())), ("extra", AdapterValue::String(format!("{text}x")))]);
        assert_eq!(adapter.evaluate_expression("REGEXP_FULL_MATCH(text, REGEXP_ESCAPE(text))", &data).expect("literal self match"), AdapterValue::Boolean(true), "{text:?}");
        assert_eq!(adapter.evaluate_expression("REGEXP_FULL_MATCH(extra, REGEXP_ESCAPE(text))", &data).expect("literal mismatch"), AdapterValue::Boolean(false), "{text:?}");
    }
}

#[test]
fn regexp_replace_preserves_unknown_and_trailing_backslashes() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (replacement, expected) in [
        (r"\q", r"\q"),
        ("é\\q\\", "é\\q\\"),
        (r"\q\2-\1", r"\qb-a"),
        (r"\\1", r"\1"),
    ] {
        let data = row(&[("replacement", AdapterValue::String(replacement.into()))]);
        assert_eq!(adapter.evaluate_expression("REGEXP_REPLACE('ab', '(a)(b)', replacement, 'g')", &data).expect("replace escaped text"), AdapterValue::String(expected.into()), "{replacement:?}");
    }
}

#[test]
fn soundex_preserves_canonical_consonant_group_boundaries() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (name, expected) in [
        ("Robert", "R163"),
        ("Rupert", "R163"),
        ("Rubin", "R150"),
        ("Ashcraft", "A261"),
        ("Ashcroft", "A261"),
        ("Tymczak", "T522"),
        ("Pfister", "P236"),
        ("Honeyman", "H555"),
    ] {
        let data = row(&[("name", AdapterValue::String(name.into()))]);
        assert_eq!(adapter.evaluate_expression("SOUNDEX(name)", &data).expect("Soundex name"), AdapterValue::String(expected.into()), "{name}");
    }
}

#[test]
fn from_base64_preserves_utf8_and_rejects_invalid_text() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (encoded, expected) in [("", ""), ("YQ==", "a"), ("YWI=", "ab"), ("YWJj", "abc"), ("w6nwn5iK", "é😊"), ("AA==", "\0")] {
        let data = row(&[("encoded", AdapterValue::String(encoded.into()))]);
        assert_eq!(adapter.evaluate_expression("FROM_BASE64(encoded)", &data).expect("decode UTF-8"), AdapterValue::String(expected.into()), "{encoded}");
    }
    for encoded in ["!", "/w==", "wyg="] {
        let data = row(&[("encoded", AdapterValue::String(encoded.into()))]);
        assert!(adapter.evaluate_expression("FROM_BASE64(encoded)", &data).is_err(), "accepted invalid text {encoded}");
    }
}

#[test]
fn normalization_preserves_ascii_controls_and_composes_unicode() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (text, nfc, stripped) in [
        ("", "", ""),
        ("ASCII\0\t\n123", "ASCII\0\t\n123", "ASCII\0\t\n123"),
        ("Cafe\u{301}", "Café", "Cafe"),
        ("e\u{301}\u{327}", "ȩ\u{301}", "e"),
        ("\u{1100}\u{1161}", "가", "\u{1100}\u{1161}"),
    ] {
        let data = row(&[("text", AdapterValue::String(text.into()))]);
        for (expression, expected) in [("NFC_NORMALIZE(text)", nfc), ("STRIP_ACCENTS(text)", stripped)] {
            assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::String(expected.into()), "{expression}: {text:?}");
        }
    }
}

#[test]
fn integer_text_casts_round_scientific_notation_without_float_loss() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (text, expected) in [
        ("2.5e0", 3),
        ("-2.5e0", -3),
        ("4.999e-1", 0),
        ("-5e-1", -1),
        ("9.223372036854775807e18", i64::MAX),
        ("-9.223372036854775808e18", i64::MIN),
        ("9223372036854775806.5", i64::MAX),
        ("-9223372036854775807.5", i64::MIN),
    ] {
        let data = row(&[("text", AdapterValue::String(text.into()))]);
        assert_eq!(adapter.evaluate_expression("CAST(text AS BIGINT)", &data).expect("exact integer cast"), AdapterValue::Integer(expected), "{text}");
    }
}

#[test]
fn integer_text_casts_refuse_overflow_and_malformed_exponents() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for text in [
        "9223372036854775807.5",
        "-9223372036854775808.5",
        "1e1000",
        "1e",
        "1e+",
        "1.2.3",
        ".",
        "",
    ] {
        let data = row(&[("text", AdapterValue::String(text.into()))]);
        assert_eq!(adapter.evaluate_expression("CAST(text AS BIGINT)", &data).expect("non-strict integer cast"), AdapterValue::Null, "{text:?}");
    }
}

#[test]
fn time_text_casts_preserve_wall_time_and_date_midnight() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (text, expected) in [
        ("  12:30:45  ", "12:30:45"),
        ("12:30:45.123456789Z", "12:30:45.123456789"),
        ("2024-01-01T00:15:00+02:30", "00:15:00"),
        ("2024-01-01 23:45:00-02", "23:45:00"),
        ("2024-02-29", "00:00:00"),
    ] {
        let data = row(&[("text", AdapterValue::String(text.into()))]);
        assert_eq!(adapter.evaluate_expression("CAST(text AS TIME)", &data).expect("time text cast"), AdapterValue::Time(expected.into()), "{text}");
    }
}

#[test]
fn factorial_preserves_exact_int64_limit_and_rejects_out_of_range() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [("FACTORIAL(0)", 1), ("FACTORIAL(1)", 1), ("FACTORIAL(20)", 2_432_902_008_176_640_000)] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Integer(expected), "{expression}");
    }
    for expression in ["FACTORIAL(-1)", "FACTORIAL(21)", "FACTORIAL(9223372036854775807)"] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "accepted {expression}");
    }
}

#[test]
fn width_bucket_preserves_reversed_bounds_and_large_count_precision() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("WIDTH_BUCKET(-1, 0, 10, 5)", 0),
        ("WIDTH_BUCKET(0, 0, 10, 5)", 1),
        ("WIDTH_BUCKET(10, 0, 10, 5)", 6),
        ("WIDTH_BUCKET(11, 10, 0, 5)", 0),
        ("WIDTH_BUCKET(10, 10, 0, 5)", 1),
        ("WIDTH_BUCKET(0, 10, 0, 5)", 6),
        ("WIDTH_BUCKET(0.5, 0, 1, 9223372036854775807)", 4_611_686_018_427_387_904),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Integer(expected), "{expression}");
    }
    assert!(adapter.evaluate_expression("WIDTH_BUCKET(1, 0, 1, 9223372036854775807)", &data).is_err(), "overflow bucket must fail");
}

#[test]
fn width_bucket_handles_overflowing_finite_spans_and_rejects_invalid_inputs() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for expression in ["WIDTH_BUCKET(0, -1e308, 1e308, 10)", "WIDTH_BUCKET(0, 1e308, -1e308, 10)"] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Integer(6), "{expression}");
    }
    for expression in [
        "WIDTH_BUCKET(1, 0, 2, 0)",
        "WIDTH_BUCKET(1, 0, 2, -1)",
        "WIDTH_BUCKET(1, 2, 2, 10)",
        "WIDTH_BUCKET(CAST('NaN' AS DOUBLE), 0, 2, 10)",
    ] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "accepted {expression}");
    }
}

#[test]
fn binary_text_encoding_preserves_ascii_bytes_and_unicode_byte_order() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use std::fmt::Write as _;
    let adapter = ValidationAdapter::new();
    let ascii: String = (0_u8..=127).map(char::from).collect();
    for text in [ascii.as_str(), "é界😊", ""] {
        let mut expected = String::new();
        for byte in text.bytes() {
            write!(expected, "{byte:08b}").expect("format binary byte");
        }
        let data = row(&[("text", AdapterValue::String(text.into()))]);
        assert_eq!(adapter.evaluate_expression("TO_BINARY(text)", &data).expect("encode bytes"), AdapterValue::String(expected), "{text:?}");
        assert_eq!(adapter.evaluate_expression("FROM_BINARY(TO_BINARY(text))", &data).expect("decode bytes"), AdapterValue::String(text.into()), "{text:?}");
    }
}

#[test]
fn byte_size_formatters_preserve_unit_thresholds_and_signed_minimum() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("FORMAT_BYTES(1023)", "1023 bytes"),
        ("FORMAT_BYTES(1024)", "1.0 KiB"),
        ("FORMAT_BYTES(2047)", "1.9 KiB"),
        ("FORMAT_BYTES(-9223372036854775808)", "-8192.0 PiB"),
        ("FORMATREADABLEDECIMALSIZE(999)", "999 bytes"),
        ("FORMATREADABLEDECIMALSIZE(1000)", "1.0 kB"),
        ("FORMATREADABLEDECIMALSIZE(1999)", "1.9 kB"),
        ("FORMATREADABLEDECIMALSIZE(-9223372036854775808)", "-9223.3 PB"),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::String(expected.into()), "{expression}");
    }
}

#[test]
fn oversized_positive_shift_counts_preserve_sign_extension_and_zero() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("1 >> 4294967296", 0),
        ("-1 >> 4294967296", -1),
        ("0 << 4294967296", 0),
        ("1 >> 9223372036854775807", 0),
        ("-1 >> 9223372036854775807", -1),
        ("0 << 9223372036854775807", 0),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), AdapterValue::Integer(expected), "{expression}");
    }
    let error = adapter.evaluate_expression("1 << 4294967296", &data).expect_err("overflow");
    assert!(error.to_string().contains("overflow"), "{error}");
    for expression in ["0 << -1", "0 >> -9223372036854775808", "1 << -9223372036854775808"] {
        let error = adapter.evaluate_expression(expression, &data).expect_err(expression);
        assert!(error.to_string().contains("negative amount"), "{expression}: {error}");
    }
}

#[test]
fn formatted_byte_units_preserve_case_insensitivity_and_binary_scaling() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (text, expected) in [
        ("1.5 kb", 1500),
        ("1.5 KiB", 1536),
        ("1 mB", 1_000_000),
        ("1 mIb", 1_048_576),
        ("1 gb", 1_000_000_000),
        ("1 GiB", 1_073_741_824),
        ("1 tb", 1_000_000_000_000),
        ("1 tIB", 1_099_511_627_776),
        ("+1e-3 kb", 1),
        ("0.9 b", 0),
    ] {
        let data = row(&[("text", AdapterValue::String(text.into()))]);
        assert_eq!(adapter.evaluate_expression("PARSE_FORMATTED_BYTES(text)", &data).expect("parse byte units"), AdapterValue::Integer(expected), "{text}");
    }
}

#[test]
fn formatted_byte_parser_rejects_negative_incomplete_and_overflowing_inputs() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for text in ["-1 kb", "kb", "1", "1 ki", "1 pb", "1e309 b", "1e+ kb", ". kb"] {
        let data = row(&[("text", AdapterValue::String(text.into()))]);
        assert!(adapter.evaluate_expression("PARSE_FORMATTED_BYTES(text)", &data).is_err(), "accepted invalid size {text:?}");
    }
}

#[test]
fn jaro_similarity_distinguishes_prefix_boost_and_empty_inputs() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("JARO_SIMILARITY('', '')", 0.0),
        ("JARO_WINKLER_SIMILARITY('', '')", 0.0),
        ("JARO_SIMILARITY('', 'abc')", 0.0),
        ("JARO_WINKLER_SIMILARITY('same', 'same')", 1.0),
        ("JARO_SIMILARITY('DIXON', 'DICKSONX')", 0.7666666666666666),
        ("JARO_WINKLER_SIMILARITY('DIXON', 'DICKSONX')", 0.8133333333333332),
    ] {
        let result = adapter.evaluate_expression(expression, &data).expect(expression);
        let AdapterValue::Float(result) = result else { panic!("expected float, got {result:?}"); };
        assert!((result - expected).abs() < 1e-14, "{expression}: {result} versus {expected}");
    }
}

#[test]
fn nextafter_preserves_signed_zero_subnormals_and_infinity_boundaries() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (source, target, expected) in [
        (0.0, -0.0, -0.0),
        (-0.0, 0.0, 0.0),
        (0.0, 1.0, f64::from_bits(1)),
        (0.0, -1.0, f64::from_bits((1_u64 << 63) | 1)),
        (f64::INFINITY, 0.0, f64::MAX),
        (f64::NEG_INFINITY, 0.0, -f64::MAX),
    ] {
        let data = row(&[("source", AdapterValue::Float(source)), ("target", AdapterValue::Float(target))]);
        let result = adapter.evaluate_expression("NEXTAFTER(source, target)", &data).expect("adjacent float");
        let AdapterValue::Float(result) = result else { panic!("expected float, got {result:?}"); };
        assert_eq!(result.to_bits(), expected.to_bits(), "{source:?} toward {target:?}");
    }
}

#[test]
fn case_insensitive_regex_operators_preserve_negation_nulls_and_case_modes() {
    use seaglass_sql::adapters::AdapterValue;
    let adapter = seaglass_sql::adapters::ValidationAdapter::new();
    let data = row(&[("s", AdapterValue::String("AbC".into()))]);
    for (expression, expected) in [
        ("s ~* '^abc$'", AdapterValue::Boolean(true)),
        ("s !~* '^abc$'", AdapterValue::Boolean(false)),
        ("s ~ '^abc$'", AdapterValue::Boolean(false)),
        ("s !~ '^abc$'", AdapterValue::Boolean(true)),
        ("s ~* '^z'", AdapterValue::Boolean(false)),
        ("s !~* '^z'", AdapterValue::Boolean(true)),
        ("NULL ~* s", AdapterValue::Null), ("s !~* NULL", AdapterValue::Null),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression), expected, "{expression}");
    }
    for expression in ["s ~* '('", "s !~* '('"] {
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn unsigned_truth_tests_compare_exact_zero_and_one_without_narrowing() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (value, is_true, is_false) in [
        (AdapterValue::Unsigned(0), false, true),
        (AdapterValue::Unsigned(1), true, false),
        (AdapterValue::Unsigned(2), false, false),
        (AdapterValue::Unsigned(u64::MAX), false, false),
        (AdapterValue::Unsigned128(0), false, true),
        (AdapterValue::Unsigned128(1), true, false),
        (AdapterValue::Unsigned128(1_u128 << 64), false, false),
        (AdapterValue::Unsigned128((1_u128 << 64) + 1), false, false),
        (AdapterValue::Unsigned128(u128::MAX), false, false),
    ] {
        let data = row(&[("n", value)]);
        for (expression, expected) in [
            ("n IS TRUE", is_true), ("n IS NOT TRUE", !is_true),
            ("n IS FALSE", is_false), ("n IS NOT FALSE", !is_false),
        ] {
            assert_eq!(adapter.evaluate_expression(expression, &data).expect(expression),
                AdapterValue::Boolean(expected), "{expression}: {data:?}");
        }
    }
}

#[test]
fn simple_case_with_dynamic_selector_preserves_native_temporal_promotion() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    for operand in ["n", "CAST(n AS BIGINT)"] {
        let expression = format!("CAST(CASE {operand} WHEN 1 THEN DATE '2024-01-01' ELSE 0 END AS VARCHAR)");
        let native = engine.execute_sql(&format!(
            "SELECT {expression} AS v FROM (VALUES (1), (2)) t(n) ORDER BY n"
        )).expect("native CASE");
        let expected = native.column("v").expect("v").str().expect("text");
        for (index, n) in [1, 2].into_iter().enumerate() {
            let data = row(&[("n", AdapterValue::Integer(n))]);
            assert_eq!(adapter.evaluate_expression(&expression, &data).expect("validation CASE"),
                AdapterValue::String(expected.get(index).expect("native result").into()), "{operand}: n={n}");
        }
    }
}

#[test]
fn constant_temporal_case_preserves_type_beside_unsigned_alternatives() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for temporal in ["DATE '2024-01-01'", "TIMESTAMP '2024-01-01 12:34:56'", "TIME '12:34:56'"] {
        for alternative in ["9223372036854775808", "18446744073709551615", "(18446744073709551615)"] {
            for (condition, then_value, else_value) in [("TRUE", temporal, alternative), ("FALSE", alternative, temporal)] {
                let expression = format!("CAST(CASE WHEN {condition} THEN {then_value} ELSE {else_value} END AS VARCHAR)");
                let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("native CASE");
                let expected = native.column("v").expect("v").str().expect("text").get(0).expect("result");
                assert_eq!(adapter.evaluate_expression(&expression, &data).expect("validation CASE"),
                    AdapterValue::String(expected.into()), "{expression}");
            }
        }
    }
    let unsupported = "CASE WHEN TRUE THEN DATE '2024-01-01' ELSE MD5_NUMBER('a') END";
    assert!(engine.execute_sql(&format!("SELECT {unsupported} AS v")).is_err());
    assert!(adapter.evaluate_expression(unsupported, &data).is_err());
}

#[test]
fn temporal_uint64_common_type_matches_native_case_and_coalesce() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[("id", AdapterValue::Integer(1))]);
    for temporal in ["DATE '2024-01-01'", "TIMESTAMP '2024-01-01 12:34:56'"] {
        for body in [
            format!("CASE WHEN TRUE THEN {temporal} ELSE HASH('a') END"),
            format!("CASE WHEN FALSE THEN {temporal} ELSE HASH('a') END"),
            format!("CASE WHEN FALSE THEN {temporal} ELSE HASH('a') % 2 END"),
            format!("CASE WHEN CAST(TRUE AS BOOLEAN) THEN {temporal} ELSE HASH('a') END"),
            format!("CASE WHEN id = 1 THEN {temporal} ELSE HASH('a') END"),
            format!("COALESCE({temporal}, HASH('a') % 2)"),
            format!("COALESCE({temporal}, HASH('a'))"),
        ] {
            let expression = format!("CAST({body} AS VARCHAR)");
            let native = engine.execute_sql(&format!("SELECT {expression} AS v FROM (VALUES (1)) t(id)"));
            let actual = adapter.evaluate_expression(&expression, &data);
            match native {
                Ok(native) => {
                    let expected = native.column("v").expect("v").str().expect("text").get(0)
                        .map_or(AdapterValue::Null, |value| AdapterValue::String(value.into()));
                    assert_eq!(actual.expect("validation promotion"), expected, "{expression}");
                }
                Err(_) => assert!(actual.is_err(), "native overflow accepted: {expression}"),
            }
        }
    }
}

#[test]
fn unsigned_if_conditions_select_by_full_width_zero_or_nonzero() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (value, expected) in [
        (AdapterValue::Unsigned(0), "no"), (AdapterValue::Unsigned(1), "yes"),
        (AdapterValue::Unsigned(u64::MAX), "yes"),
        (AdapterValue::Unsigned128(0), "no"), (AdapterValue::Unsigned128(1_u128 << 64), "yes"),
        (AdapterValue::Unsigned128(u128::MAX), "yes"),
    ] {
        let data = row(&[("n", value)]);
        for function in ["IF", "IFF", "IIF"] {
            let expression = format!("{function}(n, 'yes', 'no')");
            assert_eq!(adapter.evaluate_expression(&expression, &data).expect("unsigned condition"),
                AdapterValue::String(expected.into()), "{expression}: {data:?}");
        }
    }
}

#[test]
fn searched_case_conditions_match_native_numeric_truthiness() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for condition in [
        "0", "1", "-1", "0.0", "-0.0", "2.5", "NULL",
        "CAST('NaN' AS DOUBLE)", "18446744073709551615",
        "MD5_NUMBER('a')", "MD5_NUMBER('a') % 1",
    ] {
        let expression = format!("CASE WHEN {condition} THEN 'yes' ELSE 'no' END");
        let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect("native CASE");
        let expected = native.column("v").expect("v").str().expect("text").get(0).expect("branch");
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect("validation CASE"),
            AdapterValue::String(expected.into()), "{condition}");
    }
    for invalid in [AdapterValue::String("true".into()), AdapterValue::Date("2024-01-01".into()),
        AdapterValue::List(vec![AdapterValue::Integer(1)])] {
        let data = row(&[("invalid", invalid)]);
        assert!(adapter.evaluate_expression("CASE WHEN invalid THEN 1 ELSE 0 END", &data).is_err());
    }
}

#[test]
fn unsigned_boolean_casts_preserve_full_width_numeric_truthiness() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (value, expected) in [
        (AdapterValue::Unsigned(0), false), (AdapterValue::Unsigned(1), true),
        (AdapterValue::Unsigned(u64::MAX), true),
        (AdapterValue::Unsigned128(0), false), (AdapterValue::Unsigned128(1_u128 << 64), true),
        (AdapterValue::Unsigned128(u128::MAX), true),
    ] {
        let data = row(&[("n", value)]);
        for expression in ["CAST(n AS BOOLEAN)", "TRY_CAST(n AS BOOLEAN)"] {
            assert_eq!(adapter.evaluate_expression(expression, &data).expect("unsigned Boolean cast"),
                AdapterValue::Boolean(expected), "{expression}: {data:?}");
        }
    }
}

#[test]
fn null_casts_validate_target_types_before_propagating_null() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for cast in ["CAST", "TRY_CAST"] {
        for (value, target) in [
            ("NULL", "NOT_A_TYPE"),
            ("NULL", "NOT_A_TYPE[]"),
            ("NULL", "NOT_A_TYPE[][]"),
            ("ARRAY[]", "NOT_A_TYPE[]"),
            ("ARRAY[NULL]", "NOT_A_TYPE[]"),
        ] {
            let expression = format!("{cast}({value} AS {target})");
            assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
            assert!(adapter.evaluate_expression(&expression, &data).is_err(), "{expression}");
        }
        for target in ["INTEGER", "DOUBLE", "BOOLEAN", "DATE", "TIMESTAMP", "TIME", "BLOB", "VARCHAR", "VARCHAR(2)", "INTEGER[]", "INTEGER[][]"] {
            let expression = format!("{cast}(NULL AS {target})");
            let native = engine.execute_sql(&format!("SELECT {expression} AS v"))
                .expect("supported native NULL cast");
            assert_eq!(native.column("v").expect("v").get(0).expect("row"),
                polars::prelude::AnyValue::Null, "{expression}");
            assert_eq!(adapter.evaluate_expression(&expression, &data).expect("supported validation NULL cast"), AdapterValue::Null, "{expression}");
        }
    }
}

#[test]
fn try_cast_format_is_rejected_before_value_conversion() {
    use seaglass_sql::adapters::ValidationAdapter;
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for source in ["NULL", "'2024-01-02'", "'not-a-date'"] {
        let formatted = format!("TRY_CAST({source} AS DATE FORMAT '%Y-%m-%d')");
        for expression in [formatted.clone(), format!("TRY_CAST({formatted} AS VARCHAR)")] {
            let native = engine.execute_sql(&format!("SELECT {expression}"))
                .expect_err("native FORMAT refusal");
            let validation = adapter.evaluate_expression(&expression, &data)
                .expect_err("validation FORMAT refusal");
            for error in [native, validation] {
                assert!(error.to_string().contains("TRY_CAST ... FORMAT is not supported"),
                    "{expression}: {error}");
            }
        }
    }
}

#[test]
fn position_casts_needles_but_requires_text_haystacks() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for expression in [
        "POSITION(12 IN 'é12')",
        "POSITION(TRUE IN 'αtrue')",
        "POSITION(1.5 IN 'é1.5')",
        "POSITION(DATE '2024-01-02' IN 'é2024-01-02')",
        "POSITION(TIMESTAMP '2024-01-02 03:04:05' IN 'é2024-01-02 03:04:05.000000')",
        "POSITION(TIME '03:04:05.1' IN 'é03:04:05.100')",
        "POSITION(HASH('a') IN CAST(HASH('a') AS VARCHAR))",
        "POSITION(99 IN 'é12')",
        "POSITION('' IN 'é12')",
        "POSITION(NULL IN 'é12')",
        "POSITION(12 IN NULL)",
    ] {
        let native = engine.execute_sql(&format!("SELECT {expression} AS v"))
            .expect("native POSITION");
        let expected = native.column("v").expect("v").i64().expect("integer position")
            .get(0).map_or(AdapterValue::Null, AdapterValue::Integer);
        assert_eq!(adapter.evaluate_expression(expression, &data).expect("validation POSITION"),
            expected, "{expression}");
    }
    for expression in [
        "POSITION(NULL IN 12)",
        "POSITION(NULL IN TRUE)",
        "POSITION('1' IN 12)",
        "POSITION(ARRAY[1, 2] IN 'é[1, 2]')",
        "POSITION((1, 2) IN '(1, 2)')",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn trim_accepts_one_character_set_not_multiple_arguments() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "TRIM('abXba', 'a', 'b')",
        "TRIM(NULL, 'a', 'b')",
        "TRIM('abXba', NULL, 'b')",
    ] {
        for expression in [body.to_string(), format!("TRY_CAST({body} AS VARCHAR)")] {
            let native = engine.execute_sql(&format!("SELECT {expression}"))
                .expect_err("native TRIM arity refusal");
            let validation = adapter.evaluate_expression(&expression, &data)
                .expect_err("validation TRIM arity refusal");
            for error in [native, validation] {
                assert!(error.to_string().contains("TRIM accepts one custom character set"),
                    "{expression}: {error}");
            }
        }
    }
    for expression in [
        "TRIM('abXba', 'ab')",
        "TRIM(LEADING 'ab' FROM 'abXba')",
        "TRIM(TRAILING 'ab' FROM 'abXba')",
        "TRIM('éXé', 'é')",
        "TRIM('abXba', '')",
        "TRIM(' X ')",
        "TRIM('X', NULL)",
        "TRIM(NULL, 'ab')",
    ] {
        let native = engine.execute_sql(&format!("SELECT {expression} AS v"))
            .expect("native single-set TRIM");
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(expression, &data).expect("validation single-set TRIM"),
            expected, "{expression}");
    }
}

#[test]
fn substring_for_only_defaults_to_first_character() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for expression in [
        "SUBSTRING('abcdef' FOR 3)",
        "SUBSTRING('é🙂中x' FOR 2)",
        "SUBSTRING('abc' FOR 0)",
        "SUBSTRING('abc' FOR -1)",
        "SUBSTRING('abc' FOR 99)",
        "SUBSTRING('' FOR 2)",
        "SUBSTRING('abc' FOR NULL)",
    ] {
        let native = engine.execute_sql(&format!("SELECT {expression} AS v"))
            .expect("native FOR-only SUBSTRING");
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(expression, &data).expect("validation FOR-only SUBSTRING"),
            expected, "{expression}");
    }
    let data = row(&[("text", AdapterValue::String("é🙂中x".into())), ("n", AdapterValue::Integer(2))]);
    assert_eq!(adapter.evaluate_expression("SUBSTRING(text FOR n)", &data).expect("row-dependent substring"),
        AdapterValue::String("é🙂".into()));
    for expression in ["SUBSTRING('abc' FOR 'bad')", "SUBSTRING(42 FOR 2)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn trim_null_characters_do_not_hide_source_expression_errors() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for source in [
        "NOT_A_REAL_FUNCTION('x')",
        "CAST('2024-01-02' AS DATE FORMAT '%Y-%m-%d')",
        "1 / 0",
    ] {
        let trim = format!("TRIM({source}, NULL)");
        for expression in [trim.clone(), format!("{trim} IS NULL")] {
            assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(),
                "native must refuse {expression}");
            assert!(adapter.evaluate_expression(&expression, &data).is_err(),
                "validation must refuse {expression}");
        }
    }
    for expression in ["TRIM('x', NULL)", "TRIM(CAST(NULL AS VARCHAR), NULL)"] {
        let native = engine.execute_sql(&format!("SELECT {expression} AS v"))
            .expect("native NULL TRIM");
        assert_eq!(native.column("v").expect("v").get(0).expect("row"),
            polars::prelude::AnyValue::Null);
        assert_eq!(adapter.evaluate_expression(expression, &data).expect("validation NULL TRIM"),
            AdapterValue::Null, "{expression}");
    }
}

#[test]
fn unsigned_bracket_list_bounds_match_native_checked_casts() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for expression in [
        "[10,20,30][(HASH(1) & 0) | 2]",
        "[10,20,30][(MD5_NUMBER('a') & 0) | 2]",
        "[10,20,30][HASH(1)]",
        "[10,20,30][MD5_NUMBER('a')]",
        "[10,20,30][((HASH(1) & 0) | 2):3]",
        "[10,20,30][((MD5_NUMBER('a') & 0) | 2):3]",
    ] {
        let expression = format!("CAST({expression} AS VARCHAR)");
        let native = engine.execute_sql(&format!("SELECT {expression} AS v"))
            .expect(&expression);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect("validation unsigned list bound"),
            expected, "{expression}");
    }
    for (index, expected) in [
        (AdapterValue::Unsigned(2), AdapterValue::Integer(20)),
        (AdapterValue::Unsigned128(2), AdapterValue::Integer(20)),
        (AdapterValue::Unsigned(0), AdapterValue::Null),
        (AdapterValue::Unsigned(u64::MAX), AdapterValue::Null),
        (AdapterValue::Unsigned128((1_u128 << 64) | 2), AdapterValue::Null),
        (AdapterValue::Unsigned128(u128::MAX), AdapterValue::Null),
    ] {
        let data = row(&[("index", index)]);
        assert_eq!(adapter.evaluate_expression("[10,20,30][index]", &data).expect("checked unsigned index"),
            expected, "{data:?}");
    }
}

#[test]
fn bracket_subscripts_reject_non_list_values_instead_of_returning_null() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "(42)[1]",
        "(TRUE)[1]",
        "('abc')[1]",
        "(42)[NULL]",
        "(42)[1:2]",
        "[10,20][1][1]",
    ] {
        for expression in [body.to_string(), format!("({body}) IS NULL")] {
            assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(),
                "native must refuse {expression}");
            assert!(adapter.evaluate_expression(&expression, &data).is_err(),
                "validation must refuse {expression}");
        }
    }
    for body in [
        "[10,20][1]",
        "[10,20][-1]",
        "[10,20][0]",
        "[10,20][99]",
        "[[10,20],[30]][1][2]",
        "CAST(NULL AS INTEGER[])[1]",
        "CAST(NULL AS INTEGER[])[1:2]",
    ] {
        let expression = format!("CAST({body} AS VARCHAR)");
        let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect("valid list subscript"),
            expected, "{expression}");
    }
}

#[test]
fn bracket_list_slices_resolve_negative_bounds_from_the_end() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "[10,20,30,40][(-2):4]",
        "[10,20,30,40][1:'-2']",
        "[10,20,30,40][(-3):'-1']",
        "[10,20,30,40][(-1):'-3']",
        "[10,20,30,40][(-99):2]",
        "[10,20,30,40][3:'-99']",
        "[10,20,30,40][(-9223372036854775808):2]",
        "[10,20,30,40][1:'-9223372036854775808']",
        "CAST([] AS INTEGER[])[(-1):'-1']",
        "CAST(NULL AS INTEGER[])[(-1):'-1']",
    ] {
        let expression = format!("CAST({body} AS VARCHAR)");
        let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect("validation negative slice"),
            expected, "{expression}");
    }
}

#[test]
fn floating_list_bounds_use_checked_int64_casts() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "[10,20,30][(1e30):3]",
        "[10,20,30][(-1e30):3]",
        "[10,20,30][1:1e30]",
        "[10,20,30][(CAST('9223372036854775808' AS DOUBLE)):3]",
        "[10,20,30][(CAST('-9223372036854775808' AS DOUBLE)):3]",
        "[10,20,30][(CAST('-9223372036854777856' AS DOUBLE)):3]",
        "[10,20,30][(CAST('NaN' AS DOUBLE)):3]",
        "[10,20,30][(CAST('inf' AS DOUBLE)):3]",
        "[10,20,30][(1.9):3]",
        "[10,20,30][(-1.9):3]",
    ] {
        let expression = format!("CAST({body} AS VARCHAR)");
        let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect("validation floating bound"),
            expected, "{expression}");
    }
}

#[test]
fn overlay_numeric_bounds_match_native_checked_casts() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "OVERLAY('abc' PLACING 'Z' FROM TRUE)",
        "OVERLAY('abc' PLACING 'Z' FROM 2 FOR FALSE)",
        "OVERLAY('abc' PLACING 'Z' FROM (HASH(1) & 0) | 2)",
        "OVERLAY('abc' PLACING 'Z' FROM 2 FOR (MD5_NUMBER('a') & 0) | 1)",
        "OVERLAY('abc' PLACING 'Z' FROM MD5_NUMBER('a'))",
        "OVERLAY('abc' PLACING 'Z' FROM 2 FOR MD5_NUMBER('a'))",
        "OVERLAY('abc' PLACING 'Z' FROM 1e30)",
        "OVERLAY('abc' PLACING 'Z' FROM -1e30)",
        "OVERLAY('abc' PLACING 'Z' FROM 2 FOR 1e30)",
        "OVERLAY('abc' PLACING 'Z' FROM CAST('NaN' AS DOUBLE))",
        "OVERLAY('abc' PLACING 'Z' FROM 1.9 FOR 1.9)",
        "OVERLAY('abc' PLACING 'Z' FROM 2 FOR NULL)",
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS v")).expect(body);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(body, &data).expect("validation numeric OVERLAY"),
            expected, "{body}");
    }
    for body in [
        "OVERLAY('abc' PLACING 'Z' FROM FALSE)",
        "OVERLAY('abc' PLACING 'Z' FROM 0)",
        "OVERLAY('abc' PLACING 'Z' FROM 1 FOR -1.9)",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {body}")).is_err(), "{body}");
        assert!(adapter.evaluate_expression(body, &data).is_err(), "{body}");
    }
}

#[test]
fn overlay_text_bounds_match_native_non_strict_integer_casts() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "OVERLAY('abc' PLACING 'Z' FROM 'bad')",
        "OVERLAY('abc' PLACING 'Z' FROM 2 FOR 'bad')",
        "OVERLAY('abc' PLACING 'Z' FROM ' 2 ')",
        "OVERLAY('abc' PLACING 'Z' FROM 2 FOR ' 0 ')",
        "OVERLAY('abc' PLACING 'Z' FROM '2.0')",
        "OVERLAY('abc' PLACING 'Z' FROM '9223372036854775808')",
        "OVERLAY('abc' PLACING 'Z' FROM 2 FOR '9223372036854775808')",
        "OVERLAY('abc' PLACING 'Z' FROM '+2')",
        "OVERLAY('abc' PLACING 'Z' FROM '2' FOR '1')",
        "OVERLAY('abc' PLACING 'Z' FROM 2 FOR '0')",
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS v")).expect(body);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(body, &data).expect("validation text OVERLAY"),
            expected, "{body}");
    }
    for body in [
        "OVERLAY('abc' PLACING 'Z' FROM '0')",
        "OVERLAY('abc' PLACING 'Z' FROM '-1')",
        "OVERLAY('abc' PLACING 'Z' FROM 1 FOR '-1')",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {body}")).is_err(), "{body}");
        assert!(adapter.evaluate_expression(body, &data).is_err(), "{body}");
    }
}

#[test]
fn bracket_text_bounds_do_not_trim_before_integer_casts() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "[10,20,30][' 2 ']",
        "[10,20,30][(' 2 '):3]",
        "[10,20,30][1:' 2 ']",
        "[10,20,30]['2.0']",
        "[10,20,30]['2e0']",
        "[10,20,30]['']",
        "[10,20,30]['2']",
        "[10,20,30]['+2']",
        "[10,20,30]['-1']",
        "[10,20,30][('2'):3]",
        "[10,20,30][1:'2']",
    ] {
        let expression = format!("CAST({body} AS VARCHAR)");
        let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect("validation text bound"),
            expected, "{expression}");
    }
}

#[test]
fn temporal_bracket_bounds_use_native_physical_integer_units() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "[10,20,30][DATE '1970-01-03']",
        "[10,20,30][DATE '1970-01-01']",
        "[10,20,30][DATE '1969-12-31']",
        "[10,20,30][TIMESTAMP '1970-01-01 00:00:00.000002']",
        "[10,20,30][TIME '00:00:00.000000002']",
        "[10,20,30][(DATE '1970-01-03'):3]",
        "[10,20,30][(TIMESTAMP '1970-01-01 00:00:00.000002'):3]",
        "[10,20,30][(TIME '00:00:00.000000002'):3]",
        "[10,20,30][(DATE '1969-12-31'):3]",
    ] {
        let expression = format!("CAST({body} AS VARCHAR)");
        let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect("validation temporal bound"),
            expected, "{expression}");
    }
}

#[test]
fn overlay_temporal_bounds_share_native_integer_units() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "OVERLAY('abcd' PLACING 'Z' FROM DATE '1970-01-03')",
        "OVERLAY('abcd' PLACING 'Z' FROM 2 FOR DATE '1970-01-03')",
        "OVERLAY('abcd' PLACING 'Z' FROM TIMESTAMP '1970-01-01 00:00:00.000002')",
        "OVERLAY('abcd' PLACING 'Z' FROM 2 FOR TIMESTAMP '1970-01-01 00:00:00.000001')",
        "OVERLAY('abcd' PLACING 'Z' FROM TIME '00:00:00.000000002')",
        "OVERLAY('abcd' PLACING 'Z' FROM 2 FOR TIME '00:00:00.000000001')",
        "OVERLAY('abcd' PLACING 'Z' FROM 2 FOR DATE '1970-01-01')",
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS v")).expect(body);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(body, &data).expect("validation temporal OVERLAY"),
            expected, "{body}");
    }
    for body in [
        "OVERLAY('abcd' PLACING 'Z' FROM DATE '1970-01-01')",
        "OVERLAY('abcd' PLACING 'Z' FROM DATE '1969-12-31')",
        "OVERLAY('abcd' PLACING 'Z' FROM 2 FOR DATE '1969-12-31')",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {body}")).is_err(), "{body}");
        assert!(adapter.evaluate_expression(body, &data).is_err(), "{body}");
    }
}

#[test]
fn null_list_results_do_not_hide_invalid_subscript_expressions() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "CAST(NULL AS INTEGER[])[NOT_A_REAL_FUNCTION(1)]",
        "CAST(NULL AS INTEGER[])[(1 / 0):3]",
        "CAST(NULL AS INTEGER[])[ARRAY[1]]",
        "[[1]][99][NOT_A_REAL_FUNCTION(1)]",
        "[[1]][0][NOT_A_REAL_FUNCTION(1)]",
        "[[1]][1e30][NOT_A_REAL_FUNCTION(1)]",
        "[[1]][1:NULL][NOT_A_REAL_FUNCTION(1)]",
    ] {
        for expression in [body.to_string(), format!("({body}) IS NULL")] {
            assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(),
                "native must refuse {expression}");
            assert!(adapter.evaluate_expression(&expression, &data).is_err(),
                "validation must refuse {expression}");
        }
    }
    for body in [
        "CAST(NULL AS INTEGER[])[1]",
        "CAST(NULL AS INTEGER[])[1:3]",
        "CAST(NULL AS INTEGER[])[DATE '1970-01-03']",
        "[[1]][99][1]",
        "[[1]][0][1]",
        "[[1]][1e30][1]",
    ] {
        let expression = format!("CAST({body} AS VARCHAR)");
        let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
        assert_eq!(native.column("v").expect("v").get(0).expect("row"),
            polars::prelude::AnyValue::Null, "{expression}");
        assert_eq!(adapter.evaluate_expression(&expression, &data).expect("valid NULL subscript chain"),
            AdapterValue::Null, "{expression}");
    }
}

#[test]
fn overlay_null_arguments_do_not_hide_invalid_bounds() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "OVERLAY(CAST(NULL AS VARCHAR) PLACING 'X' FROM 0)",
        "OVERLAY('abc' PLACING CAST(NULL AS VARCHAR) FROM 0)",
        "OVERLAY('abc' PLACING 'X' FROM NULL FOR -1)",
        "OVERLAY(CAST(NULL AS VARCHAR) PLACING 'X' FROM 2 FOR -1)",
        "OVERLAY('abc' PLACING CAST(NULL AS VARCHAR) FROM 2 FOR -1)",
        "OVERLAY('abc' PLACING 'X' FROM 0 FOR NULL)",
        "OVERLAY('abc' PLACING 'X' FROM 'bad' FOR -1)",
    ] {
        for expression in [body.to_string(), format!("({body}) IS NULL")] {
            assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(),
                "native must refuse {expression}");
            assert!(adapter.evaluate_expression(&expression, &data).is_err(),
                "validation must refuse {expression}");
        }
    }
    for body in [
        "OVERLAY(CAST(NULL AS VARCHAR) PLACING 'X' FROM 1)",
        "OVERLAY('abc' PLACING CAST(NULL AS VARCHAR) FROM 1)",
        "OVERLAY('abc' PLACING 'X' FROM NULL FOR 1)",
        "OVERLAY('abc' PLACING 'X' FROM 1 FOR NULL)",
        "OVERLAY('abc' PLACING 'X' FROM 'bad' FOR 1)",
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS v")).expect(body);
        assert_eq!(native.column("v").expect("v").get(0).expect("row"),
            polars::prelude::AnyValue::Null, "{body}");
        assert_eq!(adapter.evaluate_expression(body, &data).expect("valid NULL OVERLAY"),
            AdapterValue::Null, "{body}");
    }
}

#[test]
fn string_position_aliases_cast_primitive_needles_like_position() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for name in ["STRPOS", "INSTR", "LOCATE", "CHARINDEX"] {
        for (needle, text) in [
            ("12", "'é12'"),
            ("TRUE", "'αtrue'"),
            ("1.5", "'é1.5'"),
            ("HASH(1)", "CAST(HASH(1) AS VARCHAR)"),
            ("MD5_NUMBER('a')", "CAST(MD5_NUMBER('a') AS VARCHAR)"),
            ("CAST('NaN' AS DOUBLE)", "'nan NaN'"),
            ("CAST('inf' AS DOUBLE)", "'inf Infinity'"),
            ("1e30", "'1e30 1e+30'"),
            ("1e-6", "'1e-6 0.000001'"),
            ("12", "CAST(NULL AS VARCHAR)"),
            ("DATE '2024-01-02'", "'é2024-01-02'"),
            ("TIMESTAMP '2024-01-02 03:04:05'", "'é2024-01-02 03:04:05.000000'"),
            ("TIME '03:04:05.1'", "'é03:04:05.100'"),
            ("99", "'é12'"),
            ("NULL", "'abc'"),
            ("'b'", "'abc'"),
        ] {
            let expression = if matches!(name, "LOCATE" | "CHARINDEX") {
                format!("{name}({needle}, {text})")
            } else {
                format!("{name}({text}, {needle})")
            };
            let native = engine.execute_sql(&format!("SELECT {expression} AS v")).expect(&expression);
            let expected = native.column("v").expect("v").i64().expect("position")
                .get(0).map_or(AdapterValue::Null, AdapterValue::Integer);
            assert_eq!(adapter.evaluate_expression(&expression, &data).expect("validation string position"),
                expected, "{expression}");
        }
    }
    for expression in ["STRPOS(12, NULL)", "INSTR('abc', ARRAY[1])", "LOCATE(ARRAY[1], 'abc')", "CHARINDEX(NULL, 12)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
        assert!(adapter.evaluate_expression(expression, &data).is_err(), "{expression}");
    }
}

#[test]
fn split_part_nulls_do_not_hide_invalid_argument_roles() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let engine = seaglass_sql::engine::create_engine();
    let data = row(&[]);
    for body in [
        "SPLIT_PART(CAST(NULL AS VARCHAR), 42, 1)",
        "SPLIT_PART(CAST(NULL AS VARCHAR), TRUE, 1)",
        "SPLIT_PART(CAST(NULL AS VARCHAR), DATE '2024-01-02', 1)",
        "SPLIT_PART(CAST(NULL AS VARCHAR), ',', ARRAY[1])",
        "SPLIT_PART('a,b', CAST(NULL AS VARCHAR), ARRAY[1])",
    ] {
        for expression in [body.to_string(), format!("({body}) IS NULL")] {
            assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(),
                "native must refuse {expression}");
            assert!(adapter.evaluate_expression(&expression, &data).is_err(),
                "validation must refuse {expression}");
        }
    }
    for body in [
        "SPLIT_PART(CAST(NULL AS VARCHAR), ',', 1)",
        "SPLIT_PART('a,b', CAST(NULL AS VARCHAR), 1)",
        "SPLIT_PART('a,b', ',', NULL)",
        "SPLIT_PART(CAST(NULL AS VARCHAR), ',', TRUE)",
        "SPLIT_PART('a,b', ',', 'bad')",
        "SPLIT_PART('a,b', ',', -1)",
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS v")).expect(body);
        let expected = native.column("v").expect("v").str().expect("text")
            .get(0).map_or(AdapterValue::Null, |text| AdapterValue::String(text.into()));
        assert_eq!(adapter.evaluate_expression(body, &data).expect("valid nullable SPLIT_PART"),
            expected, "{body}");
    }
}

#[test]
fn trim_and_translate_nulls_do_not_hide_invalid_text_arguments() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for body in [
        "BTRIM(NULL, 42)", "BTRIM(NULL, ARRAY[1])",
        "TRANSLATE(NULL, 42, 'x')", "TRANSLATE('a', NULL, 42)",
        "TRANSLATE(NULL, 'a', ARRAY[1])",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native must refuse {body}");
        for expression in [body.to_string(), format!("{body} IS NULL")] {
            assert!(adapter.evaluate_expression(&expression, &data).is_err(), "validation must refuse {expression}");
        }
    }
    for body in ["BTRIM(NULL, 'x')", "BTRIM('x', NULL)", "TRANSLATE(NULL, 'a', 'b')", "TRANSLATE('a', NULL, 'b')", "TRANSLATE('a', 'a', NULL)"] {
        assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::Null, "{body}");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().null_count(), 1, "{body}");
    }
    for (body, expected) in [("BTRIM('界é界', '界')", "é"), ("TRANSLATE('界é界', '界é', 'λ')", "λλ")] {
        assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::String(expected.into()));
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().str().unwrap().get(0), Some(expected));
    }
}

#[test]
fn repeat_accepts_unsigned_integer_counts_without_weakening_range_checks() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let mut data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    let count_frame = |count: &AdapterValue| match count {
        AdapterValue::Unsigned(count) => df!("count" => [*count]).unwrap(),
        AdapterValue::Unsigned128(count) => df!("count" => [*count]).unwrap(),
        AdapterValue::Boolean(count) => df!("count" => [*count]).unwrap(),
        AdapterValue::Float(count) => df!("count" => [*count]).unwrap(),
        AdapterValue::String(count) => df!("count" => [count.as_str()]).unwrap(),
        _ => unreachable!("count fixture type"),
    };
    for (source, count, expected) in [
        ("'é'", AdapterValue::Unsigned(2), AdapterValue::String("éé".into())),
        ("'é'", AdapterValue::Unsigned128(0), AdapterValue::String(String::new())),
        ("'é'", AdapterValue::Unsigned128(1), AdapterValue::String("é".into())),
        ("ARRAY[1, 2]", AdapterValue::Unsigned128(2), AdapterValue::List(vec![AdapterValue::Integer(1), AdapterValue::Integer(2), AdapterValue::Integer(1), AdapterValue::Integer(2)])),
        ("NULL", AdapterValue::Unsigned(2), AdapterValue::Null),
    ] {
        engine.register_table("t", &count_frame(&count)).unwrap();
        data.insert("count".to_string(), count);
        let body = format!("REPEAT({source}, count)");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        let result = native.column("result").unwrap();
        match &expected {
            AdapterValue::String(text) => assert_eq!(result.str().unwrap().get(0), Some(text.as_str()), "native {body}"),
            AdapterValue::Null => assert_eq!(result.null_count(), 1, "native {body}"),
            AdapterValue::List(items) => assert!(result.list().unwrap().get_as_series(0).unwrap().iter()
                .map(|item| item.extract::<i64>().map_or(AdapterValue::Null, AdapterValue::Integer)).eq(items.iter().cloned()), "native {body}"),
            _ => unreachable!("only text, list and NULL fixtures"),
        }
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), expected, "{body}");
    }
    for (source, count) in [
        ("'x'", AdapterValue::Unsigned(1_u64 << 63)),
        ("NULL", AdapterValue::Unsigned128(u128::MAX)),
        ("'x'", AdapterValue::Boolean(true)),
        ("'x'", AdapterValue::Float(2.0)),
        ("'x'", AdapterValue::String("2".into())),
    ] {
        engine.register_table("t", &count_frame(&count)).unwrap();
        data.insert("count".to_string(), count);
        let body = format!("REPEAT({source}, count)");
        assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native must refuse {body}");
        for expression in [body.clone(), format!("{body} IS NULL")] {
            assert!(adapter.evaluate_expression(&expression, &data).is_err(), "validation must refuse {expression}");
        }
    }
}

#[test]
fn unsigned_bigint_casts_match_native_boundaries_and_rounding() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for target in ["UBIGINT", "BIGINT UNSIGNED"] {
        for (source, expected) in [
            ("NULL", None), ("2", Some(2)), ("-1", None), ("-0.5", Some(0)),
            ("1.9", Some(1)), ("'1.9'", Some(2)), ("'1e2'", Some(100)),
            ("'18446744073709551615'", Some(u64::MAX)),
            ("'18446744073709551615.4'", Some(u64::MAX)),
            ("'18446744073709551615.5'", None),
            ("'18446744073709551616'", None), ("18446744073709551616.0", None),
            ("CAST('NaN' AS DOUBLE)", None), ("TRUE", Some(1)),
            ("DATE '1970-01-03'", Some(2)), ("DATE '1969-12-31'", None),
            ("TIMESTAMP '1970-01-01 00:00:00.000002'", Some(2)),
            ("TIME '00:00:00.000000002'", Some(2)),
            ("MD5_NUMBER('a') - MD5_NUMBER('a')", Some(0)),
            ("MD5_NUMBER('a')", None),
        ] {
            let body = format!("CAST({source} AS {target})");
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            assert_eq!(native.column("result").unwrap().u64().unwrap().get(0), expected, "native {body}");
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Unsigned), "{body}");
        }
    }
    for (body, expected) in [
        ("TYPEOF(CAST(NULL AS UBIGINT))", "UBIGINT"),
        ("TYPEOF(TRY_CAST('bad' AS BIGINT UNSIGNED))", "UBIGINT"),
        ("TYPEOF(CAST(ARRAY[] AS UBIGINT[]))", "UBIGINT[]"),
        ("REPEAT('é', CAST(2 AS UBIGINT))", "éé"),
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().str().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::String(expected.into()), "{body}");
    }
    let body = "CAST(ARRAY[' 2 ', '1.9', '+3', '18446744073709551615'] AS UBIGINT[])";
    let expected = vec![AdapterValue::Null, AdapterValue::Null, AdapterValue::Unsigned(3), AdapterValue::Unsigned(u64::MAX)];
    let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
    assert!(native.column("result").unwrap().list().unwrap().get_as_series(0).unwrap().u64().unwrap().iter()
        .map(|value| value.map_or(AdapterValue::Null, AdapterValue::Unsigned)).eq(expected.iter().cloned()));
    assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::List(expected));
    for body in ["CAST(ARRAY[1] AS UBIGINT)", "TRY_CAST(ARRAY[1] AS UBIGINT)", "CAST(1 AS other.UBIGINT)", "CAST(1 AS UBIGINT(2))"] {
        assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native must refuse {body}");
        assert!(adapter.evaluate_expression(body, &data).is_err(), "validation must refuse {body}");
    }
}

#[test]
fn hash_preserves_float32_type_for_try_cast() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for (source, target) in [
        ("1.23456789", "REAL"), ("'1.23456789'", "FLOAT"),
        ("'NaN'", "REAL"), ("'inf'", "FLOAT"), ("'-inf'", "REAL"),
        ("'bad'", "FLOAT"), ("NULL", "REAL"),
    ] {
        let cast = format!("HASH(CAST({source} AS {target}))");
        let try_cast = format!("HASH(TRY_CAST({source} AS {target}))");
        let native = engine.execute_sql(&format!("SELECT {cast} AS plain, {try_cast} AS attempted FROM t")).unwrap();
        let expected = native.column("plain").unwrap().u64().unwrap().get(0).unwrap();
        assert_eq!(native.column("attempted").unwrap().u64().unwrap().get(0), Some(expected), "native {try_cast}");
        for body in [cast, try_cast] {
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Unsigned(expected), "{body}");
        }
    }
}

#[test]
fn decimal_hashes_scale_boolean_values_once() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for (source, numeric, target) in [
        ("TRUE", "1", "DECIMAL(10,2)"),
        ("TRUE", "1", "NUMERIC(18,6)"),
        ("TRUE", "1", "DECIMAL(10,0)"),
        ("FALSE", "0", "DECIMAL(10,2)"),
        ("NULL", "NULL", "DECIMAL(10,2)"),
    ] {
        let body = format!("HASH(CAST({source} AS {target}))");
        let native = engine.execute_sql(&format!("SELECT {body} AS actual, HASH(CAST({numeric} AS {target})) AS expected FROM t")).unwrap();
        let expected = native.column("expected").unwrap().u64().unwrap().get(0).unwrap();
        assert_eq!(native.column("actual").unwrap().u64().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Unsigned(expected), "{body}");
    }
}

#[test]
fn decimal_hash_and_typeof_refuse_invalid_target_metadata() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for body in [
        "HASH(CAST(NULL AS DECIMAL(0,0)))",
        "HASH(CAST(1 AS NUMERIC(39,0)))",
        "HASH(CAST(NULL AS DECIMAL(2,3)))",
        "TYPEOF(CAST(NULL AS NUMERIC(0)))",
        "TYPEOF(TRY_CAST(NULL AS DECIMAL(39,0)))",
        "TYPEOF(CAST(ARRAY[] AS DECIMAL(2,3)[]))",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native must refuse {body}");
        assert!(adapter.evaluate_expression(body, &data).is_err(), "validation must refuse {body}");
    }
    for (target, expected) in [("DECIMAL(1,0)", "DECIMAL(1,0)"), ("NUMERIC(38,38)", "DECIMAL(38,38)"), ("DECIMAL", "DECIMAL(18,3)")] {
        let body = format!("TYPEOF(CAST(NULL AS {target}))");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().str().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::String(expected.into()), "{body}");
        let body = format!("HASH(CAST(NULL AS {target}))");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        let expected = native.column("result").unwrap().u64().unwrap().get(0).unwrap();
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Unsigned(expected), "{body}");
    }
}

#[test]
fn dec_alias_uses_validated_decimal_hash_and_type_metadata() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for (source, suffix) in [("'1.25'", "(10,2)"), ("TRUE", "(18,6)"), ("12", "(10)"), ("NULL", "")] {
        let body = format!("HASH(CAST({source} AS DEC{suffix}))");
        let native = engine.execute_sql(&format!("SELECT {body} AS actual, HASH(CAST({source} AS DECIMAL{suffix})) AS expected FROM t")).unwrap();
        let expected = native.column("expected").unwrap().u64().unwrap().get(0).unwrap();
        assert_eq!(native.column("actual").unwrap().u64().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Unsigned(expected), "{body}");
    }
    for (body, expected) in [
        ("TYPEOF(CAST(NULL AS DEC))", "DECIMAL(18,3)"),
        ("TYPEOF(TRY_CAST(NULL AS DEC(10)))", "DECIMAL(10,0)"),
        ("TYPEOF(CAST(ARRAY[] AS DEC(38,38)[]))", "DECIMAL(38,38)[]"),
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().str().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::String(expected.into()), "{body}");
    }
    for body in ["HASH(CAST(NULL AS DEC(0,0)))", "HASH(CAST(1 AS DEC(39)))", "TYPEOF(TRY_CAST(NULL AS DEC(2,3)))"] {
        assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native must refuse {body}");
        assert!(adapter.evaluate_expression(body, &data).is_err(), "validation must refuse {body}");
    }
}

#[test]
fn typeof_cast_metadata_does_not_hide_source_expression_errors() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::from([("value".to_string(), AdapterValue::Integer(1))]);
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("value" => [1_i64]).unwrap()).unwrap();
    for body in [
        "TYPEOF(CAST(MISSING_FUNCTION(1) AS INTEGER))",
        "TYPEOF(TRY_CAST(missing_column AS REAL))",
        "TYPEOF(CAST(1 / 0 AS DECIMAL(10,2)))",
        "TYPEOF(TRY_CAST(1 / 0 AS UBIGINT))",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native must refuse {body}");
        for expression in [body.to_string(), format!("{body} IS NOT NULL")] {
            assert!(adapter.evaluate_expression(&expression, &data).is_err(), "validation must refuse {expression}");
        }
    }
    for (body, expected) in [
        ("TYPEOF(CAST(value + 1 AS INTEGER))", "BIGINT"),
        ("TYPEOF(CAST(NULL AS DECIMAL(10,2)))", "DECIMAL(10,2)"),
        ("TYPEOF(TRY_CAST('bad' AS UBIGINT))", "UBIGINT"),
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().str().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::String(expected.into()), "{body}");
    }
}

#[test]
fn float32_casts_do_not_double_round_through_float64() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let mut engine = seaglass_sql::create_engine();
    let signed = (1_i64 << 62) + (1_i64 << 38) + 1;
    let unsigned = (1_u64 << 63) + (1_u64 << 39) + 1;
    let wide = (1_u128 << 126) + (1_u128 << 102) + 1;
    let micros = (1_i64 << 53) + (1_i64 << 29) + 1;
    let datetime = chrono::DateTime::from_timestamp_micros(micros).unwrap().format("%Y-%m-%d %H:%M:%S%.6f").to_string();
    let datetime_column = Series::new("value".into(), [micros]).cast(&DataType::Datetime(TimeUnit::Microseconds, None)).unwrap();
    let text = " 1.0000000596046448 ";
    for (value, frame, expected) in [
        (AdapterValue::Integer(signed), df!("value" => [signed]).unwrap(), f64::from(signed as f32)),
        (AdapterValue::Integer(-signed), df!("value" => [-signed]).unwrap(), f64::from(-signed as f32)),
        (AdapterValue::Unsigned(unsigned), df!("value" => [unsigned]).unwrap(), f64::from(unsigned as f32)),
        (AdapterValue::Unsigned128(wide), df!("value" => [wide]).unwrap(), f64::from(wide as f32)),
        (AdapterValue::DateTime(datetime), DataFrame::new(1, vec![datetime_column.into()]).unwrap(), f64::from(micros as f32)),
        (AdapterValue::String(text.into()), df!("value" => [text]).unwrap(), f64::from(f32::from_bits(1.0_f32.to_bits() + 1))),
    ] {
        engine.register_table("t", &frame).unwrap();
        let data = std::collections::HashMap::from([("value".to_string(), value)]);
        for body in ["CAST(value AS REAL)", "TRY_CAST(value AS FLOAT)"] {
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            assert_eq!(native.column("result").unwrap().f32().unwrap().get(0).map(f64::from), Some(expected), "native {body}");
            assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::Float(expected), "{body}: {data:?}");
        }
        let native = engine.execute_sql("SELECT CAST(value AS DOUBLE) AS result FROM t").unwrap();
        let expected = native.column("result").unwrap().f64().unwrap().get(0).unwrap();
        assert_eq!(adapter.evaluate_expression("CAST(value AS DOUBLE)", &data).unwrap(), AdapterValue::Float(expected));
    }
}

#[test]
fn native_bit_count_preserves_full_unsigned_widths() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let mut engine = seaglass_sql::create_engine();
    for (frame, rows) in [
        (df!("value" => [Some(1_u64 << 63), Some(u64::MAX), None]).unwrap(), vec![
            (AdapterValue::Unsigned(1_u64 << 63), Some(1)),
            (AdapterValue::Unsigned(u64::MAX), Some(64)),
            (AdapterValue::Null, None),
        ]),
        (df!("value" => [Some(1_u128 << 127), Some(u128::MAX), None]).unwrap(), vec![
            (AdapterValue::Unsigned128(1_u128 << 127), Some(1)),
            (AdapterValue::Unsigned128(u128::MAX), Some(128)),
            (AdapterValue::Null, None),
        ]),
    ] {
        engine.register_table("t", &frame).unwrap();
        let native = engine.execute_sql("SELECT BIT_COUNT(value) AS result FROM t").unwrap();
        for (index, (value, expected)) in rows.into_iter().enumerate() {
            assert_eq!(native.column("result").unwrap().i64().unwrap().get(index), expected);
            let data = std::collections::HashMap::from([("value".to_string(), value)]);
            assert_eq!(adapter.evaluate_expression("BIT_COUNT(value)", &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer));
        }
        assert!(engine.execute_sql("SELECT FACTORIAL(value) FROM t").is_err(), "FACTORIAL retains strict Int64 conversion");
    }
    let native = engine.execute_sql("SELECT BIT_COUNT(CAST(-1 AS BIGINT)) AS bits, FACTORIAL(5) AS factorial").unwrap();
    assert_eq!(native.column("bits").unwrap().i64().unwrap().get(0), Some(64));
    assert_eq!(native.column("factorial").unwrap().i64().unwrap().get(0), Some(120));
}

#[test]
fn floating_utilities_coerce_booleans_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for (body, expected) in [
        ("ISFINITE(TRUE)", AdapterValue::Boolean(true)),
        ("ISNAN(FALSE)", AdapterValue::Boolean(false)),
        ("ISINF(TRUE)", AdapterValue::Boolean(false)),
        ("SIGNBIT(FALSE)", AdapterValue::Boolean(false)),
        ("ATAN2(TRUE, FALSE)", AdapterValue::Float(std::f64::consts::FRAC_PI_2)),
        ("FMOD(TRUE, 2)", AdapterValue::Float(1.0)),
        ("NEXTAFTER(FALSE, TRUE)", AdapterValue::Float(f64::from_bits(1))),
        ("ATAN2(TRUE, NULL)", AdapterValue::Null),
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        let result = native.column("result").unwrap();
        match &expected {
            AdapterValue::Boolean(value) => assert_eq!(result.bool().unwrap().get(0), Some(*value), "native {body}"),
            AdapterValue::Float(value) => assert_eq!(result.f64().unwrap().get(0), Some(*value), "native {body}"),
            AdapterValue::Null => assert_eq!(result.null_count(), 1, "native {body}"),
            _ => unreachable!("fixture result type"),
        }
        assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), expected, "{body}");
    }
    let body = "FMOD(TRUE, FALSE)";
    let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
    assert!(native.column("result").unwrap().f64().unwrap().get(0).unwrap().is_nan());
    assert!(matches!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::Float(value) if value.is_nan()));
}

#[test]
fn signbit_matches_native_signed_zero_and_signed_nan_policy() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let negative_nan = f64::from_bits(f64::NAN.to_bits() | (1_u64 << 63));
    let cases = [
        (Some(0.0), Some(false)), (Some(-0.0), Some(false)),
        (Some(-1.0), Some(true)), (Some(1.0), Some(false)),
        (Some(f64::INFINITY), Some(false)), (Some(f64::NEG_INFINITY), Some(true)),
        (Some(f64::NAN), Some(false)), (Some(negative_nan), Some(true)),
        (None, None),
    ];
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("value" => cases.map(|case| case.0)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT SIGNBIT(value) AS result FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (value, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().bool().unwrap().get(index), expected, "native row {index}");
        let data = std::collections::HashMap::from([("value".to_string(), value.map_or(AdapterValue::Null, AdapterValue::Float))]);
        assert_eq!(adapter.evaluate_expression("SIGNBIT(value)", &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Boolean), "row {index}");
    }
}

#[test]
fn floating_utilities_read_dates_and_timestamps_as_physical_numbers() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for (body, expected) in [
        ("ISFINITE(DATE '1970-01-03')", AdapterValue::Boolean(true)),
        ("ISNAN(TIMESTAMP '1970-01-01 00:00:00.000002')", AdapterValue::Boolean(false)),
        ("ISINF(DATE '1970-01-03')", AdapterValue::Boolean(false)),
        ("SIGNBIT(TIMESTAMP '1969-12-31 23:59:59.999998')", AdapterValue::Boolean(true)),
        ("ATAN2(DATE '1970-01-03', 2)", AdapterValue::Float(std::f64::consts::FRAC_PI_4)),
        ("FMOD(TIMESTAMP '1969-12-31 23:59:59.999998', 3)", AdapterValue::Float(1.0)),
        ("NEXTAFTER(TIMESTAMP '1970-01-01 00:00:00.000002', 3)", AdapterValue::Float(f64::from_bits(2.0_f64.to_bits() + 1))),
        ("ATAN2(DATE '1970-01-03', NULL)", AdapterValue::Null),
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        let result = native.column("result").unwrap();
        match &expected {
            AdapterValue::Boolean(value) => assert_eq!(result.bool().unwrap().get(0), Some(*value), "native {body}"),
            AdapterValue::Float(value) => assert_eq!(result.f64().unwrap().get(0), Some(*value), "native {body}"),
            AdapterValue::Null => assert_eq!(result.null_count(), 1, "native {body}"),
            _ => unreachable!("fixture result type"),
        }
        assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), expected, "{body}");
    }
}

#[test]
fn time_numeric_coercion_uses_nanoseconds_and_keeps_exp_strict() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for (body, expected) in [
        ("SQRT(TIME '00:00:00.000000004')", AdapterValue::Float(2.0)),
        ("SIGN(TIME '00:00:00')", AdapterValue::Integer(0)),
        ("LN(TIME '00:00:00.000000001')", AdapterValue::Float(0.0)),
        ("SIN(TIME '00:00:00.000000001')", AdapterValue::Float(1.0_f64.sin())),
        ("ISFINITE(TIME '00:00:00.000000004')", AdapterValue::Boolean(true)),
        ("ISNAN(TIME '00:00:00.000000002')", AdapterValue::Boolean(false)),
        ("ISINF(TIME '00:00:00.000000002')", AdapterValue::Boolean(false)),
        ("SIGNBIT(TIME '00:00:00')", AdapterValue::Boolean(false)),
        ("ATAN2(TIME '00:00:00.000000002', 2)", AdapterValue::Float(std::f64::consts::FRAC_PI_4)),
        ("FMOD(TIME '00:00:00.000000004', 3)", AdapterValue::Float(1.0)),
        ("NEXTAFTER(TIME '00:00:00.000000002', 3)", AdapterValue::Float(f64::from_bits(2.0_f64.to_bits() + 1))),
        ("SQRT(CAST(NULL AS TIME))", AdapterValue::Null),
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        let result = native.column("result").unwrap();
        match &expected {
            AdapterValue::Boolean(value) => assert_eq!(result.bool().unwrap().get(0), Some(*value), "native {body}"),
            AdapterValue::Integer(value) => assert_eq!(result.get(0).unwrap().extract::<i64>(), Some(*value), "native {body}"),
            AdapterValue::Float(value) => assert_eq!(result.f64().unwrap().get(0), Some(*value), "native {body}"),
            AdapterValue::Null => assert_eq!(result.null_count(), 1, "native {body}"),
            _ => unreachable!("fixture result type"),
        }
        assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), expected, "{body}");
    }
    let body = "EXP(TIME '00:00:00.000000001')";
    assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err());
    assert!(adapter.evaluate_expression(body, &data).is_err());
}

#[test]
fn binary_floating_nulls_do_not_hide_invalid_operand_types() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for name in ["ATAN2", "FMOD", "NEXTAFTER"] {
        for arguments in ["NULL, ARRAY[1]", "ARRAY[1], NULL"] {
            let body = format!("{name}({arguments})");
            assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native must refuse {body}");
            for expression in [body.clone(), format!("{body} IS NULL")] {
                assert!(adapter.evaluate_expression(&expression, &data).is_err(), "validation must refuse {expression}");
            }
        }
        for arguments in ["NULL, 2", "2, NULL", "NULL, NULL", "NULL, 'bad'"] {
            let body = format!("{name}({arguments})");
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            assert_eq!(native.column("result").unwrap().null_count(), 1, "native {body}");
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Null, "{body}");
        }
    }
}

#[test]
fn bit_count_coerces_boolean_zero_and_one_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let cases = [(Some(true), Some(1)), (Some(false), Some(0)), (None, None)];
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("value" => cases.map(|case| case.0)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT BIT_COUNT(value) AS result FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (value, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(index), expected, "native row {index}");
        let data = std::collections::HashMap::from([("value".to_string(), value.map_or(AdapterValue::Null, AdapterValue::Boolean))]);
        assert_eq!(adapter.evaluate_expression("BIT_COUNT(value)", &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "row {index}");
    }
}

#[test]
fn factorial_coerces_boolean_arguments_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let cases = [(Some(false), Some(1)), (Some(true), Some(1)), (None, None)];
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("flag" => cases.map(|case| case.0)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT FACTORIAL(flag) AS result FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (flag, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(index), expected, "native row {index}");
        let data = std::collections::HashMap::from([("flag".to_string(), flag.map_or(AdapterValue::Null, AdapterValue::Boolean))]);
        assert_eq!(adapter.evaluate_expression("FACTORIAL(flag)", &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "row {index}");
    }
}

#[test]
fn gcd_lcm_coerce_boolean_operands_on_signed_and_unsigned_paths() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::from([("wide".to_string(), AdapterValue::Unsigned128(6))]);
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1], "wide" => [6_u128]).unwrap()).unwrap();
    for (arguments, gcd, lcm) in [
        ("TRUE, 6", AdapterValue::Integer(1), AdapterValue::Integer(6)),
        ("-6, FALSE", AdapterValue::Integer(6), AdapterValue::Integer(0)),
        ("TRUE, FALSE", AdapterValue::Integer(1), AdapterValue::Integer(0)),
        ("FALSE, FALSE", AdapterValue::Integer(0), AdapterValue::Integer(0)),
        ("TRUE, CAST(6 AS UBIGINT)", AdapterValue::Unsigned(1), AdapterValue::Unsigned(6)),
        ("CAST(6 AS UBIGINT), FALSE", AdapterValue::Unsigned(6), AdapterValue::Unsigned(0)),
        ("wide, TRUE", AdapterValue::Unsigned128(1), AdapterValue::Unsigned128(6)),
        ("FALSE, NULL", AdapterValue::Null, AdapterValue::Null),
    ] {
        for (name, expected) in [("GCD", gcd), ("LCM", lcm)] {
            let body = format!("{name}({arguments})");
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            let numeric = match &expected {
                AdapterValue::Integer(value) => Some(*value as u128),
                AdapterValue::Unsigned(value) => Some(u128::from(*value)),
                AdapterValue::Unsigned128(value) => Some(*value),
                AdapterValue::Null => None,
                _ => unreachable!("fixture result type"),
            };
            assert_eq!(native.column("result").unwrap().get(0).unwrap().extract::<u128>(), numeric, "native {body}");
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), expected, "scalar {body}");
        }
    }
}

#[test]
fn bit_count_truncates_floats_and_refuses_invalid_int64_casts_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let upper = i64::MAX as f64;
    let lower = i64::MIN as f64;
    let cases = [
        (Some(3.9), Some(2)),
        (Some(-3.9), Some(63)),
        (Some(-0.75), Some(0)),
        (Some(-0.0), Some(0)),
        (Some(lower), Some(1)),
        (Some(f64::from_bits(upper.to_bits() - 1)), Some(53)),
        (None, None),
    ];
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("value" => cases.map(|case| case.0)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT BIT_COUNT(value) AS result FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (value, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(index), expected, "native row {index}");
        let data = std::collections::HashMap::from([("value".to_string(), value.map_or(AdapterValue::Null, AdapterValue::Float))]);
        assert_eq!(adapter.evaluate_expression("BIT_COUNT(value)", &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "row {index}");
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, upper, f64::from_bits(lower.to_bits() + 1)] {
        engine.register_table("bad", &df!("value" => [value]).unwrap()).unwrap();
        assert!(engine.execute_sql("SELECT BIT_COUNT(value) FROM bad").is_err(), "native {value}");
        let data = std::collections::HashMap::from([("value".to_string(), AdapterValue::Float(value))]);
        assert!(adapter.evaluate_expression("BIT_COUNT(value)", &data).is_err(), "scalar {value}");
    }
}

#[test]
fn factorial_truncates_floats_and_preserves_checked_bounds_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let cases = [
        (Some(-0.75), Some(1)),
        (Some(1.9), Some(1)),
        (Some(5.9), Some(120)),
        (Some(20.9), Some(2_432_902_008_176_640_000)),
        (None, None),
    ];
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("value" => cases.map(|case| case.0)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT FACTORIAL(value) AS result FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (value, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(index), expected, "native row {index}");
        let data = std::collections::HashMap::from([("value".to_string(), value.map_or(AdapterValue::Null, AdapterValue::Float))]);
        assert_eq!(adapter.evaluate_expression("FACTORIAL(value)", &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "row {index}");
    }
    for value in [-1.1, 21.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, i64::MAX as f64, i64::MIN as f64] {
        engine.register_table("bad", &df!("value" => [value]).unwrap()).unwrap();
        assert!(engine.execute_sql("SELECT FACTORIAL(value) FROM bad").is_err(), "native {value}");
        let data = std::collections::HashMap::from([("value".to_string(), AdapterValue::Float(value))]);
        assert!(adapter.evaluate_expression("FACTORIAL(value)", &data).is_err(), "scalar {value}");
    }
}

#[test]
fn signed_gcd_lcm_truncate_floats_and_keep_checked_failures_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let upper = i64::MAX as f64;
    let safe_upper = f64::from_bits(upper.to_bits() - 1);
    let cases = [
        (Some(9.9), Some(6.2), Some(3), Some(18)),
        (Some(-9.9), Some(6.9), Some(3), Some(18)),
        (Some(0.9), Some(-6.9), Some(6), Some(0)),
        (Some(0.9), Some(-0.9), Some(0), Some(0)),
        (Some(safe_upper), Some(1.0), Some(1), Some(9_223_372_036_854_774_784)),
        (None, Some(2.0), None, None),
    ];
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("a" => cases.map(|case| case.0), "b" => cases.map(|case| case.1)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT GCD(a, b) AS gcd, LCM(a, b) AS lcm FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (a, b, gcd, lcm)) in cases.into_iter().enumerate() {
        let data = std::collections::HashMap::from([
            ("a".to_string(), a.map_or(AdapterValue::Null, AdapterValue::Float)),
            ("b".to_string(), b.map_or(AdapterValue::Null, AdapterValue::Float)),
        ]);
        for (name, expected) in [("gcd", gcd), ("lcm", lcm)] {
            assert_eq!(native.column(name).unwrap().i64().unwrap().get(index), expected, "native {name} row {index}");
            assert_eq!(adapter.evaluate_expression(&format!("{name}(a, b)"), &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "scalar {name} row {index}");
        }
    }
    for (a, b, names) in [
        (f64::NAN, 2.0, &["GCD", "LCM"][..]),
        (2.0, f64::INFINITY, &["GCD", "LCM"][..]),
        (upper, 2.0, &["GCD", "LCM"][..]),
        (i64::MIN as f64, 0.0, &["GCD"][..]),
        (i64::MIN as f64, 2.0, &["LCM"][..]),
    ] {
        engine.register_table("bad", &df!("a" => [a], "b" => [b]).unwrap()).unwrap();
        let data = std::collections::HashMap::from([("a".to_string(), AdapterValue::Float(a)), ("b".to_string(), AdapterValue::Float(b))]);
        for name in names {
            assert!(engine.execute_sql(&format!("SELECT {name}(a, b) FROM bad")).is_err(), "native {name}({a}, {b})");
            assert!(adapter.evaluate_expression(&format!("{name}(a, b)"), &data).is_err(), "scalar {name}({a}, {b})");
        }
    }
}

#[test]
fn gcd_lcm_nulls_do_not_hide_invalid_operands() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for name in ["GCD", "LCM"] {
        for invalid in ["ARRAY[1]", "'bad'", "CAST('NaN' AS DOUBLE)", "CAST('Infinity' AS DOUBLE)", "CAST('9223372036854775808' AS DOUBLE)"] {
            for arguments in [format!("NULL, {invalid}"), format!("{invalid}, NULL")] {
                let body = format!("{name}({arguments})");
                assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
                assert!(adapter.evaluate_expression(&body, &data).is_err(), "scalar {body}");
                assert!(adapter.evaluate_expression(&format!("{body} IS NULL"), &data).is_err(), "IS NULL must not hide {body}");
            }
        }
        for valid in ["2", "-2", "TRUE", "5.9", "'6'", "CAST(6 AS UBIGINT)", "NULL"] {
            for arguments in [format!("NULL, {valid}"), format!("{valid}, NULL")] {
                let body = format!("{name}({arguments})");
                let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
                assert_eq!(native.column("result").unwrap().null_count(), 1, "native {body}");
                assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Null, "scalar {body}");
            }
        }
    }
}

#[test]
fn bit_count_reads_temporal_physical_integers_without_float_rounding() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (value, expected) in [
        ("DATE '1970-01-04'", Some(2)),
        ("DATE '1969-12-29'", Some(63)),
        ("TIMESTAMP '1970-01-01 00:00:00.000003'", Some(2)),
        ("TIMESTAMP '1969-12-31 23:59:59.999997'", Some(63)),
        ("TIMESTAMP '2500-01-01 00:00:00.000001'", Some(21)),
        ("TIME '00:00:00.000000003'", Some(2)),
        ("TIME '00:00:00'", Some(0)),
        ("CAST(NULL AS DATE)", None),
    ] {
        let body = format!("BIT_COUNT({value})");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(0), expected, "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "scalar {body}");
    }
}

#[test]
fn factorial_reads_temporal_integers_and_preserves_range_checks() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (value, expected) in [
        ("DATE '1970-01-06'", Some(120)),
        ("TIMESTAMP '1970-01-01 00:00:00.000003'", Some(6)),
        ("TIME '00:00:00.000000003'", Some(6)),
        ("TIME '00:00:00'", Some(1)),
        ("DATE '1970-01-21'", Some(2_432_902_008_176_640_000)),
        ("CAST(NULL AS TIMESTAMP)", None),
    ] {
        let body = format!("FACTORIAL({value})");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(0), expected, "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "scalar {body}");
    }
    for value in [
        "DATE '1969-12-31'",
        "DATE '1970-01-22'",
        "TIMESTAMP '1969-12-31 23:59:59.999999'",
        "TIMESTAMP '2500-01-01 00:00:00.000001'",
        "TIME '00:00:00.000000021'",
    ] {
        let body = format!("FACTORIAL({value})");
        assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
        assert!(adapter.evaluate_expression(&body, &data).is_err(), "scalar {body}");
    }
}

#[test]
fn signed_gcd_lcm_read_exact_temporal_integers_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (arguments, gcd, lcm) in [
        ("DATE '1969-12-26', 4", Some(2), Some(12)),
        ("6, TIMESTAMP '1970-01-01 00:00:00.000003'", Some(3), Some(6)),
        ("TIME '00:00:00.000000003', 6", Some(3), Some(6)),
        ("DATE '1970-01-07', TIME '00:00:00.000000004'", Some(2), Some(12)),
        ("TIMESTAMP '2500-01-01 00:00:00.000001', 3", Some(1), Some(50_175_676_800_000_003)),
        ("TIME '00:00:00', 0", Some(0), Some(0)),
        ("NULL, DATE '1970-01-04'", None, None),
        ("TIME '00:00:00.000000003', NULL", None, None),
    ] {
        for (name, expected) in [("GCD", gcd), ("LCM", lcm)] {
            let body = format!("{name}({arguments})");
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            assert_eq!(native.column("result").unwrap().i64().unwrap().get(0), expected, "native {body}");
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "scalar {body}");
        }
    }
    let body = "LCM(TIMESTAMP '2500-01-01 00:00:00.000001', 1000)";
    assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native overflow");
    assert!(adapter.evaluate_expression(body, &data).is_err(), "scalar overflow");
}

#[test]
fn integer_utilities_require_strict_integer_text_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    let body = |name: &str, text: &str| {
        if matches!(name, "GCD" | "LCM") {
            format!("{name}('{text}', 3)")
        } else {
            format!("{name}('{text}')")
        }
    };
    for name in ["BIT_COUNT", "FACTORIAL", "GCD", "LCM"] {
        for text in ["3.9", "-3.9", "1e1", " 6 ", "9223372036854775808"] {
            let body = body(name, text);
            assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
            assert!(adapter.evaluate_expression(&body, &data).is_err(), "scalar {body}");
        }
    }
    for (text, bits, factorial, gcd, lcm) in [
        ("6", 2, Some(720), 3, 6),
        ("+6", 2, Some(720), 3, 6),
        ("006", 2, Some(720), 3, 6),
        ("0", 0, Some(1), 3, 0),
        ("-6", 62, None, 3, 6),
    ] {
        for (name, expected) in [("BIT_COUNT", Some(bits)), ("FACTORIAL", factorial), ("GCD", Some(gcd)), ("LCM", Some(lcm))] {
            let body = body(name, text);
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t"));
            let scalar = adapter.evaluate_expression(&body, &data);
            match expected {
                Some(expected) => {
                    assert_eq!(native.unwrap().column("result").unwrap().i64().unwrap().get(0), Some(expected), "native {body}");
                    assert_eq!(scalar.unwrap(), AdapterValue::Integer(expected), "scalar {body}");
                }
                None => assert!(native.is_err() && scalar.is_err(), "{body} must fail its factorial range check"),
            }
        }
    }
}

#[test]
fn width_bucket_coerces_boolean_and_temporal_numeric_operands_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (arguments, expected) in [
        ("TRUE, FALSE, TRUE, 2", Some(3)),
        ("FALSE, FALSE, TRUE, 2", Some(1)),
        ("0.5, FALSE, TRUE, 2", Some(2)),
        ("DATE '1970-01-04', 0, 10, 5", Some(2)),
        ("3, DATE '1970-01-01', DATE '1970-01-11', 5", Some(2)),
        ("TIMESTAMP '1969-12-31 23:59:59.999997', -10, 0, 5", Some(4)),
        ("3, TIMESTAMP '1970-01-01 00:00:00', TIMESTAMP '1970-01-01 00:00:00.000010', 5", Some(2)),
        ("TIME '00:00:00.000000003', 0, 10, 5", Some(2)),
        ("3, TIME '00:00:00', TIME '00:00:00.000000010', 5", Some(2)),
        ("CAST(NULL AS BOOLEAN), 0, 1, 2", None),
        ("'bad', FALSE, TRUE, 2", None),
    ] {
        let body = format!("WIDTH_BUCKET({arguments})");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(0), expected, "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "scalar {body}");
    }
}

#[test]
fn width_bucket_count_matches_native_checked_integer_coercion() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::from([("wide".to_string(), AdapterValue::Unsigned128(5))]);
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1], "wide" => [5_u128]).unwrap()).unwrap();
    for (count, expected) in [
        ("TRUE", Some(1)),
        ("5.9", Some(3)),
        ("'5'", Some(3)),
        ("CAST(5 AS UBIGINT)", Some(3)),
        ("wide", Some(3)),
        ("DATE '1970-01-06'", Some(3)),
        ("TIMESTAMP '1970-01-01 00:00:00.000005'", Some(3)),
        ("TIME '00:00:00.000000005'", Some(3)),
        ("NULL", None),
    ] {
        let body = format!("WIDTH_BUCKET(5, 0, 10, {count})");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(0), expected, "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "scalar {body}");
    }
    for count in [
        "FALSE", "0", "-1", "0.9", "'5.9'", "'1e1'", "' 5 '",
        "CAST('NaN' AS DOUBLE)", "CAST('Infinity' AS DOUBLE)",
        "CAST('9223372036854775808' AS DOUBLE)",
        "CAST('18446744073709551615' AS UBIGINT)",
        "DATE '1969-12-31'", "TIME '00:00:00'", "ARRAY[5]",
    ] {
        let body = format!("WIDTH_BUCKET(5, 0, 10, {count})");
        assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
        assert!(adapter.evaluate_expression(&body, &data).is_err(), "scalar {body}");
    }
}

#[test]
fn width_bucket_nulls_do_not_hide_invalid_operand_casts() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for null_index in 0..4 {
        for invalid_index in 0..4 {
            if null_index == invalid_index {
                continue;
            }
            let invalid_values = if invalid_index == 3 {
                &["ARRAY[1]", "'bad'", "CAST('NaN' AS DOUBLE)", "CAST('9223372036854775808' AS DOUBLE)"][..]
            } else {
                &["ARRAY[1]"][..]
            };
            for invalid in invalid_values {
                let mut arguments = ["5", "0", "10", "2"];
                arguments[null_index] = "NULL";
                arguments[invalid_index] = invalid;
                let body = format!("WIDTH_BUCKET({})", arguments.join(", "));
                assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
                assert!(adapter.evaluate_expression(&body, &data).is_err(), "scalar {body}");
                assert!(adapter.evaluate_expression(&format!("{body} IS NULL"), &data).is_err(), "IS NULL must not hide {body}");
            }
        }
    }
    for arguments in [
        "NULL, 0, 10, 0", "5, NULL, 10, 2", "5, 0, NULL, 2", "5, 0, 10, NULL",
        "NULL, NULL, NULL, NULL", "'bad', 0, 10, 0", "CAST('NaN' AS DOUBLE), 0, 10, NULL",
    ] {
        let body = format!("WIDTH_BUCKET({arguments})");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().null_count(), 1, "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Null, "scalar {body}");
    }
}

#[test]
fn is_numeric_rejects_nonfinite_text_but_keeps_numeric_type_semantics() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let cases = [
        (Some("NaN"), false), (Some("inf"), false), (Some("-inf"), false),
        (Some("Infinity"), false), (Some("-Infinity"), false),
        (Some("1e9999"), false), (Some(" -1e9999 "), false),
        (Some("12.5"), true), (Some(" 1e2 "), true),
        (Some("bad"), false), (Some(""), false), (None, false),
    ];
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("value" => cases.map(|case| case.0)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT IS_NUMERIC(value) AS result FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (value, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().bool().unwrap().get(index), Some(expected), "native text row {index}");
        let value = value.map_or(AdapterValue::Null, |text| AdapterValue::String(text.to_string()));
        let data = std::collections::HashMap::from([("value".to_string(), value)]);
        assert_eq!(adapter.evaluate_expression("IS_NUMERIC(value)", &data).unwrap(), AdapterValue::Boolean(expected), "scalar text row {index}");
    }
    let cases = [(Some(f64::NAN), true), (Some(f64::INFINITY), true), (Some(f64::NEG_INFINITY), true), (None, false)];
    engine.register_table("numbers", &df!("value" => cases.map(|case| case.0)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT IS_NUMERIC(value) AS result FROM numbers").unwrap();
    for (index, (value, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().bool().unwrap().get(index), Some(expected), "native numeric row {index}");
        let data = std::collections::HashMap::from([("value".to_string(), value.map_or(AdapterValue::Null, AdapterValue::Float))]);
        assert_eq!(adapter.evaluate_expression("IS_NUMERIC(value)", &data).unwrap(), AdapterValue::Boolean(expected), "scalar numeric row {index}");
    }
}

#[test]
fn time_text_casts_normalize_fractional_precision_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let cases = [
        (Some(45_296_120_000_000_i64), Some("12:34:56.120000000"), Some("12:34:56.120")),
        (Some(45_296_000_001_000), Some("12:34:56.000001000"), Some("12:34:56.000001")),
        (Some(45_296_000_000_001), Some("12:34:56.000000001"), Some("12:34:56.000000001")),
        (Some(0), Some("00:00:00.000000000"), Some("00:00:00")),
        (None, None, None),
    ];
    let times = Series::new("value".into(), cases.map(|case| case.0)).cast(&DataType::Time).unwrap();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &DataFrame::new(cases.len(), vec![times.into()]).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT CAST(value AS VARCHAR) AS result FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (_, text, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().str().unwrap().get(index), expected, "native row {index}");
        let data = std::collections::HashMap::from([("value".to_string(), text.map_or(AdapterValue::Null, |text| AdapterValue::Time(text.to_string())))]);
        assert_eq!(adapter.evaluate_expression("CAST(value AS VARCHAR)", &data).unwrap(), expected.map_or(AdapterValue::Null, |text| AdapterValue::String(text.to_string())), "scalar row {index}");
    }
}

#[test]
fn is_boolean_recognizes_unsigned_zero_one_and_rejects_other_values() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let mut engine = seaglass_sql::create_engine();
    let expected = [true, true, false, false, false];
    for (name, values, scalar) in [
        ("u64s", Series::new("value".into(), [Some(0_u64), Some(1), Some(2), Some(u64::MAX), None]),
            [AdapterValue::Unsigned(0), AdapterValue::Unsigned(1), AdapterValue::Unsigned(2), AdapterValue::Unsigned(u64::MAX), AdapterValue::Null]),
        ("u128s", Series::new("value".into(), [Some(0_u128), Some(1), Some(2), Some(u128::MAX), None]),
            [AdapterValue::Unsigned128(0), AdapterValue::Unsigned128(1), AdapterValue::Unsigned128(2), AdapterValue::Unsigned128(u128::MAX), AdapterValue::Null]),
    ] {
        engine.register_table(name, &DataFrame::new(expected.len(), vec![values.into()]).unwrap()).unwrap();
        let native = engine.execute_sql(&format!("SELECT IS_BOOLEAN(value) AS result FROM {name}")).unwrap();
        for (index, (value, expected)) in scalar.into_iter().zip(expected).enumerate() {
            assert_eq!(native.column("result").unwrap().bool().unwrap().get(index), Some(expected), "native {name} row {index}");
            let data = std::collections::HashMap::from([("value".to_string(), value)]);
            assert_eq!(adapter.evaluate_expression("IS_BOOLEAN(value)", &data).unwrap(), AdapterValue::Boolean(expected), "scalar {name} row {index}");
        }
    }
}

#[test]
fn is_date_accepts_typed_and_complete_iso_timestamps_like_native_sql() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (value, expected) in [
        ("TIMESTAMP '2024-02-29 13:45:00.123456'", true),
        ("TIMESTAMP '1969-12-31 23:59:59.999999'", true),
        ("'2024-02-29 13:45:00'", true),
        ("'2024-02-29T13:45:00.123456789'", true),
        ("'2024-02-29 13:45'", true),
        ("' 2024-02-29T13:45:00Z '", true),
        ("'2024-02-29 23:30:00-02:00'", true),
        ("'2024-02-29'", true),
        ("'2023-02-29 13:45:00'", false),
        ("'2024-02-29 25:00:00'", false),
        ("'2024-02-29 junk'", false),
        ("'02/29/2024'", false),
        ("CAST(NULL AS TIMESTAMP)", false),
        ("CAST(NULL AS VARCHAR)", false),
    ] {
        let body = format!("IS_DATE({value})");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().bool().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Boolean(expected), "scalar {body}");
    }
}

#[test]
fn is_datetime_normalizes_native_timestamp_offsets_without_relaxing_layouts() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (value, expected) in [
        ("'2024-02-29 13:45:00Z'", true),
        ("'2024-02-29 13:45:00z'", true),
        ("'2024-02-29 13:45:00.123456+02'", true),
        ("' 2024-02-29 13:45:00 +02:00 '", true),
        ("'1969-12-31 23:59:59.999999-05:30'", true),
        ("'2023-02-29 13:45:00Z'", false),
        ("'2024-02-29 25:00:00+02'", false),
        ("'2024-02-29 13:45:00+02:xx'", false),
        ("'2024-02-29 13:45:00Zjunk'", false),
        ("'2024-02-29'", false),
        ("CAST(NULL AS VARCHAR)", false),
    ] {
        let body = format!("IS_DATETIME({value})");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().bool().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Boolean(expected), "scalar {body}");
    }
}

#[test]
fn is_boolean_text_spellings_match_native_ascii_case_and_unicode_trimming() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let cases = [
        (Some("true"), true), (Some("YES"), true), (Some("1"), true),
        (Some("y"), true), (Some("T"), true), (Some("false"), true),
        (Some("NO"), true), (Some("0"), true), (Some("n"), true), (Some("F"), true),
        (Some("\u{2003}TrUe\u{202f}"), true),
        (Some("TRUＥ"), false), (Some("ＦＡＬＳＥ"), false),
        (Some("1.0"), false), (Some("-0"), false),
        (Some("true false"), false), (Some(""), false), (None, false),
    ];
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("value" => cases.map(|case| case.0)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT IS_BOOLEAN(value) AS result FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (value, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().bool().unwrap().get(index), Some(expected), "native row {index}");
        let value = value.map_or(AdapterValue::Null, |text| AdapterValue::String(text.to_string()));
        let data = std::collections::HashMap::from([("value".to_string(), value)]);
        assert_eq!(adapter.evaluate_expression("IS_BOOLEAN(value)", &data).unwrap(), AdapterValue::Boolean(expected), "scalar row {index}");
    }
}

#[test]
fn to_int_text_uses_native_integer_parsing_without_changing_cast_rounding() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let cases = [
        (Some("5.9"), None), (Some("1e1"), None),
        (Some("5"), Some(5_i64)), (Some(" +6 "), Some(6)),
        (Some("\u{2003}006\u{202f}"), Some(6)), (Some("-6"), Some(-6)),
        (Some("9223372036854775807"), Some(i64::MAX)),
        (Some("-9223372036854775808"), Some(i64::MIN)),
        (Some("9223372036854775808"), None),
        (Some("bad"), None), (Some(""), None), (None, None),
    ];
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("value" => cases.map(|case| case.0)).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT TO_INT(value) AS result FROM t").unwrap();
    let adapter = ValidationAdapter::new();
    for (index, (value, expected)) in cases.into_iter().enumerate() {
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(index), expected, "native row {index}");
        let value = value.map_or(AdapterValue::Null, |text| AdapterValue::String(text.to_string()));
        let data = std::collections::HashMap::from([("value".to_string(), value)]);
        assert_eq!(adapter.evaluate_expression("TO_INT(value)", &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "scalar row {index}");
    }
    for (body, expected) in [("CAST('5.9' AS BIGINT)", 6), ("TO_INT(5.9)", 5)] {
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(body, &std::collections::HashMap::new()).unwrap(), AdapterValue::Integer(expected), "scalar {body}");
    }
}

#[test]
fn conversion_helpers_reject_collection_operands() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let empty = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for name in ["TO_INT", "TO_FLOAT", "TO_NUMBER", "TO_BOOLEAN"] {
        for value in ["ARRAY[1]", "ARRAY[NULL]", "ARRAY[ARRAY[1]]"] {
            let body = format!("{name}({value})");
            assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
            assert!(adapter.evaluate_expression(&body, &empty).is_err(), "scalar {body}");
            assert!(adapter.evaluate_expression(&format!("{body} IS NULL"), &empty).is_err(), "IS NULL must not hide {body}");
        }
        for value in ["'bad'", "NULL"] {
            let body = format!("{name}({value})");
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            assert_eq!(native.column("result").unwrap().null_count(), 1, "native {body}");
            assert_eq!(adapter.evaluate_expression(&body, &empty).unwrap(), AdapterValue::Null, "scalar {body}");
        }
    }
    let record = AnyValue::StructOwned(Box::new((
        vec![AnyValue::Int64(1)], vec![Field::new("a".into(), DataType::Int64)],
    )));
    let records = Series::from_any_values("value".into(), &[record], true).unwrap();
    let records = DataFrame::new(1, vec![records.into()]).unwrap();
    let data = std::collections::HashMap::from([("value".to_string(), AdapterValue::Struct(vec![AdapterValue::Integer(1)]))]);
    for height in [0, 1] {
        engine.register_table("records", &records.slice(0, height)).unwrap();
        for name in ["TO_INT", "TO_FLOAT", "TO_NUMBER", "TO_BOOLEAN"] {
            let body = format!("{name}(value)");
            assert!(engine.execute_sql(&format!("SELECT {body} FROM records")).is_err(), "native {body}, {height} rows");
            assert!(engine.execute_sql(&format!("SELECT {body} IS NULL FROM records")).is_err(), "native IS NULL must not hide {body}, {height} rows");
            assert!(adapter.evaluate_expression(&body, &data).is_err(), "scalar {body}");
            assert!(adapter.evaluate_expression(&format!("{body} IS NULL"), &data).is_err(), "IS NULL must not hide {body}");
        }
    }
}

#[test]
fn str_to_date_matches_native_mysql_formats_and_temporal_types() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (text, format, expected) in [
        ("2024-03-05", "%Y-%m-%d", AdapterValue::Date("2024-03-05".into())),
        ("March 5, 2024", "%M %e, %Y", AdapterValue::Date("2024-03-05".into())),
        ("3/5/24", "%c/%e/%y", AdapterValue::Date("2024-03-05".into())),
        ("2024-065", "%Y-%j", AdapterValue::Date("2024-03-05".into())),
        ("2024-03-05 %i", "%Y-%m-%d %%i", AdapterValue::Date("2024-03-05".into())),
        ("2024-03-05 07:08:09", "%Y-%m-%d %H:%i:%s", AdapterValue::DateTime("2024-03-05 07:08:09".into())),
        ("March 5 2024 07:08:09 PM", "%M %e %Y %r", AdapterValue::DateTime("2024-03-05 19:08:09".into())),
        ("2024-03-05 7:08:09", "%Y-%m-%d %k:%i:%s", AdapterValue::DateTime("2024-03-05 07:08:09".into())),
        ("2024-03-05 7:08:09 PM", "%Y-%m-%d %l:%i:%s %p", AdapterValue::DateTime("2024-03-05 19:08:09".into())),
        ("2024-03-05 07:08:09.123456", "%Y-%m-%d %H:%i:%s.%f", AdapterValue::DateTime("2024-03-05 07:08:09.123456".into())),
        ("07:08:09", "%H:%i:%s", AdapterValue::Time("07:08:09".into())),
        ("07:08:09.123456", "%H:%i:%s.%f", AdapterValue::Time("07:08:09.123456".into())),
        ("19:08:09", "%T", AdapterValue::Time("19:08:09".into())),
        ("07:08:09 PM", "%r", AdapterValue::Time("19:08:09".into())),
        ("7:08:09", "%k:%i:%s", AdapterValue::Time("07:08:09".into())),
        ("7:08:09 PM", "%l:%i:%s %p", AdapterValue::Time("19:08:09".into())),
    ] {
        let body = format!("STR_TO_DATE('{text}', '{format}')");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap_or_else(|error| panic!("native {body}: {error}"));
        let dtype = match &expected {
            AdapterValue::Date(_) => DataType::Date,
            AdapterValue::Time(_) => DataType::Time,
            AdapterValue::DateTime(_) => DataType::Datetime(TimeUnit::Microseconds, None),
            _ => unreachable!(),
        };
        assert_eq!(native.column("result").unwrap().dtype(), &dtype, "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), expected, "scalar {body}");
        let body = format!("CAST({body} AS VARCHAR)");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::String(native.column("result").unwrap().str().unwrap().get(0).unwrap().into()), "text {body}");
    }
    for body in [
        "STR_TO_DATE('2024-03-05')",
        "STR_TO_DATE('2024-03-05', '%F')",
        "STR_TO_DATE('2024-03-05', 'YYYY-MM-DD')",
        "STR_TO_DATE('2024-03-05', '%Y-%m-%d%')",
        "STR_TO_DATE('2024-02-30', '%Y-%m-%d')",
        "STR_TO_DATE('25:08:09', '%H:%i:%s')",
        "STR_TO_DATE(CAST(NULL AS VARCHAR), '%F')",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
        assert!(adapter.evaluate_expression(body, &data).is_err(), "scalar {body}");
        assert!(adapter.evaluate_expression(&format!("{body} IS NULL"), &data).is_err(), "IS NULL must not hide {body}");
    }
    let body = "STR_TO_DATE(CAST(NULL AS VARCHAR), '%Y-%m-%d')";
    let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
    assert!(native.column("result").unwrap().get(0).unwrap().is_null());
    assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::Null);
}

#[test]
fn formatted_temporal_helpers_validate_arguments_before_null_propagation() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for name in ["TO_DATE", "TO_TIMESTAMP", "TO_DATETIME"] {
        for arguments in [
            "CAST(NULL AS VARCHAR), ARRAY[1]",
            "CAST(NULL AS VARCHAR), 1",
            "CAST(NULL AS VARCHAR), NULL",
            "'2024-03-05', NULL",
            "ARRAY[1], NULL",
            "CAST(NULL AS VARCHAR), 'Q'",
        ] {
            let body = format!("{name}({arguments})");
            assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
            assert!(adapter.evaluate_expression(&body, &data).is_err(), "scalar {body}");
            assert!(adapter.evaluate_expression(&format!("{body} IS NULL"), &data).is_err(), "IS NULL must not hide {body}");
        }
        for format in ["YYYY-MM-DD", "%Y-%m-%d"] {
            let body = format!("{name}(CAST(NULL AS VARCHAR), '{format}')");
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            assert!(native.column("result").unwrap().get(0).unwrap().is_null(), "native {body}");
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Null, "scalar {body}");
        }
    }
}

#[test]
fn temporal_formatters_reject_nontext_formats_instead_of_returning_null() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (name, temporal, null_temporal, format, expected) in [
        ("DATE_FORMAT", "TIMESTAMP '2024-03-05 07:08:09'", "CAST(NULL AS TIMESTAMP)", "%Y-%m-%d %H:%i:%s", "2024-03-05 07:08:09"),
        ("TIME_FORMAT", "TIME '07:08:09'", "CAST(NULL AS TIME)", "%H:%i:%s", "07:08:09"),
        ("TO_CHAR", "TIMESTAMP '2024-03-05 07:08:09'", "CAST(NULL AS TIMESTAMP)", "YYYY-MM-DD HH24:MI:SS", "2024-03-05 07:08:09"),
        ("STRFTIME", "TIMESTAMP '2024-03-05 07:08:09'", "CAST(NULL AS TIMESTAMP)", "%Y-%m-%d %H:%M:%S", "2024-03-05 07:08:09"),
    ] {
        for temporal in [temporal, null_temporal] {
            for format in ["ARRAY[1]", "1", "TRUE", "NULL"] {
                let body = format!("{name}({temporal}, {format})");
                assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
                assert!(adapter.evaluate_expression(&body, &data).is_err(), "scalar {body}");
                assert!(adapter.evaluate_expression(&format!("{body} IS NULL"), &data).is_err(), "IS NULL must not hide {body}");
            }
        }
        let body = format!("{name}({temporal}, '{format}')");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().str().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::String(expected.into()), "scalar {body}");
        let body = format!("{name}({null_temporal}, '{format}')");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert!(native.column("result").unwrap().get(0).unwrap().is_null(), "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Null, "scalar {body}");
    }
}

#[test]
fn date_truncation_validates_units_before_null_propagation() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for name in ["DATE_TRUNC", "DATETRUNC"] {
        for temporal in ["CAST(NULL AS TIMESTAMP)", "TIMESTAMP '2024-03-05 07:08:09'"] {
            for unit in ["'fortnight'", "ARRAY[1]", "1", "TRUE", "NULL"] {
                let body = format!("{name}({unit}, {temporal})");
                assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native {body}");
                assert!(adapter.evaluate_expression(&body, &data).is_err(), "scalar {body}");
                assert!(adapter.evaluate_expression(&format!("{body} IS NULL"), &data).is_err(), "IS NULL must not hide {body}");
            }
        }
        for (unit, expected) in [
            ("YEAR", "2024-01-01 00:00:00"), ("yr", "2024-01-01 00:00:00"),
            ("mon", "2024-03-01 00:00:00"), ("weekofyear", "2024-03-04 00:00:00"),
            ("d", "2024-03-05 00:00:00"), ("hr", "2024-03-05 07:00:00"),
            ("min", "2024-03-05 07:08:00"), ("sec", "2024-03-05 07:08:09"),
            ("ms", "2024-03-05 07:08:09.123"), ("us", "2024-03-05 07:08:09.123456"),
        ] {
            let body = format!("{name}('{unit}', TIMESTAMP '2024-03-05 07:08:09.123456')");
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::DateTime(expected.into()), "scalar {body}");
            let native = engine.execute_sql(&format!("SELECT CAST({body} AS VARCHAR) AS result FROM t")).unwrap();
            assert_eq!(adapter.evaluate_expression(&format!("CAST({body} AS VARCHAR)"), &data).unwrap(), AdapterValue::String(native.column("result").unwrap().str().unwrap().get(0).unwrap().into()), "text {body}");
            let body = format!("{name}('{unit}', CAST(NULL AS TIMESTAMP))");
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            assert!(native.column("result").unwrap().get(0).unwrap().is_null(), "native {body}");
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Null, "scalar {body}");
        }
    }
}

#[test]
fn era_returns_numeric_results_for_arithmetic_and_era_boundaries() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (value, expected) in [
        ("DATE '-0001-01-01'", 0_i64),
        ("DATE '0000-01-01'", 0),
        ("DATE '0001-01-01'", 1),
        ("DATE '2024-03-05'", 1),
        ("TIMESTAMP '2024-03-05 07:08:09'", 1),
    ] {
        for (body, expected) in [
            (format!("ERA({value})"), expected),
            (format!("ERA({value}) + 1"), expected + 1),
        ] {
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            assert!(native.column("result").unwrap().dtype().is_integer(), "native {body}");
            assert_eq!(native.column("result").unwrap().cast(&DataType::Int64).unwrap().i64().unwrap().get(0), Some(expected), "native {body}");
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Integer(expected), "scalar {body}");
        }
    }
    for value in ["CAST(NULL AS DATE)", "CAST(NULL AS TIMESTAMP)"] {
        let body = format!("ERA({value})");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert!(native.column("result").unwrap().dtype().is_integer());
        assert!(native.column("result").unwrap().get(0).unwrap().is_null());
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Null);
    }
}

#[test]
fn to_string_preserves_time_fractions_like_native_casts() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1]).unwrap()).unwrap();
    for (time, expected) in [
        ("00:00:00", "00:00:00"),
        ("07:08:09.120", "07:08:09.120"),
        ("07:08:09.123400", "07:08:09.123400"),
        ("07:08:09.123456789", "07:08:09.123456789"),
        ("07:08:09.120000000", "07:08:09.120"),
        ("23:59:59.999999999", "23:59:59.999999999"),
    ] {
        let body = format!("TO_STRING(TIME '{time}')");
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().str().unwrap().get(0), Some(expected), "native {body}");
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::String(expected.into()), "scalar {body}");
    }
    let body = "TO_STRING(CAST(NULL AS TIME))";
    let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
    assert!(native.column("result").unwrap().get(0).unwrap().is_null());
    assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), AdapterValue::Null);
}

#[test]
fn epoch_ns_preserves_physical_nanoseconds_and_refuses_overflow() {
    use polars::prelude::*;
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    use seaglass_sql::engine::SqlEngine;
    let adapter = ValidationAdapter::new();
    let timestamps = Series::new("ts".into(), &[Some(123_456_789_i64), Some(-123_456_789), Some(i64::MAX), Some(i64::MIN), None])
        .cast(&DataType::Datetime(TimeUnit::Nanoseconds, None)).unwrap();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &DataFrame::new(5, vec![timestamps.into()]).unwrap()).unwrap();
    let native = engine.execute_sql("SELECT EPOCH_NS(ts) AS result FROM t").unwrap();
    let expected = [Some(123_456_789_i64), Some(-123_456_789), Some(i64::MAX), Some(i64::MIN), None];
    assert_eq!(native.column("result").unwrap().i64().unwrap().iter().collect::<Vec<_>>(), expected);
    for (text, expected) in [
        ("1970-01-01 00:00:00.123456789", 123_456_789_i64),
        ("1969-12-31 23:59:59.876543211", -123_456_789),
        ("2262-04-11 23:47:16.854775807", i64::MAX),
        ("1677-09-21 00:12:43.145224192", i64::MIN),
    ] {
        let data = std::collections::HashMap::from([("ts".into(), AdapterValue::DateTime(text.into()))]);
        assert_eq!(adapter.evaluate_expression("EPOCH_NS(ts)", &data).unwrap(), AdapterValue::Integer(expected), "{text}");
    }
    let data = std::collections::HashMap::new();
    engine.register_table("one", &df!("id" => [1]).unwrap()).unwrap();
    for body in [
        "EPOCH_NS(DATE '3000-01-01')",
        "EPOCH_NS(TIMESTAMP '3000-01-01 00:00:00')",
        "EPOCH_NS(DATE '1000-01-01')",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {body} FROM one")).is_err(), "native {body}");
        assert!(adapter.evaluate_expression(body, &data).is_err(), "scalar {body}");
        assert!(adapter.evaluate_expression(&format!("{body} IS NULL"), &data).is_err(), "IS NULL must not hide {body}");
    }
    for (body, expected) in [
        ("EPOCH_NS(DATE '1970-01-02')", Some(86_400_000_000_000_i64)),
        ("EPOCH_NS(TIME '00:00:00.123456789')", Some(123_456_789)),
        ("EPOCH_NS(CAST(NULL AS TIMESTAMP))", None),
    ] {
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM one")).unwrap();
        assert_eq!(native.column("result").unwrap().i64().unwrap().get(0), expected, "native {body}");
        assert_eq!(adapter.evaluate_expression(body, &data).unwrap(), expected.map_or(AdapterValue::Null, AdapterValue::Integer), "scalar {body}");
    }
}
