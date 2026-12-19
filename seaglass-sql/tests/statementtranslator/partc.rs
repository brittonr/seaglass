fn special_scalar_aggregate_inputs() -> std::collections::HashMap<String, DataFrame> {
    single_table("t", must_ok(df! {
        "bucket" => [1_i64, 1, 2], "amount" => [1.25_f64, 2.5, 6.75],
        "name" => ["alpha", "beta", "gamma"], "day" => ["2024-01-01", "2025-01-01", "2026-01-01"],
    }, "special scalar aggregate inputs"))
}

fn sort_position_inputs() -> std::collections::HashMap<String, DataFrame> {
    single_table("t", must_ok(df! { "id" => [3_i64, 1, 2], "amount" => [20_i64, 30, 10] }, "sort position input"))
}

#[test]
fn pattern_predicates_accept_null_typed_inputs_and_preserve_cardinality() {
    let frame = must_ok(DataFrame::new(3, vec![Column::full_null("value".into(), 3, &DataType::Null)]), "Null-typed pattern input");
    let inputs = single_table("t", frame);
    for operator in ["LIKE", "ILIKE", "SIMILAR TO", "NOT LIKE", "NOT ILIKE", "NOT SIMILAR TO"] {
        for input in ["value", "NULL"] {
            for (filter, rows) in [("", 3), (" WHERE 1=0", 0)] {
                let query = format!("SELECT {input} {operator} 'a%' AS matched FROM t{filter}");
                let output = execute(&query, &inputs);
                assert_eq!(must_ok(named_column(&output, "matched").bool(), "nullable Boolean pattern output").iter().collect::<Vec<_>>(), vec![None; rows], "{query}");
            }
        }
    }
}

#[test]
fn pattern_predicates_still_reject_nonstring_inputs_even_without_rows() {
    let inputs = single_table("t", must_ok(df! { "value" => [1_i64, 2, 3] }, "integer pattern input"));
    for operator in ["LIKE", "ILIKE", "SIMILAR TO", "NOT LIKE", "NOT ILIKE", "NOT SIMILAR TO"] {
        for filter in ["", " WHERE 1=0"] {
            let query = format!("SELECT value {operator} 'a%' AS matched FROM t{filter}");
            let error = execute_err(&query, &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::EvaluationError(_)), "{query}: {error}");
        }
    }
}

#[test]
fn negative_integer_literals_keep_the_full_signed_range_exact() {
    let inputs = sort_position_inputs();
    for expression in ["-9223372036854775808", "-(9223372036854775808)", "-(+(9223372036854775808))"] {
        let minimum = execute(&format!("SELECT {expression} AS value FROM t"), &inputs);
        assert_eq!(column_i64_values(&minimum, "value"), vec![i64::MIN; 3], "{expression}");
        let adjacent = execute(&format!("SELECT {expression} + 1 AS value FROM t"), &inputs);
        assert_eq!(column_i64_values(&adjacent, "value"), vec![i64::MIN + 1; 3], "{expression}");
    }
    for (expression, expected) in [("-1.5", -1.5), ("-(+1.5)", -1.5), ("-(-1.5)", 1.5), ("-1e3", -1000.0)] {
        let output = execute(&format!("SELECT {expression} AS value FROM t"), &inputs);
        assert_eq!(must_ok(named_column(&output, "value").f64(), "negative floating literal").iter().collect::<Vec<_>>(), vec![Some(expected); 3], "{expression}");
    }
}

#[test]
fn minimum_integer_literal_overflow_is_not_hidden_by_float_promotion() {
    let inputs = sort_position_inputs();
    for expression in ["ABS(-9223372036854775808)", "-(-9223372036854775808)", "-(+(-9223372036854775808))", "-(-(-9223372036854775808))", "-9223372036854775808 - 1", "-9223372036854775808 * -1"] {
        let query = format!("SELECT {expression} AS value FROM t");
        let error = execute_err(&query, &inputs);
        assert!(matches!(error, seaglass_sql::ExpressionError::EvaluationError(_)), "{expression}: {error}");
    }
}

#[test]
fn literal_abs_signed_minimum_returns_errors_instead_of_optimizer_panics() {
    let inputs = sort_position_inputs();
    for (sql_type, minimum) in [("TINYINT", "-128"), ("SMALLINT", "-2147483648"), ("BIGINT", "-9223372036854775808")] {
        let expression = format!("ABS(CAST('{minimum}' AS {sql_type}))");
        for query in [format!("SELECT {expression} AS value FROM t"), format!("SELECT id FROM t ORDER BY {expression}")] {
            let error = execute_err(&query, &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::EvaluationError(_)), "{query}: {error}");
        }
    }
}

#[test]
fn literal_integer_arithmetic_overflow_reaches_runtime_guards() {
    let inputs = sort_position_inputs();
    for (sql_type, minimum, maximum) in [
        ("TINYINT", "-128", "127"),
        ("SMALLINT", "-2147483648", "2147483647"),
        ("BIGINT", "-9223372036854775808", "9223372036854775807"),
        ("INT UNSIGNED", "0", "4294967295"),
        ("BIGINT UNSIGNED", "0", "18446744073709551615"),
    ] {
        for (left, operator, right) in [(maximum, "+", "1"), (minimum, "-", "1"), (maximum, "*", "2")] {
            let query = format!("SELECT CAST('{left}' AS {sql_type}) {operator} CAST('{right}' AS {sql_type}) AS value FROM t");
            let error = execute_err(&query, &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::EvaluationError(_)), "{query}: {error}");
        }
    }
}

#[test]
fn representable_literal_arithmetic_retains_exact_results() {
    let inputs = sort_position_inputs();
    for (expression, expected) in [
        ("ABS(CAST('-9223372036854775807' AS BIGINT))", i64::MAX),
        ("CAST('9223372036854775806' AS BIGINT) + CAST(1 AS BIGINT)", i64::MAX),
        ("CAST('-9223372036854775807' AS BIGINT) - CAST(1 AS BIGINT)", i64::MIN),
        ("CAST('-4611686018427387904' AS BIGINT) * CAST(2 AS BIGINT)", i64::MIN),
    ] {
        let output = execute(&format!("SELECT {expression} AS value FROM t"), &inputs);
        assert_eq!(column_i64_values(&output, "value"), vec![expected; 3], "{expression}");
    }
    let floating = execute("SELECT CAST('1.5' AS DOUBLE) * CAST(2 AS DOUBLE) + CAST('0.5' AS DOUBLE) - CAST(1 AS DOUBLE) AS value FROM t", &inputs);
    assert_eq!(must_ok(named_column(&floating, "value").f64(), "floating literal arithmetic").iter().collect::<Vec<_>>(), vec![Some(2.5); 3]);
}

#[test]
fn invalid_order_positions_fail_across_plain_distinct_aggregate_and_set_paths() {
    let inputs = sort_position_inputs();
    for position in ["0", "(0)", "999", "18446744073709551616"] {
        for filter in ["", " WHERE 1=0"] {
            for query in [
                format!("SELECT id FROM t{filter} ORDER BY {position}"),
                format!("SELECT DISTINCT id FROM t{filter} ORDER BY {position}"),
                format!("SELECT COUNT(*) AS rows FROM t{filter} ORDER BY {position}"),
                format!("SELECT id, COUNT(*) AS rows FROM t{filter} GROUP BY id ORDER BY {position}"),
                format!("SELECT id FROM t{filter} UNION ALL SELECT id FROM t{filter} ORDER BY {position}"),
            ] {
                let error = execute_err(&query, &inputs);
                if matches!(position, "0" | "(0)") {
                    assert!(matches!(error, seaglass_sql::ExpressionError::SyntaxError(_)), "{query}: {error}");
                } else {
                    assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{query}: {error}");
                }
            }
        }
    }
}

#[test]
fn plain_order_positions_use_select_expressions_without_reapplying_aliases() {
    let inputs = sort_position_inputs();
    let shadowed = execute("SELECT amount AS id, id AS amount FROM t ORDER BY 2", &inputs);
    assert_eq!(column_i64_values(&shadowed, "amount"), vec![1, 2, 3]);
    assert_eq!(column_i64_values(&shadowed, "id"), vec![30, 10, 20]);
    let alias = execute("SELECT amount AS id, id AS amount FROM t ORDER BY amount", &inputs);
    assert_eq!(column_i64_values(&alias, "id"), vec![30, 10, 20]);
    let computed = execute("SELECT -amount AS negative, id FROM t ORDER BY ((1))", &inputs);
    assert_eq!(column_i64_values(&computed, "negative"), vec![-30, -20, -10]);
    assert_eq!(column_i64_values(&computed, "id"), vec![1, 3, 2]);
    let wildcard = execute("SELECT * FROM t ORDER BY 2", &inputs);
    assert_eq!(column_i64_values(&wildcard, "id"), vec![2, 3, 1]);
}

#[test]
fn sort_positions_resolve_grouped_distinct_and_union_outputs() {
    let inputs = special_scalar_aggregate_inputs();
    let grouped = execute("SELECT bucket, COUNT(*) AS rows FROM t GROUP BY bucket ORDER BY ((2)), 1 DESC", &inputs);
    assert_eq!(column_i64_values(&grouped, "bucket"), vec![2, 1]);
    assert_eq!(column_i64_values(&grouped, "rows"), vec![1, 2]);
    let unnamed = execute("SELECT bucket, COUNT(*) FROM t GROUP BY bucket ORDER BY 2", &inputs);
    assert_eq!(column_i64_values(&unnamed, "bucket"), vec![2, 1]);
    let computed = execute("SELECT bucket + 1, COUNT(*) FROM t GROUP BY 1 ORDER BY 1 DESC", &inputs);
    assert_eq!(must_ok(computed.columns()[0].i64(), "unnamed computed sort key").iter().collect::<Vec<_>>(), vec![Some(3), Some(2)]);
    let distinct = execute("SELECT DISTINCT bucket AS key FROM t ORDER BY (1) DESC", &inputs);
    assert_eq!(column_i64_values(&distinct, "key"), vec![2, 1]);
    let union = execute("SELECT bucket AS key FROM t UNION ALL SELECT bucket FROM t ORDER BY ((1)) DESC", &inputs);
    assert_eq!(column_i64_values(&union, "key"), vec![2, 2, 1, 1, 1, 1]);
}

#[test]
fn constant_selected_sort_keys_preserve_source_rows_and_secondary_ordering() {
    let inputs = sort_position_inputs();
    let ordered = execute("SELECT 'batch' AS label, id FROM t ORDER BY 1, 2 DESC", &inputs);
    assert_eq!(column_string_values(&ordered, "label"), vec!["batch"; 3]);
    assert_eq!(column_i64_values(&ordered, "id"), vec![3, 2, 1]);
    let empty = execute("SELECT 'batch' AS label, id FROM t WHERE 1=0 ORDER BY 1, 2", &inputs);
    assert_eq!(empty.height(), 0);
    assert_eq!(named_column(&empty, "label").dtype(), &DataType::String);
}

#[test]
fn invalid_group_ordinals_are_refused_even_without_input_rows() {
    let inputs = special_scalar_aggregate_inputs();
    for position in ["0", "(0)", "2", "(2)", "18446744073709551616", "999999999999999999999999999999999999999"] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT COUNT(*) AS rows FROM t{filter} GROUP BY {position}"), &inputs);
            if matches!(position, "0" | "(0)") {
                assert!(matches!(error, seaglass_sql::ExpressionError::SyntaxError(_)), "{error}");
            } else {
                assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{error}");
            }
        }
    }
}

#[test]
fn valid_group_ordinals_resolve_aliased_and_computed_select_items() {
    let inputs = special_scalar_aggregate_inputs();
    for position in ["2", "((2))"] {
        let second = execute(&format!("SELECT SUM(amount) AS total, bucket AS key FROM t GROUP BY {position} ORDER BY key"), &inputs);
        assert_eq!(column_i64_values(&second, "key"), vec![1, 2]);
        assert_eq!(must_ok(named_column(&second, "total").f64(), "ordinal totals").iter().collect::<Vec<_>>(), vec![Some(3.75), Some(6.75)]);
    }
    let computed = execute("SELECT bucket + 1 AS key, COUNT(*) AS rows FROM t GROUP BY 1 ORDER BY key", &inputs);
    assert_eq!(column_i64_values(&computed, "key"), vec![2, 3]);
    assert_eq!(column_i64_values(&computed, "rows"), vec![2, 1]);
}

#[test]
fn grouping_keys_refuse_aggregates_referenced_directly_or_by_position() {
    let inputs = special_scalar_aggregate_inputs();
    for (projection, group) in [
        ("COUNT(*) AS rows", "1"), ("COUNT(*) AS rows", "SUM(amount)"),
        ("bucket, SUM(amount) AS total", "2"), ("COUNT(*) AS rows", "CEIL(SUM(amount))"),
    ] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT {projection} FROM t{filter} GROUP BY {group}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{projection}: {group}: {error}");
        }
    }
}

#[test]
fn nonpositional_constant_group_keys_and_literal_select_targets_keep_group_cardinality() {
    let inputs = special_scalar_aggregate_inputs();
    for filter in ["", " WHERE 1=0"] {
        for group in ["CAST(0 AS BIGINT)", "(1 + 1)", "0.5", "CAST(0 AS BIGINT), (1 + 1)"] {
            let result = execute(&format!("SELECT COUNT(*) AS rows FROM t{filter} GROUP BY {group}"), &inputs);
            assert_eq!(column_i64_values(&result, "rows"), if filter.is_empty() { vec![3] } else { vec![] });
        }
        let constant = execute(&format!("SELECT 'batch' AS label, COUNT(*) AS rows FROM t{filter} GROUP BY 1"), &inputs);
        assert_eq!(column_string_values(&constant, "label"), if filter.is_empty() { vec!["batch"] } else { vec![] });
        assert_eq!(column_i64_values(&constant, "rows"), if filter.is_empty() { vec![3] } else { vec![] });
    }
    let named = single_table("named", must_ok(df!("repeat" => [1_i64, 1, 2]), "repeat-named grouping input"));
    let result = execute("SELECT \"repeat\", COUNT(*) AS rows FROM named GROUP BY \"repeat\", CAST(0 AS BIGINT) ORDER BY \"repeat\"", &named);
    assert_eq!(column_i64_values(&result, "repeat"), vec![1, 2]);
    assert_eq!(column_i64_values(&result, "rows"), vec![2, 1]);
}

#[test]
fn whole_table_aggregates_allow_constant_projections_on_nonempty_and_empty_input() {
    let inputs = special_scalar_aggregate_inputs();
    for filter in ["", " WHERE 1=0"] {
        let result = execute(&format!("SELECT 'batch' AS label, COUNT(*) AS rows, \
            CAST(2 + 3 AS BIGINT) AS score, UPPER('ready') AS status, \
            CAST(NULL AS BIGINT) AS missing, DATE '2024-01-01' AS fixed_day FROM t{filter}"), &inputs);
        assert_eq!(result.height(), 1);
        assert_eq!(column_string_values(&result, "label"), vec!["batch"]);
        assert_eq!(column_i64_values(&result, "rows"), vec![if filter.is_empty() { 3 } else { 0 }]);
        assert_eq!(column_i64_values(&result, "score"), vec![5]);
        assert_eq!(column_string_values(&result, "status"), vec!["READY"]);
        assert_eq!(named_column(&result, "missing").dtype(), &DataType::Int64);
        assert_eq!(named_column(&result, "missing").null_count(), 1);
        assert_eq!(named_column(&result, "fixed_day").dtype(), &DataType::Date);
        let day = must_ok(named_column(&result, "fixed_day").cast(&DataType::String), "fixed date text");
        assert_eq!(must_ok(day.str(), "fixed date string").get(0), Some("2024-01-01"));
    }
    let unnamed = execute("SELECT 'batch', COUNT(*) FROM t", &inputs);
    assert_eq!(unnamed.width(), 2);
    assert_eq!(must_ok(unnamed.columns()[0].str(), "unnamed constant").get(0), Some("batch"));
    assert_eq!(must_ok(unnamed.columns()[1].i64(), "unnamed count").get(0), Some(3));
}

#[test]
fn grouped_constants_preserve_projection_order_and_group_cardinality() {
    let inputs = special_scalar_aggregate_inputs();
    let result = execute("SELECT 'batch' AS label, bucket, COUNT(*) AS rows, UPPER('ready') AS status \
        FROM t GROUP BY bucket ORDER BY bucket", &inputs);
    assert_eq!(column_string_values(&result, "label"), vec!["batch", "batch"]);
    assert_eq!(column_i64_values(&result, "bucket"), vec![1, 2]);
    assert_eq!(column_i64_values(&result, "rows"), vec![2, 1]);
    assert_eq!(column_string_values(&result, "status"), vec!["READY", "READY"]);
    assert_eq!(result.columns().iter().map(|column| column.name().as_str()).collect::<Vec<_>>(), vec!["label", "bucket", "rows", "status"]);
    for filter in ["", " WHERE 1=0"] {
        let grouped = execute(&format!("SELECT UPPER('batch') AS label FROM t{filter} GROUP BY bucket"), &inputs);
        assert_eq!(column_string_values(&grouped, "label"), if filter.is_empty() { vec!["BATCH", "BATCH"] } else { vec![] });
        let plain = execute(&format!("SELECT 'batch' AS label FROM t{filter}"), &inputs);
        assert_eq!(column_string_values(&plain, "label"), if filter.is_empty() { vec!["batch"; 3] } else { vec![] });
    }
}

#[test]
fn group_by_all_ignores_constant_projections_when_collecting_keys() {
    let inputs = special_scalar_aggregate_inputs();
    let grouped = execute("SELECT bucket, 'batch' AS label, UPPER('ready') AS status, COUNT(*) AS rows \
        FROM t GROUP BY ALL ORDER BY bucket", &inputs);
    assert_eq!(column_i64_values(&grouped, "bucket"), vec![1, 2]);
    assert_eq!(column_i64_values(&grouped, "rows"), vec![2, 1]);
    assert_eq!(column_string_values(&grouped, "label"), vec!["batch", "batch"]);
    assert_eq!(column_string_values(&grouped, "status"), vec!["READY", "READY"]);
    for filter in ["", " WHERE 1=0"] {
        let whole = execute(&format!("SELECT 'batch' AS label, UPPER('ready') AS status, COUNT(*) AS rows FROM t{filter} GROUP BY ALL"), &inputs);
        assert_eq!(column_i64_values(&whole, "rows"), vec![if filter.is_empty() { 3 } else { 0 }]);
        assert_eq!(column_string_values(&whole, "label"), vec!["batch"]);
    }
}

#[test]
fn aggregate_constants_do_not_admit_hidden_row_dependencies() {
    let inputs = special_scalar_aggregate_inputs();
    for expression in ["bucket", "UPPER(name)", "CASE WHEN TRUE THEN 'fixed' ELSE name END",
        "SUBSTRING('abcdef' FROM bucket FOR 1)", "TRIM('abc', name)", "ARRAY[bucket]"] {
        let error = execute_err(&format!("SELECT {expression} AS label, COUNT(*) AS rows FROM t"), &inputs);
        assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{expression}: {error}");
    }
}

#[test]
fn special_scalar_aggregates_cannot_bypass_whole_table_grouping_rules() {
    let inputs = special_scalar_aggregate_inputs();
    for expression in [
        "CEIL(SUM(amount))", "FLOOR(AVG(amount))", "EXTRACT(YEAR FROM MAX(CAST(day AS DATE)))",
        "POSITION('a' IN MAX(name))", "POSITION(MAX(name) IN 'alphabetagamma')",
        "SUBSTRING(MAX(name) FROM 2 FOR 2)", "SUBSTRING('abcdef' FROM MIN(bucket) FOR 1)",
        "SUBSTRING('abcdef' FROM 1 FOR COUNT(*))", "TRIM(MAX(name))",
        "TRIM(MAX(name) FROM 'bbbXaaa')", "TRIM('bbbXaaa', MAX(name))",
        "OVERLAY(MAX(name) PLACING 'X' FROM 2 FOR 2)",
        "OVERLAY('abcd' PLACING MAX(name) FROM 2 FOR 2)",
        "OVERLAY('abcd' PLACING 'X' FROM MIN(bucket) FOR 1)",
        "OVERLAY('abcd' PLACING 'X' FROM 1 FOR COUNT(*))", "ARRAY[COUNT(*), SUM(amount)]",
    ] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT bucket, {expression} AS value FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{expression}: {error}");
        }
    }
}

#[test]
fn grouped_special_numeric_scalars_use_aggregate_values_without_regrouping_windows() {
    let inputs = special_scalar_aggregate_inputs();
    for (expression, expected) in [
        ("CEIL(SUM(amount))", vec![Some(4.0), Some(7.0)]),
        ("FLOOR(AVG(amount))", vec![Some(1.0), Some(6.0)]),
        ("EXTRACT(YEAR FROM MAX(CAST(day AS DATE)))", vec![Some(2025.0), Some(2026.0)]),
        ("POSITION('a' IN MAX(name))", vec![Some(4.0), Some(2.0)]),
        ("POSITION(MAX(name) IN 'alphabetagamma')", vec![Some(6.0), Some(10.0)]),
    ] {
        let result = execute(&format!("SELECT bucket, {expression} AS value FROM t GROUP BY bucket ORDER BY bucket"), &inputs);
        assert_eq!(column_i64_values(&result, "bucket"), vec![1, 2]);
        let values = must_ok(named_column(&result, "value").cast(&DataType::Float64), "numeric scalar values");
        assert_eq!(must_ok(values.f64(), "numeric scalar view").iter().collect::<Vec<_>>(), expected, "{expression}");
    }
    let window = execute("SELECT bucket, CEIL(SUM(amount) OVER (PARTITION BY bucket)) AS value FROM t", &inputs);
    assert_eq!(column_i64_values(&window, "bucket"), vec![1, 1, 2]);
    assert_eq!(must_ok(named_column(&window, "value").f64(), "window scalar values").iter().collect::<Vec<_>>(),
        vec![Some(4.0), Some(4.0), Some(7.0)]);
}

#[test]
fn grouped_special_string_scalars_detect_aggregates_in_every_operand() {
    let inputs = special_scalar_aggregate_inputs();
    for (expression, expected) in [
        ("SUBSTRING(MAX(name) FROM 2 FOR 2)", vec!["et", "am"]),
        ("SUBSTRING('abcdef' FROM MIN(bucket) FOR 1)", vec!["a", "b"]),
        ("SUBSTRING('abcdef' FROM 1 FOR COUNT(*))", vec!["ab", "a"]),
        ("TRIM(MAX(name))", vec!["beta", "gamma"]),
        ("TRIM(MAX(name) FROM 'bbbXaaa')", vec!["X", "bbbX"]),
        ("TRIM('bbbXaaa', MAX(name))", vec!["X", "bbbX"]),
        ("OVERLAY(MAX(name) PLACING 'X' FROM 2 FOR 2)", vec!["bXa", "gXma"]),
        ("OVERLAY('abcd' PLACING MAX(name) FROM 2 FOR 2)", vec!["abetad", "agammad"]),
        ("OVERLAY('abcd' PLACING 'X' FROM MIN(bucket) FOR 1)", vec!["Xbcd", "aXcd"]),
        ("OVERLAY('abcd' PLACING 'X' FROM 1 FOR COUNT(*))", vec!["Xcd", "Xbcd"]),
    ] {
        let result = execute(&format!("SELECT bucket, {expression} AS value FROM t GROUP BY bucket ORDER BY bucket"), &inputs);
        assert_eq!(column_i64_values(&result, "bucket"), vec![1, 2]);
        assert_eq!(column_string_values(&result, "value"), expected, "{expression}");
    }
}

#[test]
fn grouped_array_literals_contain_one_pair_of_aggregate_results_per_group() {
    let inputs = special_scalar_aggregate_inputs();
    let result = execute("SELECT bucket, ARRAY[COUNT(*), SUM(amount)] AS values FROM t GROUP BY bucket ORDER BY bucket", &inputs);
    assert_eq!(column_i64_values(&result, "bucket"), vec![1, 2]);
    for (index, expected) in [(0, vec![Some(2.0), Some(3.75)]), (1, vec![Some(1.0), Some(6.75)])] {
        let AnyValue::List(values) = must_ok(named_column(&result, "values").get(index), "group array") else {
            panic!("aggregate array literal must produce a list");
        };
        let values = must_ok(values.cast(&DataType::Float64), "numeric array elements");
        assert_eq!(must_ok(values.f64(), "numeric array view").iter().collect::<Vec<_>>(), expected);
    }
}

#[test]
fn aggregate_patterns_and_truth_wrappers_cannot_mix_with_bare_columns() {
    let inputs = single_table("t", must_ok(df! { "bucket" => [1_i64, 2], "name" => ["alpha", "gamma"] }, "aggregate pattern guard input"));
    for expression in [
        "MAX(name) LIKE 'g%'", "MAX(name) ILIKE 'G%'", "MAX(name) SIMILAR TO 'g%'",
        "NOT (MAX(name) LIKE 'g%')", "(MAX(name) LIKE 'g%') IS TRUE",
        "(MAX(name) LIKE 'g%') IS NOT TRUE", "(MAX(name) LIKE 'g%') IS FALSE",
        "(MAX(name) LIKE 'g%') IS NOT FALSE", "(MAX(name) LIKE NULL) IS UNKNOWN",
        "(MAX(name) LIKE NULL) IS NOT UNKNOWN", "MAX(name) IS NULL", "MAX(name) IS NOT NULL",
        "(MAX(name) LIKE 'g%') IS DISTINCT FROM FALSE",
        "(MAX(name) LIKE 'g%') IS NOT DISTINCT FROM TRUE",
        "TRY_CAST(MAX(name) LIKE 'g%' AS BOOLEAN)",
    ] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT bucket, {expression} AS matched FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{expression}: {error}");
        }
    }
}

#[test]
fn grouped_pattern_aggregates_return_one_nullable_boolean_per_group() {
    let inputs = single_table("t", must_ok(df! {
        "bucket" => [1_i64, 1, 2], "name" => ["alpha", "beta", "gamma"],
    }, "grouped pattern input"));
    for (expression, expected) in [
        ("MAX(name) LIKE 'g%'", vec![Some(false), Some(true)]),
        ("MAX(name) NOT LIKE 'g%'", vec![Some(true), Some(false)]),
        ("MAX(name) ILIKE 'G%'", vec![Some(false), Some(true)]),
        ("MAX(name) NOT ILIKE 'G%'", vec![Some(true), Some(false)]),
        ("MAX(name) SIMILAR TO 'g%'", vec![Some(false), Some(true)]),
        ("MAX(name) NOT SIMILAR TO 'g%'", vec![Some(true), Some(false)]),
        ("MAX(name) LIKE NULL", vec![None, None]),
        ("(MAX(name) LIKE NULL) IS UNKNOWN", vec![Some(true), Some(true)]),
        ("TRY_CAST(MAX(name) LIKE 'g%' AS BOOLEAN)", vec![Some(false), Some(true)]),
    ] {
        let result = execute(&format!("SELECT bucket, {expression} AS matched FROM t GROUP BY bucket ORDER BY bucket"), &inputs);
        assert_eq!(column_i64_values(&result, "bucket"), vec![1, 2]);
        assert_eq!(must_ok(named_column(&result, "matched").bool(), "grouped pattern verdicts").iter().collect::<Vec<_>>(), expected, "{expression}");
    }
}

#[test]
fn pattern_aggregate_having_and_hidden_sort_terms_use_group_results() {
    let inputs = single_table("t", must_ok(df! {
        "bucket" => [1_i64, 1, 2], "name" => ["alpha", "beta", "gamma"],
    }, "pattern HAVING and ORDER BY input"));
    let filtered = execute("SELECT bucket, COUNT(*) AS rows FROM t GROUP BY bucket HAVING MAX(name) LIKE 'g%' ORDER BY bucket", &inputs);
    assert_eq!(column_i64_values(&filtered, "bucket"), vec![2]);
    assert_eq!(column_i64_values(&filtered, "rows"), vec![1]);
    let ordered = execute("SELECT bucket, COUNT(*) AS rows FROM t GROUP BY bucket ORDER BY MAX(name) ILIKE 'G%' DESC, bucket", &inputs);
    assert_eq!(column_i64_values(&ordered, "bucket"), vec![2, 1]);
    assert_eq!(column_i64_values(&ordered, "rows"), vec![1, 2]);
}

#[test]
fn pattern_predicates_over_windows_remain_row_expressions() {
    let inputs = single_table("t", must_ok(df! {
        "bucket" => [1_i64, 1, 2], "name" => ["alpha", "beta", "gamma"],
    }, "window pattern input"));
    let result = execute("SELECT bucket, (MAX(name) OVER (PARTITION BY bucket) LIKE 'g%') IS TRUE AS matched FROM t", &inputs);
    assert_eq!(column_i64_values(&result, "bucket"), vec![1, 1, 2]);
    assert_eq!(must_ok(named_column(&result, "matched").bool(), "row-wise window pattern verdicts").iter().collect::<Vec<_>>(),
        vec![Some(false), Some(false), Some(true)]);
}

#[test]
fn null_literal_patterns_produce_nullable_booleans_with_input_shape() {
    let inputs = single_table("t", must_ok(df! {
        "name" => [Some("alpha"), Some("é😊"), None],
    }, "NULL pattern input"));
    for operator in ["LIKE", "NOT LIKE", "ILIKE", "NOT ILIKE", "SIMILAR TO", "NOT SIMILAR TO"] {
        for filter in ["", " WHERE 1=0"] {
            let result = execute(&format!("SELECT name {operator} NULL AS matched FROM t{filter}"), &inputs);
            assert_eq!(result.height(), if filter.is_empty() { 3 } else { 0 }, "{operator}");
            let column = named_column(&result, "matched");
            assert_eq!(column.dtype(), &DataType::Boolean, "{operator}");
            assert_eq!(column.null_count(), result.height(), "{operator}");
            let scalar = execute(&format!("SELECT 'alpha' {operator} NULL AS matched FROM t{filter}"), &inputs);
            assert_eq!(scalar.height(), result.height(), "scalar projection broadcasts: {operator}");
            assert_eq!(named_column(&scalar, "matched").null_count(), result.height());
            let literal_null = execute(&format!("SELECT NULL {operator} NULL AS matched FROM t{filter}"), &inputs);
            assert_eq!(literal_null.height(), result.height());
            assert_eq!(named_column(&literal_null, "matched").null_count(), result.height());
        }
        let filtered = execute(&format!("SELECT name FROM t WHERE name {operator} NULL"), &inputs);
        assert_eq!(filtered.height(), 0, "unknown predicates must not select rows: {operator}");
    }
}

#[test]
fn null_patterns_preserve_whole_table_aggregate_cardinality() {
    let inputs = single_table("t", must_ok(df!("name" => ["alpha", "beta"]), "aggregate NULL pattern input"));
    for operator in ["LIKE", "NOT LIKE", "ILIKE", "NOT ILIKE", "SIMILAR TO", "NOT SIMILAR TO"] {
        for filter in ["", " WHERE 1=0"] {
            let result = execute(&format!("SELECT MAX(name) {operator} NULL AS matched FROM t{filter}"), &inputs);
            assert_eq!(result.height(), 1, "aggregate operand: {operator}{filter}");
            assert_eq!(named_column(&result, "matched").dtype(), &DataType::Boolean);
            assert_eq!(named_column(&result, "matched").null_count(), 1);
        }
    }
}

#[test]
fn null_patterns_do_not_hide_missing_inputs_or_unsupported_operand_expressions() {
    let inputs = single_table("t", must_ok(df!("name" => ["alpha"]), "NULL pattern binding input"));
    for operator in ["LIKE", "ILIKE", "SIMILAR TO"] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT missing {operator} NULL FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::ColumnNotFound(_) | seaglass_sql::ExpressionError::EvaluationError(_)), "{error}");
            let error = execute_err(&format!("SELECT NONEXISTENT_FUNCTION(name) {operator} NULL FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::UnknownFunction(_)), "{error}");
        }
    }
}

#[test]
fn like_escape_matches_native_and_scalar_wildcard_semantics() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    for (text, pattern, escape, expected) in [
        (Some("a_b"), "a!_b", Some('!'), Some(true)),
        (Some("axb"), "a!_b", Some('!'), Some(false)),
        (Some("a%b"), "a!%b", Some('!'), Some(true)),
        (Some("aZZb"), "a!%b", Some('!'), Some(false)),
        (Some("a!b"), "a!!b", Some('!'), Some(true)),
        (Some("é_😊"), "é!_😊", Some('!'), Some(true)),
        (Some("a.b"), "a!.b", Some('!'), Some(true)),
        (Some("%"), "%%", Some('%'), Some(true)),
        (Some("x"), "%%", Some('%'), Some(false)),
        (Some("_"), "%_", Some('%'), Some(true)),
        (Some("a\nb"), "a_b", None, Some(true)),
        (Some("a!b"), "a!b", None, Some(true)),
        (None, "a!_b", Some('!'), None),
    ] {
        let inputs = single_table("t", must_ok(df!("name" => [text]), "LIKE escape input"));
        let data = std::collections::HashMap::from([("name".to_string(),
            text.map(|text| AdapterValue::String(text.to_string())).unwrap_or(AdapterValue::Null))]);
        let escape_clause = escape.map(|escape| format!(" ESCAPE '{escape}'")).unwrap_or_default();
        for (operator, negated) in [("LIKE", false), ("NOT LIKE", true)] {
            let expression = format!("name {operator} '{pattern}'{escape_clause}");
            let expected = expected.map(|value| value != negated);
            let native = execute(&format!("SELECT {expression} AS matched FROM t"), &inputs);
            assert_eq!(must_ok(named_column(&native, "matched").bool(), "native LIKE verdict").get(0), expected, "{expression}");
            let adapter = ValidationAdapter::new();
            assert_eq!(must_ok(adapter.evaluate_expression(&expression, &data), "scalar LIKE verdict"),
                expected.map(AdapterValue::Boolean).unwrap_or(AdapterValue::Null), "{expression}");
            assert_eq!(must_ok(adapter.validate_row(&expression, &data), "LIKE validation outcome"), expected.unwrap_or(false));
        }
    }
}

#[test]
fn like_escape_rejects_unfinished_patterns_in_native_and_scalar_execution() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let inputs = single_table("t", must_ok(df!("name" => ["a!"]), "unfinished LIKE input"));
    let data = std::collections::HashMap::from([("name".to_string(), AdapterValue::String("a!".to_string()))]);
    for operator in ["LIKE", "NOT LIKE"] {
        let expression = format!("name {operator} 'a!' ESCAPE '!' ");
        let native = execute_err(&format!("SELECT {expression} FROM t"), &inputs);
        assert!(matches!(native, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{native}");
        let scalar = ValidationAdapter::new().evaluate_expression(&expression, &data);
        assert!(matches!(scalar, Err(seaglass_sql::ExpressionError::UnsupportedOperation(_))), "{scalar:?}");
    }
}

#[test]
fn nullable_unary_arithmetic_matches_native_and_scalar_values() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let integers = [Some(7_i64), Some(-3), None];
    let fractions = [Some(1.5_f64), Some(-2.25), None];
    let inputs = single_table("t", must_ok(df! {
        "i" => integers, "f" => fractions,
    }, "nullable unary numeric inputs"));
    let native = execute("SELECT +i AS positive_integer, -i AS negative_integer, \
        +f AS positive_float, -f AS negative_float FROM t", &inputs);
    for (column, expected) in [
        ("positive_integer", vec![Some(7), Some(-3), None]),
        ("negative_integer", vec![Some(-7), Some(3), None]),
    ] {
        assert_eq!(must_ok(named_column(&native, column).i64(), "native unary integer").iter().collect::<Vec<_>>(), expected);
    }
    for (column, expected) in [
        ("positive_float", vec![Some(1.5), Some(-2.25), None]),
        ("negative_float", vec![Some(-1.5), Some(2.25), None]),
    ] {
        assert_eq!(must_ok(named_column(&native, column).f64(), "native unary float").iter().collect::<Vec<_>>(), expected);
    }
    let adapter = ValidationAdapter::new();
    for (integer, fraction) in integers.into_iter().zip(fractions) {
        let data = std::collections::HashMap::from([
            ("i".to_string(), integer.map(AdapterValue::Integer).unwrap_or(AdapterValue::Null)),
            ("f".to_string(), fraction.map(AdapterValue::Float).unwrap_or(AdapterValue::Null)),
        ]);
        for (expression, expected) in [
            ("+i", integer.map(AdapterValue::Integer)),
            ("-i", integer.map(|value| AdapterValue::Integer(-value))),
            ("+f", fraction.map(AdapterValue::Float)),
            ("-f", fraction.map(|value| AdapterValue::Float(-value))),
        ] {
            assert_eq!(must_ok(adapter.evaluate_expression(expression, &data), "scalar unary numeric value"),
                expected.unwrap_or(AdapterValue::Null), "{expression}");
        }
        assert_eq!(must_ok(adapter.validate_row("(-i) IS NULL", &data), "nullable unary validation"), integer.is_none());
    }
}

#[test]
fn integer_modulo_preserves_representable_signed_minimum_remainders() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    for (left, right, expected) in [
        (i64::MIN, -1_i64, 0_i64), (i64::MIN, 1, 0), (i64::MIN, i64::MIN, 0),
        (i64::MIN, i64::MAX, i64::MAX - 1), (i64::MAX, i64::MIN, -1),
        (i64::MIN, 3, 1), (i64::MIN, -3, -2), (i64::MAX, -3, -2),
    ] {
        let inputs = single_table("t", must_ok(df!("l" => [left], "r" => [right]), "integer modulo bounds"));
        let native = execute("SELECT l % r AS value FROM t", &inputs);
        assert_eq!(must_ok(named_column(&native, "value").i64(), "native bounded modulo").get(0), Some(expected), "{left} % {right}");
        let data = std::collections::HashMap::from([("l".to_string(), AdapterValue::Integer(left)), ("r".to_string(), AdapterValue::Integer(right))]);
        assert_eq!(must_ok(adapter.evaluate_expression("l % r", &data), "scalar bounded modulo"), AdapterValue::Integer(expected), "{left} % {right}");
        assert!(must_ok(adapter.validate_row(&format!("l % r = {expected}"), &data), "bounded modulo validation"));
    }
    let inputs = single_table("t", must_ok(df!("l" => [i64::MIN]), "literal minimum modulo"));
    let data = std::collections::HashMap::new();
    for expression in ["-9223372036854775808 % -1", "CAST('-9223372036854775808' AS BIGINT) % -1", "(-9223372036854775808 % -1) + 1 - 1"] {
        let native = execute(&format!("SELECT {expression} AS value FROM t"), &inputs);
        assert_eq!(must_ok(named_column(&native, "value").i64(), "literal minimum remainder").get(0), Some(0), "{expression}");
        assert_eq!(must_ok(adapter.evaluate_expression(expression, &data), "scalar literal minimum remainder"), AdapterValue::Integer(0), "{expression}");
    }
}

#[test]
fn scalar_minimum_modulo_keeps_zero_divisor_and_quotient_overflow_errors() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::from([("minimum".to_string(), AdapterValue::Integer(i64::MIN)), ("zero".to_string(), AdapterValue::Integer(0)), ("nil".to_string(), AdapterValue::Null)]);
    for expression in ["minimum % 0", "minimum % zero", "minimum / -1", "-9223372036854775808 / -1"] {
        assert!(matches!(adapter.evaluate_expression(expression, &data), Err(ExpressionError::EvaluationError(_))), "{expression}");
        assert!(adapter.validate_row(&format!("({expression}) = 0"), &data).is_err(), "{expression}");
    }
    for expression in ["minimum % NULL", "nil % -1", "minimum % nil"] {
        assert_eq!(must_ok(adapter.evaluate_expression(expression, &data), "nullable minimum modulo"), AdapterValue::Null, "{expression}");
    }
}

#[test]
fn floating_modulo_matches_native_floor_semantics_for_both_signs_and_mixed_types() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let inputs = single_table("t", must_ok(df!("id" => [1_i64]), "floating modulo input"));
    let adapter = ValidationAdapter::new();
    let data = std::collections::HashMap::new();
    for (expression, expected) in [
        ("-7.5 % 3.0", 1.5), ("7.5 % -3.0", -1.5),
        ("-7.5 % -3.0", -1.5), ("7.5 % 3.0", 1.5),
        ("-7 % 3.0", 2.0), ("7 % -3.0", -2.0),
        ("-7.5 % 3", 1.5), ("7.5 % -3", -1.5),
        ("-6.0 % 3.0", 0.0), ("6.0 % -3.0", 0.0),
    ] {
        let native = execute(&format!("SELECT {expression} AS value FROM t"), &inputs);
        assert_eq!(must_ok(named_column(&native, "value").f64(), "native floating modulo").get(0), Some(expected), "{expression}");
        assert_eq!(must_ok(adapter.evaluate_expression(expression, &data), "scalar floating modulo"), AdapterValue::Float(expected), "{expression}");
        assert!(must_ok(adapter.validate_row(&format!("({expression}) = {expected}"), &data), "floating modulo validation"), "{expression}");
    }
}

#[test]
fn floating_modulo_preserves_native_null_nonfinite_and_zero_results() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, ExpressionError};
    let left = [Some(-7.5), Some(7.5), None, Some(7.5), Some(-0.0), Some(0.0), Some(f64::INFINITY), Some(7.5), Some(f64::NAN)];
    let right = [Some(3.0), Some(-3.0), Some(3.0), None, Some(3.0), Some(-3.0), Some(3.0), Some(f64::INFINITY), Some(3.0)];
    let expected = [Some(1.5), Some(-1.5), None, None, Some(0.0_f64), Some(0.0), Some(f64::NAN), Some(f64::NAN), Some(f64::NAN)];
    let inputs = single_table("t", must_ok(df!("l" => left, "r" => right), "nullable floating modulo"));
    let native = execute("SELECT l % r AS value FROM t", &inputs);
    let values = must_ok(named_column(&native, "value").f64(), "native floating modulo values");
    let adapter = ValidationAdapter::new();
    for (index, ((left, right), expected)) in left.into_iter().zip(right).zip(expected).enumerate() {
        let data = std::collections::HashMap::from([
            ("l".to_string(), left.map(AdapterValue::Float).unwrap_or(AdapterValue::Null)),
            ("r".to_string(), right.map(AdapterValue::Float).unwrap_or(AdapterValue::Null)),
        ]);
        let scalar = must_ok(adapter.evaluate_expression("l % r", &data), "bound floating modulo");
        match expected {
            None => {
                assert_eq!(values.get(index), None);
                assert_eq!(scalar, AdapterValue::Null);
            }
            Some(expected) => {
                let actual = match scalar { AdapterValue::Float(value) => value, other => panic!("expected Float, got {other:?}") };
                let native = must_some(values.get(index), "native modulo result");
                if expected.is_nan() {
                    assert!(native.is_nan() && actual.is_nan(), "{left:?} % {right:?}");
                } else {
                    assert_eq!(native.to_bits(), expected.to_bits(), "native {left:?} % {right:?}");
                    assert_eq!(actual.to_bits(), expected.to_bits(), "scalar {left:?} % {right:?}");
                }
            }
        }
    }
    for zero in [0.0, -0.0] {
        let data = std::collections::HashMap::from([("l".to_string(), AdapterValue::Float(7.5)), ("r".to_string(), AdapterValue::Float(zero))]);
        assert!(matches!(adapter.evaluate_expression("l % r", &data), Err(ExpressionError::EvaluationError(_))));
    }
}

#[test]
fn nullable_between_matches_native_and_scalar_three_valued_logic() {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let cases = [
        (Some(2_i64), None, Some(1_i64), Some(false)),
        (Some(2), Some(3_i64), None, Some(false)),
        (Some(2), None, Some(3), None),
        (Some(2), Some(1), None, None),
        (Some(2), None, None, None),
        (None, Some(1), Some(3), None),
        (Some(2), Some(2), Some(2), Some(true)),
        (Some(2), Some(3), Some(1), Some(false)),
        (Some(2), Some(1), Some(3), Some(true)),
    ];
    let inputs = single_table("t", must_ok(df! {
        "v" => cases.iter().map(|case| case.0).collect::<Vec<_>>(),
        "lo" => cases.iter().map(|case| case.1).collect::<Vec<_>>(),
        "hi" => cases.iter().map(|case| case.2).collect::<Vec<_>>(),
    }, "nullable BETWEEN inputs"));
    let native = execute("SELECT v BETWEEN lo AND hi AS inside, \
        v NOT BETWEEN lo AND hi AS outside, NOT (v BETWEEN lo AND hi) AS negated FROM t", &inputs);
    let adapter = ValidationAdapter::new();
    let adapt = |value: Option<i64>| value.map(AdapterValue::Integer).unwrap_or(AdapterValue::Null);
    for (index, (value, low, high, expected)) in cases.into_iter().enumerate() {
        let data: std::collections::HashMap<_, _> = [
            ("v".to_string(), adapt(value)), ("lo".to_string(), adapt(low)), ("hi".to_string(), adapt(high)),
        ].into_iter().collect();
        for (column, expression, negated) in [
            ("inside", "v BETWEEN lo AND hi", false),
            ("outside", "v NOT BETWEEN lo AND hi", true),
            ("negated", "NOT (v BETWEEN lo AND hi)", true),
        ] {
            let expected = expected.map(|value| value != negated);
            assert_eq!(must_ok(named_column(&native, column).bool(), "nullable boolean result").get(index), expected,
                "native {expression}, row {index}");
            assert_eq!(must_ok(adapter.evaluate_expression(expression, &data), "nullable scalar predicate"),
                expected.map(AdapterValue::Boolean).unwrap_or(AdapterValue::Null), "scalar {expression}, row {index}");
            assert_eq!(must_ok(adapter.validate_row(expression, &data), "nullable validation outcome"),
                expected.unwrap_or(false), "validation {expression}, row {index}");
        }
    }
}

#[test]
fn character_cast_bounds_truncate_unicode_and_pad_only_fixed_width_values() {
    let inputs = single_table("t", must_ok(df! {
        "raw" => [Some("é😊a"), Some("x"), Some(""), None, Some("  a ")],
    }, "bounded character cast inputs"));
    let result = execute(
        "SELECT CAST(raw AS VARCHAR(2)) AS varying, TRY_CAST(raw AS CHAR(4)) AS fixed, \
         CAST(raw AS STRING(1)) AS string, CAST(raw AS CHAR(0)) AS zero_fixed, \
         TRY_CAST(raw AS VARCHAR(0)) AS zero_varying, \
         CAST(raw AS VARCHAR(9223372036854775807)) AS wide FROM t",
        &inputs,
    );
    for (name, expected) in [
        ("varying", vec![Some("é😊"), Some("x"), Some(""), None, Some("  ")]),
        ("fixed", vec![Some("é😊a "), Some("x   "), Some("    "), None, Some("  a ")]),
        ("string", vec![Some("é"), Some("x"), Some(""), None, Some(" ")]),
        ("zero_fixed", vec![Some(""), Some(""), Some(""), None, Some("")]),
        ("zero_varying", vec![Some(""), Some(""), Some(""), None, Some("")]),
        ("wide", vec![Some("é😊a"), Some("x"), Some(""), None, Some("  a ")]),
    ] {
        assert_eq!(column_optional_string_values(&result, name), expected, "{name}");
    }
}

#[test]
fn character_cast_bounds_apply_after_numeric_and_temporal_text_conversion() {
    let inputs = single_table("t", must_ok(df!("n" => [123_i64, 9]), "character cast conversions"));
    let result = execute(
        "SELECT CAST(n AS CHAR(5)) AS numeric, \
         TRY_CAST(TIME '12:34:56.123456' AS VARCHAR(12)) AS clock, \
         CAST(COALESCE(CAST(NULL AS VARCHAR), 'é😊a') AS STRING(2)) AS computed, \
         CAST('é😊a' AS VARCHAR(2 CHARACTERS)) AS explicit_units, \
         VARCHAR(2) 'é😊a' AS typed, VARCHAR(2) '  a ' AS typed_spaces FROM t",
        &inputs,
    );
    assert_eq!(column_string_values(&result, "numeric"), vec!["123  ", "9    "]);
    assert_eq!(column_string_values(&result, "clock"), vec!["12:34:56.123"; 2]);
    assert_eq!(column_string_values(&result, "computed"), vec!["é😊"; 2]);
    assert_eq!(column_string_values(&result, "explicit_units"), vec!["é😊"; 2]);
    assert_eq!(column_string_values(&result, "typed"), vec!["é😊"; 2]);
    assert_eq!(column_string_values(&result, "typed_spaces"), vec!["  "; 2]);
    let empty = execute("SELECT CAST(n AS CHAR(5)) AS value FROM t WHERE 1=0", &inputs);
    assert_eq!(empty.height(), 0);
    assert_eq!(named_column(&empty, "value").dtype(), &DataType::String);
}

#[test]
fn character_casts_refuse_byte_units_and_unrepresentable_lengths_before_execution() {
    let inputs = single_table("t", must_ok(df!("raw" => [Some("é😊a"), None]), "invalid character bounds"));
    for target in ["VARCHAR(2 OCTETS)", "CHAR(2 OCTETS)", "VARCHAR(18446744073709551615)",
        "CHAR(18446744073709551615)", "STRING(18446744073709551615)"] {
        for cast in ["CAST", "TRY_CAST"] {
            for input in ["raw", "NULL"] {
                for filter in ["", " WHERE 1=0"] {
                    let error = execute_err(&format!("SELECT {cast}({input} AS {target}) FROM t{filter}"), &inputs);
                    assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{cast}: {target}: {error}");
                }
            }
        }
    }
}

#[test]
fn fixed_width_character_casts_reject_backend_width_before_padding() {
    let inputs = single_table("input",must_ok(df!("text" => ["x"]), "CHAR capacity input"));
    for expression in ["CAST(text AS CHAR(4294967296))","TRY_CAST(text AS CHAR(4294967296))","CHAR(4294967296) 'x'","CAST('é' AS CHAR(4294967295))","TRY_CAST('🙂' AS CHAR(4294967294))","CAST('x' AS CHAR(9223372036854775807))"] {
        let query = format!("SELECT {expression} AS value FROM input");
        assert!(matches!(execute_err(&query,&inputs),seaglass_sql::ExpressionError::EvaluationError(_)),"{expression}");
    }
    let output = execute("SELECT CAST('é🙂' AS CHAR(3)) AS padded, TRY_CAST('é🙂x' AS CHAR(1)) AS truncated, CHAR(0) 'x' AS zero, CAST(NULL AS CHAR(9223372036854775807)) AS missing, CAST('x' AS VARCHAR(9223372036854775807)) AS varying FROM input",&inputs);
    for (name,expected) in [("padded",Some("é🙂 ")),("truncated",Some("é")),("zero",Some("")),("missing",None),("varying",Some("x"))] {
        assert_eq!(column_optional_string_values(&output,name),[expected],"{name}");
    }
}

#[test]
fn checked_fixed_width_casts_preserve_row_views_and_empty_schemas() {
    let frame = must_ok(df!("text" => [Some("é🙂x"),Some(""),None,Some("a")]), "CHAR row views");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,3)), "chunked CHAR input");
    for (input,start,rows) in [(frame.clone(),0,4),(frame.slice(1,3),1,3),(chunked,0,4),(frame.head(Some(0)),0,0)] {
        let inputs = single_table("input",input);
        for cast in ["CAST","TRY_CAST"] {
            let output = execute(&format!("SELECT {cast}(text AS CHAR(2)) AS value FROM input"),&inputs);
            assert_eq!(named_column(&output,"value").dtype(),&DataType::String);
            assert_eq!(column_optional_string_values(&output,"value"),[Some("é🙂"),Some("  "),None,Some("a ")][start..start+rows]);
        }
    }
}

#[test]
fn unsigned_integer_casts_preserve_exact_text_bounds_and_null_invalid_values() {
    let inputs = single_table("t", must_ok(df! {
        "raw" => [Some(" 18446744073709551615 "), Some("4294967295"), Some("4294967296"),
            Some("18446744073709551616"), Some("-1"), Some("bad"), None, Some("0")],
    }, "unsigned cast input text"));
    for (target, dtype, expected) in [
        ("BIGINT UNSIGNED", DataType::UInt64, vec![Some(u64::MAX), Some(4294967295), Some(4294967296), None, None, None, None, Some(0)]),
        ("INT UNSIGNED", DataType::UInt32, vec![None, Some(4294967295), None, None, None, None, None, Some(0)]),
    ] {
        for cast in ["CAST", "TRY_CAST"] {
            let result = execute(&format!(
                "SELECT {cast}(raw AS {target}) AS value, {cast}(COALESCE(raw, ' 0 ') AS {target}) AS coalesced FROM t"
            ), &inputs);
            for name in ["value", "coalesced"] {
                assert_eq!(named_column(&result, name).dtype(), &dtype);
                let values = must_ok(named_column(&result, name).cast(&DataType::UInt64), "unsigned values");
                let mut expected = expected.clone();
                if name == "coalesced" { expected[6] = Some(0); }
                assert_eq!(must_ok(values.u64(), name).iter().collect::<Vec<_>>(), expected, "{cast}: {target}: {name}");
            }
            let empty = execute(&format!("SELECT {cast}(raw AS {target}) AS value FROM t WHERE 1=0"), &inputs);
            assert_eq!(empty.height(), 0);
            assert_eq!(named_column(&empty, "value").dtype(), &dtype);
        }
    }
}

#[test]
fn unsigned_cast_literals_aliases_and_numeric_inputs_keep_their_widths() {
    let inputs = single_table("t", must_ok(df!("v" => [-1_i64, 0, 42, i64::MAX]), "numeric unsigned casts"));
    let result = execute(
        "SELECT CAST(' 18446744073709551615 ' AS BIGINT UNSIGNED) AS maximum, \
         TRY_CAST(' 4294967295 ' AS INTEGER UNSIGNED) AS narrow, \
         CAST(v AS BIGINT UNSIGNED) AS numeric, TRY_CAST(v AS INT UNSIGNED) AS bounded FROM t",
        &inputs,
    );
    assert_eq!(named_column(&result, "maximum").dtype(), &DataType::UInt64);
    assert_eq!(must_ok(named_column(&result, "maximum").u64(), "literal maximum").iter().collect::<Vec<_>>(), vec![Some(u64::MAX); 4]);
    assert_eq!(named_column(&result, "narrow").dtype(), &DataType::UInt32);
    assert_eq!(must_ok(named_column(&result, "narrow").u32(), "INTEGER UNSIGNED alias").iter().collect::<Vec<_>>(), vec![Some(u32::MAX); 4]);
    assert_eq!(must_ok(named_column(&result, "numeric").u64(), "numeric unsigned cast").iter().collect::<Vec<_>>(), vec![None, Some(0), Some(42), Some(i64::MAX.unsigned_abs())]);
    assert_eq!(must_ok(named_column(&result, "bounded").u32(), "bounded unsigned cast").iter().collect::<Vec<_>>(), vec![None, Some(0), Some(42), None]);
}

#[test]
fn unsigned_casts_participate_in_checked_integer_arithmetic() {
    let inputs = single_table("t", must_ok(df! {
        "raw" => [Some("18446744073709551615"), None, Some("0")],
    }, "cast arithmetic bounds"));
    for (expression, diagnostic) in [
        ("CAST(raw AS BIGINT UNSIGNED) + CAST('1' AS BIGINT UNSIGNED)", "Integer addition overflow"),
        ("CAST(raw AS INTEGER UNSIGNED) - CAST('1' AS INTEGER UNSIGNED)", "Integer subtraction overflow"),
        ("CAST(raw AS BIGINT UNSIGNED) * CAST('2' AS BIGINT UNSIGNED)", "Integer multiplication overflow"),
    ] {
        let error = execute_err(&format!("SELECT {expression} AS value FROM t"), &inputs);
        assert!(error.to_string().contains(diagnostic), "{expression}: {error}");
    }
}

#[test]
fn distribution_ranks_count_peers_and_null_rows_within_each_partition() {
    let inputs = single_table("t", must_ok(df! {
        "k" => [Some(20_i64), Some(10), Some(20), None, Some(30)],
        "grp" => ["a", "a", "a", "a", "b"],
    }, "distribution rank peers"));
    let result = execute(
        "SELECT PERCENT_RANK() OVER (ORDER BY k) AS percent, \
         CUME_DIST() OVER (ORDER BY k) AS cumulative, \
         PERCENT_RANK() OVER (PARTITION BY grp ORDER BY k) AS partition_percent, \
         CUME_DIST() OVER (PARTITION BY grp ORDER BY k) AS partition_cumulative FROM t",
        &inputs,
    );
    for (name, expected) in [
        ("percent", vec![0.25, 0.0, 0.25, 1.0, 0.75]),
        ("cumulative", vec![0.6, 0.2, 0.6, 1.0, 0.8]),
        ("partition_percent", vec![1.0 / 3.0, 0.0, 1.0 / 3.0, 1.0, 0.0]),
        ("partition_cumulative", vec![0.75, 0.25, 0.75, 1.0, 1.0]),
    ] {
        let values = must_ok(named_column(&result, name).f64(), name);
        assert_eq!(values.len(), expected.len());
        for (actual, expected) in values.iter().zip(expected) {
            let actual = must_some(actual, name);
            assert!((actual - expected).abs() < 1e-12, "{name}: expected {expected}, got {actual}");
        }
    }
    for window in ["()", "(PARTITION BY grp)", "(ORDER BY NULL)", "(PARTITION BY grp ORDER BY 'same')"] {
        let result = execute(&format!(
            "SELECT PERCENT_RANK() OVER {window} AS percent, CUME_DIST() OVER {window} AS cumulative FROM t"
        ), &inputs);
        assert_eq!(must_ok(named_column(&result, "percent").f64(), "unordered percent").iter().collect::<Vec<_>>(), vec![Some(0.0); 5]);
        assert_eq!(must_ok(named_column(&result, "cumulative").f64(), "unordered cumulative").iter().collect::<Vec<_>>(), vec![Some(1.0); 5]);
    }
}

#[test]
fn distribution_ranks_honor_null_placement_and_return_empty_float_columns() {
    let inputs = single_table("t", must_ok(df! {
        "k" => [Some(2_i64), None, Some(1), Some(1), None, Some(3)],
    }, "NULL distribution peers"));
    for (order, percent, cumulative) in [
        ("k ASC NULLS LAST", vec![0.4, 0.8, 0.0, 0.0, 0.8, 0.6], vec![0.5, 1.0, 1.0 / 3.0, 1.0 / 3.0, 1.0, 2.0 / 3.0]),
        ("k DESC NULLS FIRST", vec![0.6, 0.0, 0.8, 0.8, 0.0, 0.4], vec![2.0 / 3.0, 1.0 / 3.0, 1.0, 1.0, 1.0 / 3.0, 0.5]),
        ("k DESC NULLS LAST", vec![0.2, 0.8, 0.4, 0.4, 0.8, 0.0], vec![1.0 / 3.0, 1.0, 2.0 / 3.0, 2.0 / 3.0, 1.0, 1.0 / 6.0]),
    ] {
        let result = execute(&format!(
            "SELECT PERCENT_RANK() OVER (ORDER BY {order}) AS percent, CUME_DIST() OVER (ORDER BY {order}) AS cumulative FROM t"
        ), &inputs);
        for (name, expected) in [("percent", percent), ("cumulative", cumulative)] {
            let values = must_ok(named_column(&result, name).f64(), name);
            assert_eq!(values.len(), expected.len());
            for (actual, expected) in values.iter().zip(expected) {
                let actual = must_some(actual, name);
                assert!((actual - expected).abs() < 1e-12, "{order}: {name}: expected {expected}, got {actual}");
            }
        }
    }
    for window in ["()", "(ORDER BY k)"] {
        let empty = execute(&format!(
            "SELECT PERCENT_RANK() OVER {window} AS percent, CUME_DIST() OVER {window} AS cumulative FROM t WHERE 1=0"
        ), &inputs);
        assert_eq!(empty.height(), 0);
        for name in ["percent", "cumulative"] {
            assert_eq!(named_column(&empty, name).dtype(), &DataType::Float64);
        }
    }
}

#[test]
fn distribution_ranks_bind_partitions_and_refuse_arguments_and_unsupported_windows() {
    let inputs = single_table("t", must_ok(df!("v" => [1_i64, 2]), "distribution window validation"));
    for function in ["PERCENT_RANK", "CUME_DIST"] {
        for arguments in ["999", "missing", "v, 999", "*"] {
            let error = execute_err(&format!("SELECT {function}({arguments}) OVER () FROM t"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::InvalidArgumentCount { expected: 0, .. }), "{function}: {error}");
        }
        let window = "(ORDER BY v ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW)";
        let framed = execute(
            &format!("SELECT CAST({function}() OVER {window} AS VARCHAR) AS r FROM t"),
            &inputs,
        );
        let plain = execute(
            &format!("SELECT CAST({function}() OVER (ORDER BY v) AS VARCHAR) AS r FROM t"),
            &inputs,
        );
        assert_eq!(
            column_string_values(&framed, "r"),
            column_string_values(&plain, "r"),
            "{function}: {window}"
        );
        for partition in ["missing", "v / (v - 1)"] {
            let error = execute_err(&format!("SELECT {function}() OVER (PARTITION BY {partition}) FROM t"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::EvaluationError(_)), "{function}: {partition}: {error}");
        }
        let bare = execute_err(&format!("SELECT {function}() FROM t"), &inputs);
        assert!(matches!(bare, seaglass_sql::ExpressionError::FeatureNotSupported(_)), "{bare}");
    }
}

#[test]
fn ntile_distributes_remainders_first_and_resets_per_partition() {
    let inputs = single_table("t", must_ok(df! {
        "id" => [4_i64, 1, 6, 2, 5, 3], "grp" => ["a", "a", "b", "a", "b", "a"],
    }, "NTILE input rows"));
    for (buckets, expected) in [
        (1_i64, vec![1, 1, 1, 1, 1, 1]),
        (3, vec![2, 1, 3, 1, 3, 2]),
        (4, vec![2, 1, 4, 1, 3, 2]),
        (10, vec![4, 1, 6, 2, 5, 3]),
        (i64::MAX, vec![4, 1, 6, 2, 5, 3]),
    ] {
        let result = execute(&format!("SELECT NTILE({buckets}) OVER (ORDER BY id) AS bucket FROM t"), &inputs);
        assert_eq!(column_i64_values(&result, "bucket"), expected, "{buckets} buckets");
    }
    let result = execute(
        "SELECT NTILE(3) OVER (PARTITION BY grp ORDER BY id) AS partitioned, \
         NTILE(4) OVER () AS input_order FROM t", &inputs,
    );
    assert_eq!(column_i64_values(&result, "partitioned"), vec![3, 1, 2, 1, 1, 2]);
    assert_eq!(column_i64_values(&result, "input_order"), vec![1, 1, 2, 2, 3, 4]);
}

#[test]
fn ntile_obeys_null_placement_and_stable_ties_and_returns_empty_bigint() {
    let inputs = single_table("t", must_ok(df! {
        "k" => [Some(2_i64), None, Some(1), Some(1), None, Some(3)],
    }, "NTILE NULL keys"));
    for (order, expected) in [
        ("k ASC NULLS LAST", vec![2, 3, 1, 1, 4, 2]),
        ("k DESC NULLS FIRST", vec![2, 1, 3, 4, 1, 2]),
        ("NULL", vec![1, 1, 2, 2, 3, 4]),
    ] {
        let result = execute(&format!("SELECT NTILE(4) OVER (ORDER BY {order}) AS bucket FROM t"), &inputs);
        assert_eq!(column_i64_values(&result, "bucket"), expected, "{order}");
    }
    let empty = execute("SELECT NTILE(4) OVER (ORDER BY k) AS bucket FROM t WHERE 1=0", &inputs);
    assert_eq!(empty.height(), 0);
    assert_eq!(named_column(&empty, "bucket").dtype(), &DataType::Int64);
}

#[test]
fn ntile_refuses_invalid_bucket_counts_and_unsupported_window_forms() {
    let inputs = single_table("t", must_ok(df!("v" => [1_i64, 2]), "NTILE validation inputs"));
    for argument in ["0", "-1", "1.5", "NULL", "v", "'3'", "1 + 1", "9223372036854775808"] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT NTILE({argument}) OVER () FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{argument}: {error}");
        }
    }
    for (arguments, actual) in [("", 0), ("2, 3", 2)] {
        let error = execute_err(&format!("SELECT NTILE({arguments}) OVER () FROM t"), &inputs);
        assert!(matches!(error, seaglass_sql::ExpressionError::InvalidArgumentCount { expected: 1, actual: count, .. } if count == actual), "{error}");
    }
    let window = "(ORDER BY v ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW)";
    let framed = execute(&format!("SELECT NTILE(3) OVER {window} AS bucket FROM t"), &inputs);
    let plain = execute("SELECT NTILE(3) OVER (ORDER BY v) AS bucket FROM t", &inputs);
    assert_eq!(
        column_i64_values(&framed, "bucket"),
        column_i64_values(&plain, "bucket"),
        "{window}"
    );
    let bare = execute_err("SELECT NTILE(3) FROM t", &inputs);
    assert!(matches!(bare, seaglass_sql::ExpressionError::FeatureNotSupported(_)), "{bare}");
}

#[test]
fn integer_multiplication_rejects_signed_wrapping_and_intermediate_overflow() {
    for (boundary, factor, dtype) in [
        (i128::from(i32::MAX), 2_i128, DataType::Int32),
        (i128::from(i32::MIN), 2, DataType::Int32),
        (i128::from(i32::MIN), -1, DataType::Int32),
        (i128::from(i64::MAX), 2, DataType::Int64),
        (i128::from(i64::MIN), 2, DataType::Int64),
        (i128::from(i64::MIN), -1, DataType::Int64),
        (i128::MAX, 2, DataType::Int128),
        (i128::MIN, 2, DataType::Int128),
        (i128::MIN, -1, DataType::Int128),
    ] {
        let frame = must_ok(DataFrame::new(2, vec![
            must_ok(Series::new("v".into(), &[boundary, 5_i128]).cast(&dtype), "product boundary").into_column(),
            must_ok(Series::new("d".into(), &[factor, 2_i128]).cast(&dtype), "product factor").into_column(),
        ]), "signed multiplication inputs");
        let inputs = single_table("t", frame);
        for expression in ["v * d".to_owned(), format!("v * ({factor})"), format!("({factor}) * v")] {
            let error = execute_err(&format!("SELECT {expression} AS value FROM t"), &inputs);
            assert!(error.to_string().contains("Integer multiplication overflow"), "{dtype:?}: {expression}: {error}");
        }
    }
    let inputs = single_table("t", must_ok(df!("v" => [i64::MAX, 5_i64]), "intermediate product"));
    let error = execute_err("SELECT (v * 2) * 0 AS value FROM t", &inputs);
    assert!(error.to_string().contains("Integer multiplication overflow"), "{error}");
    let inputs = single_table("t", must_ok(df!("v" => [i128::MAX], "d" => [i128::MAX]), "wide product"));
    let error = execute_err("SELECT v * d AS value FROM t", &inputs);
    assert!(error.to_string().contains("Integer multiplication overflow"), "{error}");
}

#[test]
fn integer_multiplication_rejects_unsigned_wrapping_and_keeps_valid_identities() {
    for (boundary, dtype) in [(u64::from(u32::MAX), DataType::UInt32), (u64::MAX, DataType::UInt64)] {
        let frame = must_ok(DataFrame::new(2, vec![
            must_ok(Series::new("v".into(), &[boundary, 5_u64]).cast(&dtype), "unsigned product boundary").into_column(),
            must_ok(Series::new("d".into(), &[2_u64, 2]).cast(&dtype), "unsigned product factor").into_column(),
        ]), "unsigned multiplication inputs");
        let inputs = single_table("t", frame);
        for expression in ["v * d", "v * 2", "2 * v", "MAX(v) * 2"] {
            let error = execute_err(&format!("SELECT {expression} AS value FROM t"), &inputs);
            assert!(error.to_string().contains("Integer multiplication overflow"), "{dtype:?}: {expression}: {error}");
        }
        let result = execute("SELECT v * 0 AS zero, v * 1 AS identity FROM t", &inputs);
        assert_eq!(named_column(&result, "identity").dtype(), &dtype);
        for (name, expected) in [("zero", vec![0_u64, 0]), ("identity", vec![boundary, 5])] {
            let values = must_ok(named_column(&result, name).cast(&DataType::UInt64), "unsigned product values");
            assert_eq!(must_ok(values.u64(), name).into_no_null_iter().collect::<Vec<_>>(), expected);
        }
    }
}

#[test]
fn integer_multiplication_preserves_bounds_zero_nulls_and_promotions() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(i64::MIN), Some(i64::MAX), Some(i64::MIN), Some(-9), Some(9), Some(0), None, Some(5)],
        "d" => [Some(1_i64), Some(1), Some(0), Some(0), Some(-1), Some(i64::MIN), Some(2), None],
    }, "valid product boundaries"));
    let result = execute("SELECT v * d AS value, CAST(v AS DOUBLE) * d AS floating FROM t", &inputs);
    assert_eq!(must_ok(named_column(&result, "value").i64(), "integer products").iter().collect::<Vec<_>>(),
        vec![Some(i64::MIN), Some(i64::MAX), Some(0), Some(0), Some(-9), Some(0), None, None]);
    assert_eq!(must_ok(named_column(&result, "floating").f64(), "floating products").iter().collect::<Vec<_>>(),
        vec![Some(-9223372036854775808.0), Some(9223372036854775808.0), Some(0.0), Some(0.0), Some(-9.0), Some(0.0), None, None]);
    let inputs = single_table("t", must_ok(df! {
        "narrow" => [i32::MAX, 1_i32], "wide" => [2_i64, 9],
    }, "multiplication promotions"));
    let result = execute("SELECT narrow * wide AS value FROM t", &inputs);
    assert_eq!(column_i64_values(&result, "value"), vec![4294967294, 9]);
}

#[test]
fn integer_subtraction_rejects_signed_overflow_without_negating_minimum() {
    for (boundary, delta, dtype) in [
        (i128::from(i32::MIN), 1_i128, DataType::Int32),
        (i128::from(i32::MAX), -1, DataType::Int32),
        (i128::from(i64::MIN), 1, DataType::Int64),
        (i128::from(i64::MAX), -1, DataType::Int64),
        (i128::MIN, 1, DataType::Int128),
        (i128::MAX, -1, DataType::Int128),
    ] {
        let frame = must_ok(DataFrame::new(2, vec![
            must_ok(Series::new("v".into(), &[boundary, 5_i128]).cast(&dtype), "subtraction boundary").into_column(),
            must_ok(Series::new("d".into(), &[delta, 2_i128]).cast(&dtype), "subtraction delta").into_column(),
        ]), "signed subtraction inputs");
        let inputs = single_table("t", frame);
        let aggregate = if delta > 0 { "MIN" } else { "MAX" };
        for expression in ["v - d".to_owned(), "v - (d + 0)".to_owned(), format!("v - ({delta})"), format!("{aggregate}(v) - ({delta})")] {
            let error = execute_err(&format!("SELECT {expression} AS value FROM t"), &inputs);
            assert!(error.to_string().contains("Integer subtraction overflow"), "{dtype:?}: {expression}: {error}");
        }
        let result = execute("SELECT v - v AS value FROM t", &inputs);
        let zeros = must_ok(named_column(&result, "value").cast(&DataType::Int64), "same-value difference");
        assert_eq!(must_ok(zeros.i64(), "zero differences").iter().collect::<Vec<_>>(), vec![Some(0), Some(0)]);
    }
}

#[test]
fn integer_subtraction_rejects_unsigned_underflow() {
    for dtype in [DataType::UInt32, DataType::UInt64] {
        let frame = must_ok(DataFrame::new(2, vec![
            must_ok(Series::new("v".into(), &[0_u64, 5]).cast(&dtype), "unsigned minuend").into_column(),
            must_ok(Series::new("d".into(), &[1_u64, 2]).cast(&dtype), "unsigned subtrahend").into_column(),
        ]), "unsigned subtraction inputs");
        let inputs = single_table("t", frame);
        for expression in ["v - d", "v - 1", "MIN(v) - 1", "1 - d"] {
            let error = execute_err(&format!("SELECT {expression} AS value FROM t"), &inputs);
            assert!(error.to_string().contains("Integer subtraction overflow"), "{dtype:?}: {expression}: {error}");
        }
    }
}

#[test]
fn integer_subtraction_preserves_valid_limits_nulls_and_promotions() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(i64::MIN), Some(i64::MAX), Some(i64::MIN), Some(i64::MAX), None, Some(5)],
        "d" => [Some(0_i64), Some(0), Some(i64::MIN), Some(i64::MAX), Some(1), None],
    }, "valid subtraction boundaries"));
    let result = execute("SELECT v - d AS value, CAST(v AS DOUBLE) - d AS floating FROM t", &inputs);
    assert_eq!(must_ok(named_column(&result, "value").i64(), "signed difference").iter().collect::<Vec<_>>(),
        vec![Some(i64::MIN), Some(i64::MAX), Some(0), Some(0), None, None]);
    assert_eq!(must_ok(named_column(&result, "floating").f64(), "floating difference").iter().collect::<Vec<_>>(),
        vec![Some(-9223372036854775808.0), Some(9223372036854775808.0), Some(0.0), Some(0.0), None, None]);
    let inputs = single_table("t", must_ok(df! {
        "narrow" => [i32::MIN, 1_i32], "wide" => [1_i64, 9],
    }, "subtraction promotions"));
    let result = execute("SELECT narrow - wide AS value FROM t", &inputs);
    assert_eq!(column_i64_values(&result, "value"), vec![-2147483649, -8]);
}

#[test]
fn integer_addition_rejects_signed_wraparound() {
    for (boundary, delta, dtype) in [
        (i128::from(i32::MAX), 1_i128, DataType::Int32),
        (i128::from(i32::MIN), -1, DataType::Int32),
        (i128::from(i64::MAX), 1, DataType::Int64),
        (i128::from(i64::MIN), -1, DataType::Int64),
        (i128::MAX, 1, DataType::Int128),
        (i128::MIN, -1, DataType::Int128),
    ] {
        let frame = must_ok(DataFrame::new(2, vec![
            must_ok(Series::new("v".into(), &[boundary, 5_i128]).cast(&dtype), "addition boundary").into_column(),
            must_ok(Series::new("d".into(), &[delta, 2_i128]).cast(&dtype), "addition delta").into_column(),
        ]), "signed addition inputs");
        let inputs = single_table("t", frame);
        for expression in ["v + d".to_owned(), "v + (d + 0)".to_owned(), format!("v + ({delta})"), format!("({delta}) + v")] {
            let error = execute_err(&format!("SELECT {expression} AS value FROM t"), &inputs);
            assert!(error.to_string().contains("Integer addition overflow"), "{dtype:?}: {expression}: {error}");
        }
    }
}

#[test]
fn integer_addition_rejects_unsigned_wraparound() {
    for (boundary, dtype) in [(u64::from(u32::MAX), DataType::UInt32), (u64::MAX, DataType::UInt64)] {
        let frame = must_ok(DataFrame::new(2, vec![
            must_ok(Series::new("v".into(), &[boundary, 5_u64]).cast(&dtype), "unsigned boundary").into_column(),
            must_ok(Series::new("d".into(), &[1_u64, 2]).cast(&dtype), "unsigned delta").into_column(),
        ]), "unsigned addition inputs");
        let inputs = single_table("t", frame);
        for expression in ["v + d", "v + 1", "1 + v", "MAX(v) + 1"] {
            let error = execute_err(&format!("SELECT {expression} AS value FROM t"), &inputs);
            assert!(error.to_string().contains("Integer addition overflow"), "{dtype:?}: {expression}: {error}");
        }
    }
}

#[test]
fn integer_addition_preserves_valid_bounds_cancellation_nulls_and_promotions() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(i64::MIN), Some(i64::MAX), Some(-9), Some(9), None, Some(5)],
        "d" => [Some(0_i64), Some(0), Some(9), Some(-9), Some(1), None],
    }, "valid integer addition"));
    let result = execute("SELECT v + d AS total, CAST(v AS DOUBLE) + d AS floating FROM t", &inputs);
    assert_eq!(must_ok(named_column(&result, "total").i64(), "signed addition").iter().collect::<Vec<_>>(),
        vec![Some(i64::MIN), Some(i64::MAX), Some(0), Some(0), None, None]);
    assert_eq!(must_ok(named_column(&result, "floating").f64(), "floating addition").iter().collect::<Vec<_>>(),
        vec![Some(-9223372036854775808.0), Some(9223372036854775808.0), Some(0.0), Some(0.0), None, None]);
    let inputs = single_table("t", must_ok(df! {
        "narrow" => [i32::MAX, 1_i32], "wide" => [1_i64, 9],
        "unsigned" => [u64::MAX, 5], "signed" => [-1_i64, 2],
    }, "addition promotions"));
    let result = execute("SELECT narrow + wide AS widened, unsigned + signed AS mixed FROM t", &inputs);
    assert_eq!(column_i64_values(&result, "widened"), vec![2147483648, 10]);
    let mixed = must_ok(named_column(&result, "mixed").cast(&DataType::Float64), "numeric promotion values");
    assert_eq!(must_ok(mixed.f64(), "mixed addition").iter().collect::<Vec<_>>(),
        vec![Some(18446744073709551616.0), Some(7.0)]);
}

#[test]
fn integer_division_refuses_unrepresentable_signed_quotients() {
    for (minimum, dtype) in [
        (i128::from(i32::MIN), DataType::Int32),
        (i128::from(i64::MIN), DataType::Int64),
        (i128::MIN, DataType::Int128),
    ] {
        let frame = must_ok(DataFrame::new(2, vec![
            must_ok(Series::new("v".into(), &[minimum, 5_i128]).cast(&dtype), "signed minimum column").into_column(),
            must_ok(Series::new("d".into(), &[-1_i128, 2]).cast(&dtype), "signed divisor column").into_column(),
        ]), "division overflow inputs");
        let inputs = single_table("t", frame);
        for expression in ["v / d", "v / -1", "v / (d + 0)", "MIN(v) / -1"] {
            let error = execute_err(&format!("SELECT {expression} AS value FROM t"), &inputs);
            assert!(error.to_string().contains("Integer division overflow"), "{dtype:?}: {expression}: {error}");
        }
    }
}

#[test]
fn checked_integer_division_preserves_valid_extremes_nulls_modulo_and_floats() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(i64::MIN), Some(i64::MAX), Some(-7), None, Some(i64::MIN)],
        "d" => [Some(1_i64), Some(-1), Some(2), Some(-1), None],
    }, "valid division boundaries"));
    let result = execute(
        "SELECT v / d AS quotient, v % d AS remainder, \
         v / CAST(d AS DOUBLE) AS floating FROM t", &inputs,
    );
    assert_eq!(must_ok(named_column(&result, "quotient").i64(), "integer quotient").iter().collect::<Vec<_>>(),
        vec![Some(i64::MIN), Some(-i64::MAX), Some(-4), None, None]);
    assert_eq!(must_ok(named_column(&result, "remainder").i64(), "integer remainder").iter().collect::<Vec<_>>(),
        vec![Some(0), Some(0), Some(1), None, None]);
    assert_eq!(must_ok(named_column(&result, "floating").f64(), "floating division").iter().collect::<Vec<_>>(),
        vec![Some(-9223372036854775808.0), Some(-9223372036854775808.0), Some(-3.5), None, None]);
    let minimum = execute(
        "SELECT v / 1 AS identity, v / -2 AS half, v % -1 AS modulo FROM t WHERE d = 1", &inputs,
    );
    assert_eq!(column_i64_values(&minimum, "identity"), vec![i64::MIN]);
    assert_eq!(column_i64_values(&minimum, "half"), vec![4611686018427387904]);
    assert_eq!(column_i64_values(&minimum, "modulo"), vec![0]);
}

#[test]
fn wildcard_function_arguments_fail_unless_they_are_supported_row_counts() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(2_i64), None, Some(3)], "grp" => ["a", "a", "b"],
    }, "wildcard argument inputs"));
    for call in [
        "SUM(*)", "POWER(*, 2)", "UPPER(*)", "COUNT_DISTINCT(*)", "ABS(SUM(*))",
        "COALESCE(v, missing.*)", "COUNT(v, missing.*)", "COUNT_BIG(v, missing.*)",
        "COUNT(t.*)", "COUNT_BIG(t.*)", "COUNT(DISTINCT v, missing.*)",
        "COUNT(v, missing.*) OVER ()", "LAG(*) OVER ()", "CUM_SUM(*) OVER (ORDER BY v)",
    ] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT {call} AS output FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::FeatureNotSupported(_)), "{call}: {error}");
        }
    }
    let result = execute("SELECT COUNT(*) AS rows, COUNT_BIG(*) AS big_rows, COUNT(v) AS values FROM t", &inputs);
    assert_eq!(column_i64_values(&result, "rows"), vec![3]);
    assert_eq!(column_i64_values(&result, "big_rows"), vec![3]);
    assert_eq!(column_i64_values(&result, "values"), vec![2]);
    let grouped = execute("SELECT grp, COUNT(*) AS rows FROM t GROUP BY grp ORDER BY grp", &inputs);
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b"]);
    assert_eq!(column_i64_values(&grouped, "rows"), vec![2, 1]);
    let window = execute("SELECT *, COUNT(*) OVER (PARTITION BY grp) AS rows FROM t", &inputs);
    assert_eq!(column_i64_values(&window, "rows"), vec![2, 2, 1]);
    assert_eq!(must_ok(named_column(&window, "v").i64(), "projection wildcard").iter().collect::<Vec<_>>(),
        vec![Some(2), None, Some(3)]);
    let empty = execute("SELECT COUNT(*) AS rows, COUNT_BIG(*) AS big_rows FROM t WHERE 1=0", &inputs);
    assert_eq!(column_i64_values(&empty, "rows"), vec![0]);
    assert_eq!(column_i64_values(&empty, "big_rows"), vec![0]);
}

#[test]
fn named_function_arguments_fail_instead_of_being_bound_by_position() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [2_i64, 3], "label" => ["a", "b"],
    }, "named argument inputs"));
    for call in [
        "POWER(exponent => 3, base => 2)", "POWER(2, exponent => 3)",
        "UPPER(not_an_argument => label)", "COUNT(ignored_name => v)", "SUM(amount => v)",
        "STRING_AGG(value => label, '|')", "LPAD(text => label, 3, 'x')",
        "CONCAT_WS('|', first => label, second => label)",
        "LAG(value => v) OVER ()", "LEAD(value => v, 1, 99) OVER (ORDER BY v)",
        "CUM_SUM(value => v) OVER (ORDER BY v)",
    ] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT {call} AS output FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::FeatureNotSupported(_)), "{call}: {error}");
        }
    }
    let result = execute("SELECT POWER(2, 3) AS power, UPPER(label) AS upper FROM t", &inputs);
    assert_eq!(must_ok(named_column(&result, "power").f64(), "positional power").iter().collect::<Vec<_>>(),
        vec![Some(8.0), Some(8.0)]);
    assert_eq!(column_string_values(&result, "upper"), vec!["A", "B"]);
    let result = execute("SELECT COUNT(v) AS count, SUM(v) AS total FROM t", &inputs);
    assert_eq!(column_i64_values(&result, "count"), vec![2]);
    assert_eq!(column_i64_values(&result, "total"), vec![5]);
    let result = execute("SELECT LAG(v, 1, 99) OVER (ORDER BY v) AS previous FROM t", &inputs);
    assert_eq!(column_i64_values(&result, "previous"), vec![99, 2]);
}

#[test]
fn ordered_cumulative_windows_use_sorted_prefixes_and_original_output_rows() {
    let inputs = single_table("t", must_ok(df! {
        "k" => [Some(2_i64), None, Some(1), Some(1), None, Some(3)],
        "v" => [Some(20_i64), Some(10), None, Some(30), Some(50), Some(60)],
        "grp" => ["a", "a", "a", "b", "b", "b"],
    }, "ordered cumulative inputs"));
    let result = execute(
        "SELECT CUM_SUM(v) OVER (ORDER BY k NULLS LAST) AS total, \
         CUM_MIN(v) OVER (ORDER BY k NULLS LAST) AS minimum, \
         CUM_MAX(v) OVER (ORDER BY k NULLS LAST) AS maximum, \
         CUM_COUNT(v) OVER (ORDER BY k NULLS LAST) AS count, \
         CUM_SUM(v) OVER (PARTITION BY grp ORDER BY k NULLS LAST) AS partitioned, \
         CUM_SUM(v) OVER (ORDER BY k DESC NULLS FIRST) AS descending, \
         CUM_SUM(2) OVER (PARTITION BY grp ORDER BY k NULLS LAST) AS constant, \
         CUM_SUM(v) OVER (ORDER BY NULL) AS constant_key, \
         CUM_COUNT(NULL) OVER (ORDER BY k) AS null_count FROM t",
        &inputs,
    );
    for (name, expected) in [
        ("total", vec![Some(50_i64), Some(120), None, Some(30), Some(170), Some(110)]),
        ("minimum", vec![Some(20), Some(10), None, Some(30), Some(10), Some(20)]),
        ("maximum", vec![Some(30), Some(60), None, Some(30), Some(60), Some(60)]),
        ("count", vec![Some(2), Some(4), Some(0), Some(1), Some(5), Some(3)]),
        ("partitioned", vec![Some(20), Some(30), None, Some(30), Some(140), Some(90)]),
        ("descending", vec![Some(140), Some(10), None, Some(170), Some(60), Some(120)]),
        ("constant", vec![Some(4), Some(6), Some(2), Some(2), Some(6), Some(4)]),
        ("constant_key", vec![Some(20), Some(30), None, Some(60), Some(110), Some(170)]),
        ("null_count", vec![Some(0); 6]),
    ] {
        assert_eq!(must_ok(named_column(&result, name).i64(), name).iter().collect::<Vec<_>>(), expected, "{name}");
    }
    for function in ["CUM_SUM", "CUM_MIN", "CUM_MAX", "CUM_COUNT"] {
        let empty = execute(&format!("SELECT {function}(v) OVER (ORDER BY k) AS value FROM t WHERE 1=0"), &inputs);
        assert_eq!(empty.height(), 0);
        let window = "(ORDER BY k ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW)";
        let error = execute_err(&format!("SELECT {function}(v) OVER {window} FROM t"), &inputs);
        assert!(matches!(error, seaglass_sql::ExpressionError::FeatureNotSupported(_)), "{error}");
    }
}

#[test]
fn ordered_cumulative_integer_sums_check_sorted_not_input_prefixes() {
    let inputs = single_table("t", must_ok(df! {
        "k" => [1_i64, 3, 2], "v" => [i64::MAX, 1, -1],
    }, "sorted cancellation before overflow"));
    let result = execute("SELECT CUM_SUM(v) OVER (ORDER BY k) AS value FROM t", &inputs);
    assert_eq!(column_i64_values(&result, "value"), vec![i64::MAX, i64::MAX, i64::MAX - 1]);
    for values in [[i64::MAX, -1, 1], [i64::MIN, 1, -1]] {
        let inputs = single_table("t", must_ok(df! {
            "k" => [1_i64, 3, 2], "v" => values, "grp" => ["a", "a", "a"],
        }, "overflow in sorted prefix"));
        for window in ["(ORDER BY k)", "(PARTITION BY grp ORDER BY k)"] {
            let error = execute_err(&format!("SELECT CUM_SUM(v) OVER {window} FROM t"), &inputs);
            assert!(error.to_string().contains("SUM overflowed the 64-bit integer range"), "{error}");
        }
    }
}

#[test]
fn ordered_navigation_maps_results_back_to_rows_and_resets_at_partitions() {
    let inputs = single_table("t", must_ok(df! {
        "k" => [Some(2_i64), None, Some(1), Some(1), None, Some(3)],
        "v" => [Some(20_i64), Some(10), None, Some(30), Some(50), Some(60)],
        "grp" => ["a", "a", "a", "b", "b", "b"],
        "fallback" => [102_i64, 101, 104, 103, 105, 106],
    }, "ordered navigation inputs"));
    let result = execute(
        "SELECT LAG(v, 1, -1) OVER (ORDER BY k NULLS LAST) AS lagged, \
         LEAD(v, 1, fallback) OVER (ORDER BY k NULLS LAST) AS led, \
         LAG(v, 1, fallback) OVER (PARTITION BY grp ORDER BY k NULLS LAST) AS partitioned_lag, \
         LEAD(v, 1, -1) OVER (PARTITION BY grp ORDER BY k NULLS LAST) AS partitioned_lead, \
         LAG(v, 0, -1) OVER (ORDER BY k DESC NULLS FIRST) AS zero_offset, \
         LEAD(v, 9223372036854775807, fallback) OVER (ORDER BY k) AS huge_offset, \
         LAG(7, 1, fallback) OVER (PARTITION BY grp ORDER BY k NULLS LAST) AS constant FROM t",
        &inputs,
    );
    for (name, expected) in [
        ("lagged", vec![Some(30_i64), Some(60), Some(-1), None, Some(10), Some(20)]),
        ("led", vec![Some(60), Some(50), Some(30), Some(20), Some(105), Some(10)]),
        ("partitioned_lag", vec![None, Some(20), Some(104), Some(103), Some(60), Some(30)]),
        ("partitioned_lead", vec![Some(10), Some(-1), Some(20), Some(60), Some(-1), Some(50)]),
        ("zero_offset", vec![Some(20), Some(10), None, Some(30), Some(50), Some(60)]),
        ("huge_offset", vec![Some(102), Some(101), Some(104), Some(103), Some(105), Some(106)]),
        ("constant", vec![Some(7), Some(7), Some(104), Some(103), Some(7), Some(7)]),
    ] {
        assert_eq!(must_ok(named_column(&result, name).i64(), name).iter().collect::<Vec<_>>(), expected, "{name}");
    }
    for (order, expected) in [
        ("k DESC NULLS FIRST", vec![Some(60_i64), Some(-1), Some(20), None, Some(10), Some(50)]),
        ("k DESC NULLS LAST", vec![Some(60), Some(30), Some(20), None, Some(10), Some(-1)]),
        ("k ASC NULLS FIRST", vec![Some(30), Some(-1), Some(50), None, Some(10), Some(20)]),
    ] {
        let result = execute(&format!("SELECT LAG(v, 1, -1) OVER (ORDER BY {order}) AS chosen FROM t"), &inputs);
        assert_eq!(must_ok(named_column(&result, "chosen").i64(), "NULL ordering").iter().collect::<Vec<_>>(), expected, "{order}");
    }
    let constant_order = execute("SELECT LAG(v, 1, -1) OVER (ORDER BY 42) AS chosen FROM t", &inputs);
    assert_eq!(must_ok(named_column(&constant_order, "chosen").i64(), "constant order").iter().collect::<Vec<_>>(),
        vec![Some(-1), Some(20), Some(10), None, Some(30), Some(50)]);
    let empty = execute("SELECT LEAD(7) OVER (ORDER BY k) AS chosen FROM t WHERE 1=0", &inputs);
    assert_eq!(empty.height(), 0);
    let window = "(ORDER BY k ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW)";
    let framed = execute(&format!("SELECT LAG(v) OVER {window} AS chosen FROM t"), &inputs);
    let plain = execute("SELECT LAG(v) OVER (ORDER BY k) AS chosen FROM t", &inputs);
    assert_eq!(
        column_optional_i64_values(&framed, "chosen"),
        column_optional_i64_values(&plain, "chosen"),
        "{window}"
    );
    let missing = execute_err("SELECT LAG(v) OVER (ORDER BY missing) FROM t", &inputs);
    assert!(matches!(missing, seaglass_sql::ExpressionError::EvaluationError(_)), "{missing}");
}

#[test]
fn scalar_and_navigation_calls_refuse_ignored_distinct_arguments() {
    let inputs = single_table("t", must_ok(df! {
        "label" => ["b", "a", "b"], "v" => [2_i64, 1, 2], "grp" => ["a", "a", "b"],
    }, "unsupported function DISTINCT"));
    for call in [
        "UPPER(DISTINCT label)", "ABS(DISTINCT v)", "COALESCE(DISTINCT v, 0)",
        "CONCAT_WS(DISTINCT '|', label, label)", "LPAD(DISTINCT label, 3, 'x')",
        "MOD(DISTINCT v, 2)", "LAG(DISTINCT v) OVER ()", "LEAD(DISTINCT v) OVER ()",
        "FIRST_VALUE(DISTINCT v) OVER ()", "LAST_VALUE(DISTINCT v) OVER ()",
        "NTH_VALUE(DISTINCT v, 1) OVER ()", "CUM_SUM(DISTINCT v) OVER ()",
        "CUM_MIN(DISTINCT v) OVER ()", "CUM_MAX(DISTINCT v) OVER ()", "CUM_COUNT(DISTINCT v) OVER ()",
    ] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT {call} AS output FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::FeatureNotSupported(_)), "{call}: {error}");
        }
    }
    let scalar = execute("SELECT DISTINCT UPPER(label) AS output FROM t ORDER BY output", &inputs);
    assert_eq!(column_string_values(&scalar, "output"), vec!["A", "B"]);
    let aggregate = execute(
        "SELECT SUM(DISTINCT v) AS total, COUNT(DISTINCT v) AS count, \
         STRING_AGG(DISTINCT label, '|' ORDER BY label) AS strings, \
         LIST_JOIN(ARRAY_AGG(DISTINCT label ORDER BY label), '|') AS arrays FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&aggregate, "total"), vec![3]);
    assert_eq!(column_i64_values(&aggregate, "count"), vec![2]);
    assert_eq!(column_string_values(&aggregate, "strings"), vec!["a|b"]);
    assert_eq!(column_string_values(&aggregate, "arrays"), vec!["a|b"]);
    let window = execute(
        "SELECT COUNT(DISTINCT v) OVER (PARTITION BY grp) AS count, \
         LAG(v) OVER () AS previous FROM t", &inputs,
    );
    assert_eq!(column_i64_values(&window, "count"), vec![2, 2, 1]);
    assert_eq!(must_ok(named_column(&window, "previous").i64(), "navigation control").iter().collect::<Vec<_>>(),
        vec![None, Some(2), Some(1)]);
}

#[test]
fn scalar_and_navigation_calls_refuse_internal_ordering_instead_of_ignoring_it() {
    let inputs = single_table("t", must_ok(df! {
        "label" => ["b", "a", "c"], "v" => [2_i64, 1, 3],
    }, "unsupported function ordering"));
    for order in ["missing", "v DESC"] {
        for call in [
            format!("UPPER(label ORDER BY {order})"),
            format!("ABS(v ORDER BY {order})"),
            format!("COALESCE(v, 0 ORDER BY {order})"),
            format!("CONCAT_WS('|', label, label ORDER BY {order})"),
            format!("LPAD(label, 3, 'x' ORDER BY {order})"),
            format!("MOD(v, 2 ORDER BY {order})"),
            format!("LAG(v ORDER BY {order}) OVER ()"),
            format!("LEAD(v ORDER BY {order}) OVER ()"),
            format!("FIRST_VALUE(v ORDER BY {order}) OVER ()"),
            format!("LAST_VALUE(v ORDER BY {order}) OVER ()"),
            format!("NTH_VALUE(v, 1 ORDER BY {order}) OVER ()"),
            format!("CUM_SUM(v ORDER BY {order}) OVER ()"),
        ] {
            for filter in ["", " WHERE 1=0"] {
                let error = execute_err(&format!("SELECT {call} AS output FROM t{filter}"), &inputs);
                assert!(matches!(error, seaglass_sql::ExpressionError::FeatureNotSupported(_)), "{call}: {error}");
            }
        }
    }
    let scalar = execute("SELECT UPPER(label) AS output FROM t ORDER BY v", &inputs);
    assert_eq!(column_string_values(&scalar, "output"), vec!["A", "B", "C"]);
    let window = execute(
        "SELECT ROW_NUMBER() OVER (ORDER BY v) AS position, \
         FIRST_VALUE(v) OVER (ORDER BY v) AS first FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&window, "position"), vec![2, 1, 3]);
    assert_eq!(column_i64_values(&window, "first"), vec![1, 1, 1]);
    let aggregates = execute(
        "SELECT STRING_AGG(label, '|' ORDER BY v DESC) AS strings, \
         GROUP_CONCAT(label, '|' ORDER BY v DESC) AS concatenated, \
         LIST_JOIN(ARRAY_AGG(label ORDER BY v DESC), '|') AS arrays FROM t",
        &inputs,
    );
    for column in ["strings", "concatenated", "arrays"] {
        assert_eq!(column_string_values(&aggregates, column), vec!["c|b|a"]);
    }
}

#[test]
fn aggregate_ordering_broadcasts_constant_keys_without_losing_rows() {
    let inputs = single_table("t", must_ok(df! {
        "label" => ["b", "a", "b", "c"], "priority" => [2_i64, 1, 4, 3],
        "grp" => ["a", "a", "a", "b"],
    }, "constant order keys"));
    for function in ["STRING_AGG", "GROUP_CONCAT", "ARRAY_AGG"] {
        let aggregate = |order: &str, distinct: bool| {
            let distinct = if distinct { "DISTINCT " } else { "" };
            if function == "ARRAY_AGG" {
                format!("LIST_JOIN(ARRAY_AGG({distinct}label ORDER BY {order}), '|')")
            } else {
                format!("{function}({distinct}label, '|' ORDER BY {order})")
            }
        };
        for key in ["'x'", "NULL", "42", "ABS(-2)", "CAST('2026-01-01' AS DATE)"] {
            let result = execute(&format!("SELECT {} AS joined FROM t", aggregate(key, false)), &inputs);
            let joined = column_string_values(&result, "joined");
            let mut values: Vec<_> = joined[0].split('|').collect();
            values.sort_unstable();
            assert_eq!(values, vec!["a", "b", "b", "c"], "{function} ORDER BY {key}");
            let result = execute(&format!(
                "SELECT {} AS joined FROM t", aggregate(&format!("{key}, priority DESC"), false)
            ), &inputs);
            assert_eq!(column_string_values(&result, "joined"), vec!["b|c|b|a"]);
        }
        let result = execute(&format!("SELECT {} AS joined FROM t", aggregate("42", true)), &inputs);
        let joined = column_string_values(&result, "joined");
        let mut values: Vec<_> = joined[0].split('|').collect();
        values.sort_unstable();
        assert_eq!(values, vec!["a", "b", "c"]);
        let result = execute(&format!(
            "SELECT grp, {} AS joined FROM t GROUP BY grp ORDER BY grp", aggregate("NULL, priority DESC", false)
        ), &inputs);
        assert_eq!(column_string_values(&result, "joined"), vec!["b|b|a", "c"]);
        let empty = execute(&format!("SELECT {} AS joined FROM t WHERE 1=0", aggregate("42", false)), &inputs);
        assert_eq!(empty.height(), 1);
        assert!(must_ok(named_column(&empty, "joined").get(0), "empty constant ordering").is_null());
        let error = execute_err(&format!(
            "SELECT {} AS joined FROM t", aggregate("CAST('bad' AS DATE)", false)
        ), &inputs);
        assert!(matches!(error, seaglass_sql::ExpressionError::EvaluationError(_)), "{error}");
    }
    let window = execute(
        "SELECT STRING_AGG(label, '|' ORDER BY 42, priority DESC) OVER (PARTITION BY grp) AS joined FROM t",
        &inputs,
    );
    assert_eq!(column_string_values(&window, "joined"), vec!["b|b|a", "b|b|a", "b|b|a", "c"]);
}

#[test]
fn ordered_distinct_arrays_keep_sorted_values_nulls_and_limit_after_deduplication() {
    let inputs = single_table("t", must_ok(df! {
        "value" => [Some(2_i64), Some(1), Some(2), None, Some(3), None],
        "priority" => [2_i64, 1, 6, 4, 5, 3], "grp" => ["a", "a", "a", "b", "b", "b"],
    }, "ordered DISTINCT arrays"));
    let result = execute(
        "SELECT ARRAY_AGG(DISTINCT value ORDER BY priority DESC) AS ordered, \
         ARRAY_AGG(DISTINCT value ORDER BY priority DESC LIMIT 2) AS limited, \
         ARRAY_AGG(DISTINCT value ORDER BY value NULLS FIRST) AS null_first, \
         ARRAY_AGG(DISTINCT value ORDER BY priority LIMIT 0) AS zero FROM t",
        &inputs,
    );
    for (name, expected) in [
        ("ordered", vec![Some(2_i64), Some(3), None, Some(1)]),
        ("limited", vec![Some(2), Some(3)]),
        ("null_first", vec![None, Some(1), Some(2), Some(3)]),
        ("zero", vec![]),
    ] {
        let AnyValue::List(values) = must_ok(named_column(&result, name).get(0), name) else {
            panic!("{name} must be an array");
        };
        assert_eq!(must_ok(values.i64(), name).iter().collect::<Vec<_>>(), expected, "{name}");
    }
    let grouped = execute(
        "SELECT grp, ARRAY_AGG(DISTINCT value ORDER BY priority DESC LIMIT 2) AS values \
         FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b"]);
    for (index, expected) in [(0, vec![Some(2_i64), Some(1)]), (1, vec![Some(3), None])] {
        let AnyValue::List(values) = must_ok(named_column(&grouped, "values").get(index), "group values") else {
            panic!("expected group array");
        };
        assert_eq!(must_ok(values.i64(), "group values").iter().collect::<Vec<_>>(), expected);
    }
    let empty = execute(
        "SELECT ARRAY_AGG(DISTINCT value ORDER BY priority) AS values FROM t WHERE 1=0",
        &inputs,
    );
    assert_eq!(empty.height(), 1);
    assert!(must_ok(named_column(&empty, "values").get(0), "empty array").is_null());
}

#[test]
fn ordered_distinct_string_aggregates_sort_before_removing_rows() {
    let inputs = single_table("t", must_ok(df! {
        "label" => [Some("b"), Some("a"), Some("b"), None, Some("c"), Some("a")],
        "priority" => [2_i64, 1, 6, 4, 5, 3],
        "grp" => ["a", "a", "a", "b", "b", "b"],
    }, "ordered DISTINCT strings"));
    for function in ["STRING_AGG", "GROUP_CONCAT"] {
        let result = execute(&format!(
            "SELECT {function}(DISTINCT label, '|' ORDER BY label) AS alphabetic, \
             {function}(DISTINCT label, '|' ORDER BY priority DESC) AS priority, \
             {function}(label, '|' ORDER BY priority DESC) AS ordinary FROM t"
        ), &inputs);
        assert_eq!(column_string_values(&result, "alphabetic"), vec!["a|b|c"]);
        assert_eq!(column_string_values(&result, "priority"), vec!["b|c|a"]);
        assert_eq!(column_string_values(&result, "ordinary"), vec!["b|c|a|b|a"]);
        let grouped = execute(&format!(
            "SELECT grp, {function}(DISTINCT label, '|' ORDER BY priority DESC) AS joined \
             FROM t GROUP BY grp ORDER BY grp"
        ), &inputs);
        assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b"]);
        assert_eq!(column_string_values(&grouped, "joined"), vec!["b|a", "c|a"]);
        for filter in [" WHERE 1=0", " WHERE label IS NULL"] {
            let empty = execute(&format!(
                "SELECT {function}(DISTINCT label, '|' ORDER BY priority) AS joined FROM t{filter}"
            ), &inputs);
            assert_eq!(empty.height(), 1);
            assert!(must_ok(named_column(&empty, "joined").get(0), "empty string aggregate").is_null());
        }
        let missing = execute_err(&format!(
            "SELECT {function}(DISTINCT label, '|' ORDER BY missing) FROM t"
        ), &inputs);
        assert!(missing.to_string().contains("missing"), "{missing}");
    }
}

#[test]
fn cumulative_integer_sums_fail_on_out_of_range_prefixes() {
    for values in [[i64::MAX, 1, -1], [i64::MIN, -1, 1]] {
        let inputs = single_table("t", must_ok(df! {
            "v" => values, "grp" => ["a", "a", "a"],
        }, "overflow prefixes"));
        for window in ["()", "(PARTITION BY grp)"] {
            let error = execute_err(&format!("SELECT CUM_SUM(v) OVER {window} AS total FROM t"), &inputs);
            assert!(error.to_string().contains("SUM overflowed the 64-bit integer range"), "{error}");
        }
    }
    let inputs = single_table("t", must_ok(df!("v" => [1_i64, 2]), "constant overflow context"));
    let error = execute_err("SELECT CUM_SUM(9223372036854775807) OVER () AS total FROM t", &inputs);
    assert!(error.to_string().contains("SUM overflowed the 64-bit integer range"), "{error}");
}

#[test]
fn cumulative_integer_sums_preserve_precision_nulls_and_partition_boundaries() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(9007199254740993_i64), None, Some(1), Some(-1)],
        "grp" => ["a", "a", "a", "b"],
    }, "exact cumulative prefixes"));
    let result = execute(
        "SELECT CUM_SUM(v) OVER () AS total, CUM_SUM(v) OVER (PARTITION BY grp) AS partitioned FROM t",
        &inputs,
    );
    assert_eq!(must_ok(named_column(&result, "total").i64(), "total").iter().collect::<Vec<_>>(),
        vec![Some(9007199254740993), None, Some(9007199254740994), Some(9007199254740993)]);
    assert_eq!(must_ok(named_column(&result, "partitioned").i64(), "partitioned").iter().collect::<Vec<_>>(),
        vec![Some(9007199254740993), None, Some(9007199254740994), Some(-1)]);
    let inputs = single_table("t", must_ok(df! {
        "v" => [i64::MAX, i64::MIN], "grp" => ["a", "b"],
        "small" => [i32::MAX, 1], "float" => [1.25_f64, 2.5],
    }, "cumulative type boundaries"));
    let result = execute(
        "SELECT CUM_SUM(v) OVER (PARTITION BY grp) AS boundaries, \
         CUM_SUM(small) OVER () AS widened, CUM_SUM(float) OVER () AS floating FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&result, "boundaries"), vec![i64::MAX, i64::MIN]);
    assert_eq!(column_i64_values(&result, "widened"), vec![2147483647, 2147483648]);
    assert_eq!(must_ok(named_column(&result, "floating").f64(), "floating").iter().collect::<Vec<_>>(),
        vec![Some(1.25), Some(3.75)]);
}

#[test]
fn ranking_windows_honor_explicit_null_placement_in_both_directions() {
    let inputs = single_table("t", must_ok(df! {
        "id" => [1_i64, 2, 3, 4, 5], "k" => [Some(2_i64), None, Some(1), None, Some(1)],
        "grp" => ["a", "a", "a", "a", "b"],
    }, "explicit NULL placement inputs"));
    for (order, row_numbers, ranks, dense) in [
        ("ASC NULLS FIRST", vec![5_i64, 1, 3, 2, 4], vec![5_i64, 1, 3, 1, 3], vec![3_i64, 1, 2, 1, 2]),
        ("ASC NULLS LAST", vec![3, 4, 1, 5, 2], vec![3, 4, 1, 4, 1], vec![2, 3, 1, 3, 1]),
        ("DESC NULLS FIRST", vec![3, 1, 4, 2, 5], vec![3, 1, 4, 1, 4], vec![2, 1, 3, 1, 3]),
        ("DESC NULLS LAST", vec![1, 4, 2, 5, 3], vec![1, 4, 2, 4, 2], vec![1, 3, 2, 3, 2]),
    ] {
        let result = execute(&format!(
            "SELECT id, ROW_NUMBER() OVER (ORDER BY k {order}) AS numbered, \
             RANK() OVER (ORDER BY k {order}) AS ranked, \
             DENSE_RANK() OVER (ORDER BY k {order}) AS dense FROM t"
        ), &inputs);
        assert_eq!(column_i64_values(&result, "id"), vec![1, 2, 3, 4, 5]);
        for (name, expected) in [("numbered", row_numbers), ("ranked", ranks), ("dense", dense)] {
            assert_eq!(column_i64_values(&result, name), expected, "{name} {order}");
        }
    }
    let partitioned = execute(
        "SELECT ROW_NUMBER() OVER (PARTITION BY grp ORDER BY k ASC NULLS FIRST) AS numbered, \
         RANK() OVER (PARTITION BY grp ORDER BY k DESC NULLS LAST) AS ranked, \
         DENSE_RANK() OVER (PARTITION BY grp ORDER BY k DESC NULLS LAST) AS dense FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&partitioned, "numbered"), vec![4, 1, 3, 2, 1]);
    assert_eq!(column_i64_values(&partitioned, "ranked"), vec![1, 3, 2, 3, 1]);
    assert_eq!(column_i64_values(&partitioned, "dense"), vec![1, 3, 2, 3, 1]);
    let empty = execute(
        "SELECT ROW_NUMBER() OVER (ORDER BY NULL NULLS FIRST) AS numbered, \
         RANK() OVER (ORDER BY k DESC NULLS LAST) AS ranked FROM t WHERE 1=0",
        &inputs,
    );
    assert_eq!(empty.height(), 0);
    assert_eq!(named_column(&empty, "numbered").dtype(), &DataType::Int64);
}

#[test]
fn distinct_wildcard_counts_fail_instead_of_becoming_ordinary_counts() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(1_i64), Some(1), None], "grp" => ["a", "a", "b"],
    }, "DISTINCT wildcard inputs"));
    for call in ["COUNT(DISTINCT *)", "COUNT_BIG(DISTINCT *)"] {
        for filter in ["", " WHERE 1=0"] {
            let error = execute_err(&format!("SELECT {call} AS counted FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::FeatureNotSupported(_)), "{error:?}");
            assert!(error.to_string().contains("DISTINCT *"), "{error}");
        }
    }
    for window in ["()", "(PARTITION BY grp)"] {
        let error = execute_err(&format!(
            "SELECT COUNT(DISTINCT *) OVER {window} AS counted FROM t"
        ), &inputs);
        assert!(error.to_string().contains("DISTINCT *"), "{error}");
    }
    let result = execute(
        "SELECT COUNT(*) AS rows, COUNT_BIG(*) AS big_rows, COUNT(DISTINCT v) AS scalar, \
         COUNT(DISTINCT v, grp) AS tuples, COUNT_BIG(DISTINCT v, grp) AS big_tuples FROM t",
        &inputs,
    );
    for (name, expected) in [("rows", 3_i64), ("big_rows", 3), ("scalar", 1), ("tuples", 1), ("big_tuples", 1)] {
        assert_eq!(column_i64_values(&result, name), vec![expected], "{name}");
    }
    let window = execute(
        "SELECT COUNT(*) OVER (PARTITION BY grp) AS rows, \
         COUNT(DISTINCT v, grp) OVER (PARTITION BY grp) AS tuples FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&window, "rows"), vec![2, 2, 1]);
    assert_eq!(column_i64_values(&window, "tuples"), vec![1, 1, 0]);
}

#[test]
fn column_navigation_defaults_use_current_rows_only_when_offsets_are_outside() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(1_i64), None, Some(3), Some(4)],
        "fallback" => [Some(10_i64), Some(20), Some(30), None],
        "grp" => ["a", "b", "a", "a"],
    }, "row-dependent navigation inputs"));
    let result = execute(
        "SELECT LAG(v,1,fallback) OVER () AS lagged, LEAD(v,1,fallback) OVER () AS led, \
         LAG(v,1,fallback) OVER (PARTITION BY grp) AS partitioned_lag, \
         LEAD(v,1,fallback + 1) OVER (PARTITION BY grp) AS partitioned_lead, \
         LAG(v,0,fallback) OVER () AS zero_offset, \
         LEAD(v,9223372036854775807,fallback) OVER () AS huge FROM t",
        &inputs,
    );
    assert_eq!(result.height(), 4);
    for (name, expected) in [
        ("lagged", vec![Some(10_i64), Some(1), None, Some(3)]),
        ("led", vec![None, Some(3), Some(4), None]),
        ("partitioned_lag", vec![Some(10), Some(20), Some(1), Some(3)]),
        ("partitioned_lead", vec![Some(3), Some(21), Some(4), None]),
        ("zero_offset", vec![Some(1), None, Some(3), Some(4)]),
        ("huge", vec![Some(10), Some(20), Some(30), None]),
    ] {
        assert_eq!(must_ok(named_column(&result, name).i64(), name).iter().collect::<Vec<_>>(), expected, "{name}");
    }
    let empty = execute(
        "SELECT LAG(v,1,fallback) OVER () AS lagged, \
         LEAD(v,1,fallback) OVER (PARTITION BY grp) AS led FROM t WHERE 1=0",
        &inputs,
    );
    assert_eq!(empty.height(), 0);
    for name in ["lagged", "led"] { assert_eq!(named_column(&empty, name).dtype(), &DataType::Int64); }
}

#[test]
fn row_dependent_navigation_defaults_preserve_text_and_date_values() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some("a"), None, Some("c")], "fallback" => ["first", "middle", "last"],
        "day" => ["2024-01-01", "2024-01-02", "2024-01-03"],
    }, "typed navigation defaults"));
    let result = execute(
        "SELECT LAG(v,1,fallback) OVER () AS lagged, LEAD(v,1,fallback) OVER () AS led, \
         LEAD(CAST(day AS DATE),1,CAST(day AS DATE)) OVER () AS dates FROM t",
        &inputs,
    );
    assert_eq!(column_optional_string_values(&result, "lagged"), vec![Some("first"), Some("a"), None]);
    assert_eq!(column_optional_string_values(&result, "led"), vec![None, Some("c"), Some("last")]);
    assert_eq!(named_column(&result, "dates").dtype(), &DataType::Date);
    let dates = must_ok(named_column(&result, "dates").cast(&DataType::String), "date text");
    assert_eq!(must_ok(dates.str(), "dates").iter().collect::<Vec<_>>(),
        vec![Some("2024-01-02"), Some("2024-01-03"), Some("2024-01-03")]);
}

#[test]
fn ordered_first_value_preserves_constants_and_evaluates_ordering() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [2_i64, 1, 3], "grp" => ["a", "b", "a"],
    }, "edge window inputs"));
    for filter in ["", " WHERE 1=0"] {
        let result = execute(&format!(
            "SELECT v, FIRST_VALUE(7) OVER (ORDER BY v) AS whole, \
             FIRST_VALUE(ABS(-7)) OVER (PARTITION BY grp ORDER BY v DESC) AS partitioned, \
             FIRST_VALUE('é') OVER (ORDER BY v NULLS FIRST) AS text, \
             FIRST_VALUE(DATE '2024-01-02') OVER (ORDER BY v) AS day, \
             FIRST_VALUE(NULL) OVER (ORDER BY v) AS null_value, \
             FIRST_VALUE(v) OVER (PARTITION BY grp ORDER BY v DESC) AS column_value \
             FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), if filter.is_empty() { 3 } else { 0 });
        assert_eq!(named_column(&result, "day").dtype(), &DataType::Date);
        assert!(matches!(named_column(&result, "whole").dtype(), DataType::Int32 | DataType::Int64));
        if !filter.is_empty() { continue; }
        assert_eq!(column_i64_values(&result, "v"), vec![2, 1, 3]);
        for name in ["whole", "partitioned"] {
            for index in 0..3 {
                let value = must_ok(named_column(&result, name).get(index), name);
                assert_eq!(must_ok(value.try_extract::<i64>(), name), 7);
            }
        }
        assert_eq!(column_string_values(&result, "text"), vec!["é"; 3]);
        assert_eq!(named_column(&result, "null_value").null_count(), 3);
        let dates = must_ok(named_column(&result, "day").cast(&DataType::String), "date text");
        assert_eq!(must_ok(dates.str(), "date strings").iter().collect::<Vec<_>>(),
            vec![Some("2024-01-02"); 3]);
        assert_eq!(column_i64_values(&result, "column_value"), vec![3, 1, 3]);
    }
    let missing = execute_err("SELECT FIRST_VALUE(7) OVER (ORDER BY missing) FROM t", &inputs);
    assert!(missing.to_string().contains("missing"), "{missing}");
    let invalid = execute_err("SELECT FIRST_VALUE(7) OVER (ORDER BY v/(v-1)) FROM t", &inputs);
    assert!(invalid.to_string().contains("Division by zero"), "{invalid}");
}

#[test]
fn ordered_constant_first_value_does_not_hide_invalid_operands_on_empty_input() {
    let frame = must_ok(df!("n" => [1_i64,2,3], "g" => [1_i64,1,2]), "constant first-value operands");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for filter in [""," WHERE 1=0"] {
            for partition in ["","PARTITION BY g "] {
                for (value,order) in [("7","CAST(ARRAY[1] AS INTEGER)"),("CAST(ARRAY[1] AS INTEGER)","n"),("7","missing")] {
                    let query = format!("SELECT FIRST_VALUE({value}) OVER ({partition}ORDER BY {order}) AS value FROM input{filter}");
                    assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
                }
            }
            for partition in ["missing","CAST(ARRAY[1] AS INTEGER)"] {
                let query = format!("SELECT FIRST_VALUE(7) OVER (PARTITION BY {partition} ORDER BY n) AS value FROM input{filter}");
                assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
            }
        }
    }
}

#[test]
fn ordered_constant_first_value_preserves_row_views_and_empty_data_dependent_ordering() {
    let frame = must_ok(df!("n" => [1_i64,2,3,4], "g" => [Some(1_i64),None,Some(1),Some(2)]), "constant first-value rows");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,3)), "chunked first-value rows");
    for input in [frame.clone(),frame.slice(1,3),chunked,frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for order in ["n DESC NULLS FIRST","NULL","ABS(-1)"] {
            let query = format!("SELECT FIRST_VALUE('é🙂') OVER (PARTITION BY g ORDER BY {order}) AS value FROM input");
            let output = execute(&query,&inputs);
            assert_eq!(must_ok(named_column(&output,"value").str(), "constant first-value text").iter().collect::<Vec<_>>(),vec![Some("é🙂");rows],"{query}");
        }
        let query = "SELECT FIRST_VALUE(7) OVER (PARTITION BY g ORDER BY 1/(n-n)) AS value FROM input";
        if rows == 0 {
            assert_eq!(execute(query,&inputs).height(),0);
        } else {
            assert!(seaglass_sql::engine::statement_translator::execute(query,&inputs).is_err());
        }
    }
}

#[test]
fn ordered_constant_first_value_keeps_aggregate_operands_in_partition_scope() {
    let inputs = single_table("input",must_ok(df!("n" => [4_000_000_000_000_000_000_i64;3], "g" => [1_i64,1,2]), "aggregate-dependent first values"));
    for (query,expected) in [
        ("SELECT FIRST_VALUE(SUM(1)) OVER (PARTITION BY g ORDER BY n) AS value FROM input",vec![Some(2_i64),Some(2),Some(1)]),
        ("SELECT FIRST_VALUE(7) OVER (PARTITION BY g ORDER BY SUM(n)) AS value FROM input",vec![Some(7_i64);3]),
    ] {
        // Each partition sum fits BIGINT; evaluating SUM(n) over the whole input would overflow.
        let output = execute(query,&inputs);
        let values = must_ok(named_column(&output,"value").cast(&DataType::Int64), "first-value integer view");
        assert_eq!(must_ok(values.i64(), "first-value integers").iter().collect::<Vec<_>>(),expected,"{query}");
    }
}

#[test]
fn unordered_ranking_binds_partitions_without_changing_peer_or_row_counts() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [1_i64, 2, 3], "grp" => [Some("a"), None, Some("a")],
    }, "unordered ranking inputs"));
    for name in ["RANK", "DENSE_RANK"] {
        for (filter, expected_rows) in [("", 3), (" WHERE 1=0", 0)] {
            for partition in ["", "PARTITION BY grp", "PARTITION BY NULL", "PARTITION BY ABS(v)"] {
                let result = execute(&format!(
                    "SELECT {name}() OVER ({partition}) AS ranked FROM t{filter}"
                ), &inputs);
                assert_eq!(result.height(), expected_rows, "{name} {partition}{filter}");
                assert_eq!(named_column(&result, "ranked").dtype(), &DataType::Int64);
                assert_eq!(column_i64_values(&result, "ranked"), vec![1; expected_rows]);
            }
            let missing = execute_err(&format!(
                "SELECT {name}() OVER (PARTITION BY missing) AS ranked FROM t{filter}"
            ), &inputs);
            assert!(missing.to_string().contains("missing"), "{name}{filter}: {missing}");
        }
        let invalid = execute_err(&format!(
            "SELECT {name}() OVER (PARTITION BY v / (v - 1)) AS ranked FROM t"
        ), &inputs);
        assert!(invalid.to_string().contains("Division by zero"), "{name}: {invalid}");
    }
}

#[test]
fn rank_functions_reject_arguments_before_window_fast_paths() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [2_i64, 1, 2], "grp" => ["a", "b", "a"],
    }, "ranking arity inputs"));
    for name in ["RANK", "DENSE_RANK"] {
        for (arguments, count) in [("999", 1), ("missing", 1), ("v, 999", 2), ("*", 1)] {
            for window in ["()", "(ORDER BY v)", "(PARTITION BY grp ORDER BY v)"] {
                for filter in ["", " WHERE 1=0"] {
                    let error = execute_err(&format!(
                        "SELECT {name}({arguments}) OVER {window} AS value FROM t{filter}"
                    ), &inputs);
                    match error {
                        seaglass_sql::ExpressionError::InvalidArgumentCount { function, expected, actual } => {
                            assert_eq!(function, name);
                            assert_eq!(expected, 0);
                            assert_eq!(actual, count);
                        }
                        other => panic!("{name}({arguments}) OVER {window}{filter}: {other:?}"),
                    }
                }
            }
        }
    }
    let valid = execute(
        "SELECT v, RANK() OVER () AS peers, RANK() OVER (ORDER BY v) AS ranked, \
         DENSE_RANK() OVER (ORDER BY v) AS dense, \
         DENSE_RANK() OVER (PARTITION BY grp ORDER BY v) AS partitioned FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&valid, "v"), vec![2, 1, 2]);
    for index in 0..3 {
        let peer = must_ok(named_column(&valid, "peers").get(index), "peer");
        assert_eq!(must_ok(peer.try_extract::<i64>(), "peer value"), 1);
    }
    assert_eq!(column_i64_values(&valid, "ranked"), vec![2, 1, 2]);
    assert_eq!(column_i64_values(&valid, "dense"), vec![2, 1, 2]);
    assert_eq!(column_i64_values(&valid, "partitioned"), vec![1; 3]);
}

#[test]
fn rank_and_dense_rank_include_null_peers_and_preserve_gaps() {
    let inputs = single_table("t", must_ok(df! {
        "id" => [1_i64, 2, 3, 4, 5], "k" => [Some(2_i64), None, Some(1), None, Some(1)],
        "grp" => ["a", "a", "a", "a", "b"],
    }, "ranking inputs"));
    let result = execute(
        "SELECT id, RANK() OVER (ORDER BY k) AS ranked, \
         DENSE_RANK() OVER (ORDER BY k) AS dense, \
         RANK() OVER (ORDER BY k DESC) AS descending, \
         DENSE_RANK() OVER (ORDER BY k DESC) AS dense_descending, \
         RANK() OVER (PARTITION BY grp ORDER BY k DESC) AS partitioned, \
         DENSE_RANK() OVER (PARTITION BY grp ORDER BY k) AS partitioned_dense, \
         RANK() OVER (ORDER BY NULL) AS null_constant, \
         DENSE_RANK() OVER (PARTITION BY grp ORDER BY ABS(-1)) AS constant_key FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&result, "id"), vec![1, 2, 3, 4, 5]);
    for (name, expected) in [
        ("ranked", vec![3_i64, 4, 1, 4, 1]), ("dense", vec![2, 3, 1, 3, 1]),
        ("descending", vec![1, 4, 2, 4, 2]), ("dense_descending", vec![1, 3, 2, 3, 2]),
        ("partitioned", vec![1, 3, 2, 3, 1]), ("partitioned_dense", vec![2, 3, 1, 3, 1]),
        ("null_constant", vec![1; 5]), ("constant_key", vec![1; 5]),
    ] {
        assert_eq!(column_i64_values(&result, name), expected, "{name}");
    }
    let empty = execute(
        "SELECT RANK() OVER (ORDER BY NULL) AS ranked, \
         DENSE_RANK() OVER (PARTITION BY grp ORDER BY 1) AS dense FROM t WHERE 1=0",
        &inputs,
    );
    assert_eq!(empty.height(), 0);
    for name in ["ranked", "dense"] {
        assert_eq!(named_column(&empty, name).dtype(), &DataType::Int64);
    }
}

#[test]
fn ordered_row_number_includes_null_and_constant_keys() {
    let inputs = single_table("t", must_ok(df! {
        "id" => [1_i64, 2, 3, 4], "k" => [Some(2_i64), None, Some(1), None],
        "grp" => ["a", "b", "a", "a"],
    }, "row number inputs"));
    let result = execute(
        "SELECT id, ROW_NUMBER() OVER (ORDER BY k) AS ascending, \
         ROW_NUMBER() OVER (ORDER BY k DESC) AS descending, \
         ROW_NUMBER() OVER (ORDER BY 1) AS constant_key, \
         ROW_NUMBER() OVER (ORDER BY NULL) AS null_key, \
         ROW_NUMBER() OVER (PARTITION BY grp ORDER BY k) AS partitioned, \
         ROW_NUMBER() OVER (PARTITION BY grp ORDER BY ABS(-1)) AS partitioned_constant FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&result, "id"), vec![1, 2, 3, 4]);
    for (name, expected) in [
        ("ascending", vec![2_i64, 3, 1, 4]),
        ("descending", vec![1, 3, 2, 4]),
        ("constant_key", vec![1, 2, 3, 4]), ("null_key", vec![1, 2, 3, 4]),
        ("partitioned", vec![2, 1, 1, 3]),
        ("partitioned_constant", vec![1, 1, 2, 3]),
    ] {
        assert_eq!(column_i64_values(&result, name), expected, "{name}");
    }
    let empty = execute(
        "SELECT ROW_NUMBER() OVER (ORDER BY 1) AS constant_key, \
         ROW_NUMBER() OVER (PARTITION BY grp ORDER BY k) AS nullable_key FROM t WHERE 1=0",
        &inputs,
    );
    assert_eq!(empty.height(), 0);
    assert_eq!(named_column(&empty, "constant_key").dtype(), &DataType::Int64);
}

#[test]
fn cumulative_constants_advance_per_input_row_and_restart_per_partition() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [1_i64, 2, 3], "grp" => ["a", "b", "a"],
    }, "cumulative inputs"));
    let result = execute(
        "SELECT v, CUM_SUM(2) OVER () AS total, CUM_COUNT(2) OVER () AS counted, \
         CUM_SUM(ABS(-2)) OVER (PARTITION BY grp) AS partitioned, \
         CUM_COUNT(2) OVER (PARTITION BY grp) AS partition_count, \
         CUM_MIN(2) OVER () AS minimum, CUM_MAX(2) OVER () AS maximum, \
         CUM_SUM(v) OVER () AS column_total, \
         CUM_COUNT(NULL) OVER () AS null_count, \
         CUM_SUM(CAST(NULL AS BIGINT)) OVER () AS null_sum FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&result, "v"), vec![1, 2, 3]);
    for (name, expected) in [
        ("total", vec![2_i64, 4, 6]), ("counted", vec![1, 2, 3]),
        ("partitioned", vec![2, 2, 4]), ("partition_count", vec![1, 1, 2]),
        ("minimum", vec![2; 3]), ("maximum", vec![2; 3]),
        ("column_total", vec![1, 3, 6]), ("null_count", vec![0; 3]),
    ] {
        let actual = (0..3).map(|index| {
            must_ok(must_ok(named_column(&result, name).get(index), name).try_extract::<i64>(), name)
        }).collect::<Vec<_>>();
        assert_eq!(actual, expected, "{name}");
    }
    assert_eq!(named_column(&result, "null_sum").null_count(), 3);
    for name in ["CUM_SUM", "CUM_MIN", "CUM_MAX", "CUM_COUNT"] {
        let empty = execute(&format!(
            "SELECT {name}(2) OVER () AS whole, {name}(2) OVER (PARTITION BY grp) AS partitioned \
             FROM t WHERE 1=0"
        ), &inputs);
        assert_eq!(empty.height(), 0, "{name}");
        for field in ["whole", "partitioned"] {
            assert!(matches!(named_column(&empty, field).dtype(), DataType::Int32 | DataType::Int64));
        }
    }
}

#[test]
fn constant_navigation_windows_follow_input_and_partition_positions() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [1_i64, 2, 3], "grp" => ["a", "b", "a"],
    }, "navigation inputs"));
    let result = execute(
        "SELECT v, LAG(7) OVER () AS lagged, LEAD(7) OVER () AS led, \
         LAG(ABS(-7), 1, 99) OVER (PARTITION BY grp) AS partitioned_lag, \
         LEAD(7, 1, v) OVER (PARTITION BY grp) AS partitioned_lead, \
         LAG(7, 0) OVER () AS zero_offset, \
         LEAD(7, 9223372036854775807, 99) OVER () AS huge_offset, \
         LAG(NULL, 1, 99) OVER () AS null_operand, \
         LEAD(v) OVER (PARTITION BY grp) AS column_lead FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&result, "v"), vec![1, 2, 3]);
    for (name, expected) in [
        ("lagged", vec![None, Some(7), Some(7)]),
        ("led", vec![Some(7), Some(7), None]),
        ("partitioned_lag", vec![Some(99), Some(99), Some(7)]),
        ("partitioned_lead", vec![Some(7), Some(2), Some(3)]),
        ("zero_offset", vec![Some(7); 3]),
        ("huge_offset", vec![Some(99); 3]),
        ("null_operand", vec![Some(99), None, None]),
        ("column_lead", vec![Some(3), None, None]),
    ] {
        let actual = (0..3).map(|index| {
            let value = must_ok(named_column(&result, name).get(index), name);
            if value.is_null() { None } else { Some(must_ok(value.try_extract::<i64>(), name)) }
        }).collect::<Vec<_>>();
        assert_eq!(actual, expected, "{name}");
    }
}

#[test]
fn constant_navigation_preserves_temporal_text_and_empty_output_types() {
    let inputs = single_table("t", must_ok(df!("v" => [1_i64, 2, 3]), "typed navigation inputs"));
    let result = execute(
        "SELECT LEAD('é', 2, 'end') OVER () AS text, \
         LAG(DATE '2024-01-02', 1, DATE '2024-01-01') OVER () AS day FROM t",
        &inputs,
    );
    assert_eq!(column_string_values(&result, "text"), vec!["é", "end", "end"]);
    assert_eq!(named_column(&result, "day").dtype(), &DataType::Date);
    let dates = must_ok(named_column(&result, "day").cast(&DataType::String), "date text");
    assert_eq!(must_ok(dates.str(), "dates").iter().collect::<Vec<_>>(),
        vec![Some("2024-01-01"), Some("2024-01-02"), Some("2024-01-02")]);
    let empty = execute(
        "SELECT LAG(7) OVER () AS lagged, LEAD(7) OVER () AS led FROM t WHERE 1=0",
        &inputs,
    );
    assert_eq!(empty.height(), 0);
    for name in ["lagged", "led"] {
        assert!(matches!(named_column(&empty, name).dtype(), DataType::Int32 | DataType::Int64));
    }
}

#[test]
fn constant_nth_value_uses_actual_partition_cardinality() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [1_i64, 2, 3], "grp" => ["a", "b", "a"],
    }, "nth value inputs"));
    let result = execute(
        "SELECT v, NTH_VALUE(7, 2) OVER () AS whole, \
         NTH_VALUE(ABS(-7), 2) OVER (PARTITION BY grp) AS partitioned, \
         NTH_VALUE('é', 1) OVER (PARTITION BY grp) AS text, \
         NTH_VALUE(7, 3) OVER (PARTITION BY grp) AS beyond, \
         NTH_VALUE(7, 9223372036854775807) OVER () AS huge, \
         NTH_VALUE(CAST(NULL AS BIGINT), 2) OVER () AS typed_null, \
         NTH_VALUE(NULL, 2) OVER () AS untyped_null, \
         NTH_VALUE(v, 2) OVER (PARTITION BY grp) AS column_value FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&result, "v"), vec![1, 2, 3]);
    for index in 0..3 {
        let whole = must_ok(named_column(&result, "whole").get(index), "whole");
        assert_eq!(must_ok(whole.try_extract::<i64>(), "whole value"), 7);
        let partitioned = must_ok(named_column(&result, "partitioned").get(index), "partitioned");
        let column = must_ok(named_column(&result, "column_value").get(index), "column nth");
        if index == 1 {
            assert!(partitioned.is_null());
            assert!(column.is_null());
        } else {
            assert_eq!(must_ok(partitioned.try_extract::<i64>(), "partitioned value"), 7);
            assert_eq!(must_ok(column.try_extract::<i64>(), "column value"), 3);
        }
    }
    assert_eq!(column_string_values(&result, "text"), vec!["é"; 3]);
    for name in ["beyond", "huge", "typed_null", "untyped_null"] {
        assert_eq!(named_column(&result, name).null_count(), 3, "{name}");
    }
    assert_eq!(named_column(&result, "typed_null").dtype(), &DataType::Int64);
    let dates = execute(
        "SELECT NTH_VALUE(DATE '2024-01-02', 2) OVER (PARTITION BY grp) AS chosen FROM t",
        &inputs,
    );
    assert_eq!(named_column(&dates, "chosen").dtype(), &DataType::Date);
    let text = must_ok(named_column(&dates, "chosen").cast(&DataType::String), "date text");
    assert_eq!(must_ok(text.str(), "date values").iter().collect::<Vec<_>>(),
        vec![Some("2024-01-02"), None, Some("2024-01-02")]);
    let empty = execute(
        "SELECT NTH_VALUE(7, 2) OVER () AS chosen FROM t WHERE 1 = 0",
        &inputs,
    );
    assert_eq!(empty.height(), 0);
    assert!(matches!(named_column(&empty, "chosen").dtype(), DataType::Int32 | DataType::Int64));
}

#[test]
fn constant_nth_value_validates_operands_even_without_window_groups() {
    let frame = must_ok(df!("n" => [1_i64,2,3], "g" => [1_i64,1,2]), "nth-value validation input");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for filter in [""," WHERE 1=0"] {
            for window in ["","PARTITION BY g"] {
                for index in [1,2,i64::MAX] {
                    let query = format!("SELECT NTH_VALUE(CAST(ARRAY[1] AS INTEGER),{index}) OVER ({window}) AS value FROM input{filter}");
                    assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
                }
            }
        }
    }
}

#[test]
fn constant_nth_value_keeps_row_views_null_partitions_and_aggregate_scope() {
    let frame = must_ok(df!("n" => [1_i64,2,3,4], "g" => [Some(1_i64),None,Some(1),None]), "nth-value row views");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,3)), "chunked nth-value input");
    for (input,expected) in [(frame.clone(),vec![Some("é🙂");4]),(frame.slice(1,3),vec![Some("é🙂"),None,Some("é🙂")]),(chunked,vec![Some("é🙂");4]),(frame.head(Some(0)),vec![])] {
        let inputs = single_table("input",input);
        let output = execute("SELECT NTH_VALUE(CONCAT('é','🙂'),2) OVER (PARTITION BY g) AS value FROM input",&inputs);
        assert_eq!(column_optional_string_values(&output,"value"),expected);
    }
    let inputs = single_table("input",frame);
    let output = execute("SELECT NTH_VALUE(SUM(1),2) OVER (PARTITION BY g) AS value FROM input",&inputs);
    assert_eq!(column_i64_values(&output,"value"),[2,2,2,2]);
    let output = execute("SELECT NTH_VALUE(CAST('bad' AS BIGINT),2) OVER (PARTITION BY g) AS value FROM input",&inputs);
    assert_eq!(named_column(&output,"value").dtype(),&DataType::Int64);
    assert_eq!(must_ok(named_column(&output,"value").i64(), "permissive nth-value cast").iter().collect::<Vec<_>>(),vec![None;4]);
}

#[test]
fn unsupported_aggregate_ordering_fails_before_results_are_computed() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [1_i64, 2, 3], "label" => ["a", "b", "c"],
    }, "aggregate ordering inputs"));
    for call in [
        "SUM(v ORDER BY missing)", "SUM(1 ORDER BY v)",
        "AVG(v ORDER BY v)", "MIN(v ORDER BY v)", "MAX(v ORDER BY v)",
        "MEDIAN(v ORDER BY v)", "MODE(v ORDER BY v)",
        "COUNT(* ORDER BY missing)", "COUNT_BIG(v ORDER BY v)",
        "COUNT_DISTINCT(v ORDER BY v)", "COUNT(DISTINCT v ORDER BY v)",
        "STDDEV(v ORDER BY v)", "VAR_POP(v ORDER BY v)",
        "COUNT_NULL(v ORDER BY v)", "NULL_RATE(v ORDER BY v)",
        "ANY_VALUE(v ORDER BY v)", "CORR(v, v ORDER BY v)",
        "COVAR(v, v ORDER BY v)",
        "SUM(v ORDER BY v) OVER ()", "COUNT(* ORDER BY v) OVER ()",
    ] {
        for filter in ["", " WHERE 1 = 0"] {
            let error = execute_err(&format!("SELECT {call} AS value FROM t{filter}"), &inputs);
            assert!(matches!(error, seaglass_sql::ExpressionError::FeatureNotSupported(_)), "{call}: {error:?}");
            assert!(error.to_string().contains("aggregate ORDER BY"), "{call}: {error}");
        }
    }
    let valid = execute(
        "SELECT SUM(v) AS total, STRING_AGG(label, ',' ORDER BY v DESC) AS text, \
         GROUP_CONCAT(label, '|' ORDER BY v DESC) AS grouped, \
         LIST_JOIN(ARRAY_AGG(label ORDER BY v DESC), ',') AS array_values FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&valid, "total"), vec![6]);
    assert_eq!(column_string_values(&valid, "text"), vec!["c,b,a"]);
    assert_eq!(column_string_values(&valid, "grouped"), vec!["c|b|a"]);
    assert_eq!(column_string_values(&valid, "array_values"), vec!["c,b,a"]);
}

#[test]
fn ignore_nulls_modifiers_fail_instead_of_using_default_window_semantics() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [None, Some(7_i64), None], "id" => [1_i64, 2, 3],
    }, "NULL treatment inputs"));
    // Whole-partition FIRST_VALUE/LAST_VALUE skip NULLs; growing frames and the
    // navigation helpers stay refused.
    let skipped = execute(
        "SELECT FIRST_VALUE(v) IGNORE NULLS OVER () AS f, LAST_VALUE(v) IGNORE NULLS OVER () AS l FROM t",
        &inputs,
    );
    for name in ["f", "l"] {
        assert_eq!(
            must_ok(named_column(&skipped, name).i64(), "skipped NULLs").iter().collect::<Vec<_>>(),
            vec![Some(7); 3],
            "{name}"
        );
    }
    // With a growing frame they skip NULLs seen so far: v is NULL, 7, NULL by id.
    let running = execute(
        "SELECT FIRST_VALUE(v) IGNORE NULLS OVER (ORDER BY id) AS f, \
         LAST_VALUE(v) IGNORE NULLS OVER (ORDER BY id) AS l FROM t ORDER BY id",
        &inputs,
    );
    for name in ["f", "l"] {
        assert_eq!(
            must_ok(named_column(&running, name).i64(), "running skipped NULLs").iter().collect::<Vec<_>>(),
            vec![None, Some(7), Some(7)],
            "{name}"
        );
    }
    // LAG/LEAD skip NULLs too; the default fills only rows with no such neighbor.
    let navigated = execute(
        "SELECT LAG(v, 1, -1) IGNORE NULLS OVER (ORDER BY id) AS lg, \
         LEAD(v, 1, -1) IGNORE NULLS OVER (ORDER BY id) AS ld FROM t ORDER BY id",
        &inputs,
    );
    let values = |name: &str| must_ok(named_column(&navigated, name).i64(), "navigation").iter().collect::<Vec<_>>();
    assert_eq!(values("lg"), vec![Some(-1), Some(-1), Some(7)]);
    assert_eq!(values("ld"), vec![Some(7), Some(-1), Some(-1)]);
    let nth = execute("SELECT NTH_VALUE(v, 1) IGNORE NULLS OVER (ORDER BY id) AS n FROM t ORDER BY id", &inputs);
    assert_eq!(
        must_ok(named_column(&nth, "n").i64(), "nth skipping NULLs").iter().collect::<Vec<_>>(),
        vec![None, Some(7), Some(7)]
    );
    // Sliding frames skip NULLs inside the frame: [N], [N, 7], [7, N].
    for call in [
        "FIRST_VALUE(v) IGNORE NULLS OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "NTH_VALUE(v, 1) IGNORE NULLS OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
    ] {
        let sliding = execute(&format!("SELECT {call} AS chosen FROM t ORDER BY id"), &inputs);
        assert_eq!(
            must_ok(named_column(&sliding, "chosen").i64(), "sliding").iter().collect::<Vec<_>>(),
            vec![None, Some(7), Some(7)],
            "{call}"
        );
    }
}

#[test]
fn explicit_respect_nulls_retains_default_edge_value_behavior() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [None, Some(7_i64), None], "id" => [1_i64, 2, 3],
    }, "RESPECT NULLS inputs"));
    let result = execute(
        "SELECT id, FIRST_VALUE(v) OVER () AS default_first, \
         FIRST_VALUE(v) RESPECT NULLS OVER () AS explicit_first, \
         LAST_VALUE(v) OVER () AS default_last, \
         LAST_VALUE(v) RESPECT NULLS OVER () AS explicit_last FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&result, "id"), vec![1, 2, 3]);
    for name in ["default_first", "explicit_first", "default_last", "explicit_last"] {
        assert_eq!(named_column(&result, name).null_count(), 3, "{name}");
    }
}

#[test]
fn distinct_constant_sum_widens_computed_integers_before_arithmetic() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [2147483647_i64; 3], "grp" => ["a", "b", "a"],
    }, "distinct SUM inputs"));
    for filter in ["", " WHERE 1 = 0"] {
        let result = execute(&format!(
            "SELECT SUM(DISTINCT ABS(-2147483647)) + 1 AS computed, \
             SUM(DISTINCT ABS(-2147483647)) AS total, \
             SUM(DISTINCT v) + 1 AS column_value, \
             SUM(DISTINCT 9007199254740993) AS precise, \
             SUM(DISTINCT -9223372036854775808) AS minimum, \
             SUM(DISTINCT CAST(NULL AS BIGINT)) AS null_value, \
             SUM(DISTINCT 1.25) AS floating FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1);
        if !filter.is_empty() {
            for name in ["computed", "total", "column_value", "precise", "minimum", "null_value", "floating"] {
                assert!(must_ok(named_column(&result, name).get(0), name).is_null());
            }
            continue;
        }
        for (name, expected) in [
            ("computed", 2147483648_i64), ("total", 2147483647),
            ("column_value", 2147483648), ("precise", 9007199254740993),
            ("minimum", i64::MIN),
        ] {
            assert_eq!(named_column(&result, name).dtype(), &DataType::Int64);
            assert_eq!(column_i64_values(&result, name), vec![expected], "{name}");
        }
        assert!(must_ok(named_column(&result, "null_value").get(0), "NULL SUM").is_null());
        let floating = must_ok(named_column(&result, "floating").get(0), "floating SUM");
        assert_eq!(must_ok(floating.try_extract::<f64>(), "floating value"), 1.25);
    }
    let grouped = execute(
        "SELECT grp, SUM(DISTINCT ABS(-2147483647)) + 1 AS total FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b"]);
    assert_eq!(column_i64_values(&grouped, "total"), vec![2147483648_i64; 2]);
}

const TEMPORAL_TABLE_NAME: &str = "temporal_values";
const TEMPORAL_COLUMN_NAME: &str = "raw_value";
const VALID_DATE_TEXT: &str = "2024-01-15";
const VALID_DATETIME_TEXT: &str = "2024-01-15 10:30:00";
const INVALID_DATE_TEXT: &str = "not-a-date";
const STABLE_INVALID_DATE_ERROR: &str =
    "one or more values do not match the requested Date or Datetime format";

fn temporal_tables(value: &str) -> std::collections::HashMap<String, DataFrame> {
    single_table(
        TEMPORAL_TABLE_NAME,
        must_ok(
            df!(TEMPORAL_COLUMN_NAME => [value]),
            "build temporal string dataframe",
        ),
    )
}

#[test]
fn upper_function() {
    let result = execute("SELECT UPPER(name) AS upper_name FROM employees", &tables());
    let values = column_string_values(&result, "upper_name");
    assert_eq!(values[0], "ALICE");
}

#[test]
fn lower_function() {
    let result = execute("SELECT LOWER(name) AS lower_name FROM employees", &tables());
    let values = column_string_values(&result, "lower_name");
    assert_eq!(values[0], "alice");
}

#[test]
fn length_function() {
    let result = execute("SELECT LENGTH(name) AS name_len FROM employees", &tables());
    let name_char_counts: Vec<i64> = must_ok(
        named_column(&result, "name_len").i64(),
        "view name_len as i64",
    )
    .into_no_null_iter()
    .collect();
    assert_eq!(name_char_counts[0], 5); // "Alice"
}

// --- CAST ---

#[test]
fn cast_to_float() {
    let result = execute(
        "SELECT CAST(salary AS DOUBLE) AS sal_f FROM employees",
        &tables(),
    );
    assert_eq!(named_column(&result, "sal_f").dtype(), &DataType::Float64);
}

#[test]
fn casts_are_non_strict_and_text_to_boolean_parses_spellings() {
    let tables = tables();
    // `docs/sql-capability-inventory.md`: a cast is non-strict, so text that does not parse
    // becomes NULL instead of failing the query, and a float target truncates toward zero.
    let result = execute(
        "SELECT CAST('12' AS INT) AS parsed, CAST('abc' AS INT) AS unparsed, \
         CAST(salary / 1.9 AS INT) AS truncated FROM employees LIMIT 1",
        &tables,
    );
    assert_eq!(column_i64_values(&result, "parsed"), vec![12]);
    assert_eq!(
        must_ok(named_column(&result, "unparsed").i64(), "view unparsed as i64")
            .iter()
            .collect::<Vec<_>>(),
        vec![None]
    );
    // 80_000 / 1.9 = 42_105.26…
    assert_eq!(column_i64_values(&result, "truncated"), vec![42_105]);

    let flags = execute(
        "SELECT CAST(' true ' AS BOOLEAN) AS t, CAST('yes' AS BOOLEAN) AS y, \
         CAST('NO' AS BOOLEAN) AS n, CAST('maybe' AS BOOLEAN) AS m, \
         CAST(name AS BOOLEAN) AS nm FROM employees LIMIT 1",
        &tables,
    );
    for (name, expected) in [
        ("t", "true"),
        ("y", "true"),
        ("n", "false"),
        ("m", "null"),
        ("nm", "null"),
    ] {
        assert_eq!(
            must_ok(named_column(&flags, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn correlation_and_covariance_are_aggregates() -> Result<(), String> {
    let result = execute(
        "SELECT CORR(age, age) AS corr, COVAR(age, age) AS covar FROM employees",
        &tables(),
    );
    let corr = must_ok(named_column(&result, "corr").get(0), "corr")
        .try_extract::<f64>()
        .map_err(|error| error.to_string())?;
    assert!((corr - 1.0).abs() < 1e-12, "{corr}");
    let covar = must_ok(named_column(&result, "covar").get(0), "covar")
        .try_extract::<f64>()
        .map_err(|error| error.to_string())?;
    assert!((covar - 35.3).abs() < 1e-9, "{covar}");

    let one_row = execute(
        "SELECT CORR(age, age) AS corr, COVAR(age, age) AS covar \
         FROM employees WHERE name = 'Alice'",
        &tables(),
    );
    for name in ["corr", "covar"] {
        assert!(
            must_ok(named_column(&one_row, name).get(0), name).is_null(),
            "{name} with one row must be NULL"
        );
    }

    let sparse = execute(
        "SELECT CORR(CASE WHEN name = 'Alice' THEN age END, \
         CASE WHEN name = 'Alice' THEN age END) AS corr, \
         COVAR(CASE WHEN name = 'Alice' THEN age END, \
         CASE WHEN name = 'Alice' THEN age END) AS covar FROM employees",
        &tables(),
    );
    for name in ["corr", "covar"] {
        assert!(
            must_ok(named_column(&sparse, name).get(0), name).is_null(),
            "{name} with fewer than two paired values must be NULL"
        );
    }

    let constant = execute(
        "SELECT CORR(CASE WHEN name IS NOT NULL THEN 1 END, \
         CASE WHEN name IS NOT NULL THEN 1 END) AS corr FROM employees",
        &tables(),
    );
    assert!(
        must_ok(named_column(&constant, "corr").get(0), "corr").is_null(),
        "CORR of a constant column must be NULL"
    );
    Ok(())
}

#[test]
fn constant_covariance_counts_actual_pairs_and_partitions() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(1_i64), Some(3), Some(5), None, None],
        "grp" => ["a", "b", "a", "c", "c"],
    }, "covariance inputs"));
    for (filter, both_present, mixed_present) in [
        ("", true, true), (" WHERE v = 3", false, false),
        (" WHERE 1 = 0", false, false), (" WHERE v IS NULL", true, false),
    ] {
        let result = execute(&format!(
            "SELECT COVAR(1, 2) AS both, COVAR(ABS(-1), 2) AS computed, \
             COVAR(v, 2) AS right_constant, COVAR(2, v) AS left_constant, \
             COVAR(NULL, 2) AS null_left, COVAR(1, CAST(NULL AS DOUBLE)) AS null_right, \
             COVAR(DISTINCT 1, 2) AS distinct_pair, CORR(1, 2) AS correlation FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1);
        for (name, present) in [
            ("both", both_present), ("computed", both_present),
            ("right_constant", mixed_present), ("left_constant", mixed_present),
            ("null_left", false), ("null_right", false),
            ("distinct_pair", false), ("correlation", false),
        ] {
            let value = must_ok(named_column(&result, name).get(0), name);
            if present {
                assert_eq!(must_ok(value.try_extract::<f64>(), name), 0.0, "{name}{filter}");
            } else {
                assert!(value.is_null(), "{name}{filter}");
            }
        }
    }
    let grouped = execute(
        "SELECT grp, COVAR(1, 2) AS both, COVAR(v, 2) AS mixed FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b", "c"]);
    assert_eq!(must_ok(named_column(&grouped, "both").f64(), "both").iter().collect::<Vec<_>>(),
        vec![Some(0.0), None, Some(0.0)]);
    assert_eq!(must_ok(named_column(&grouped, "mixed").f64(), "mixed").iter().collect::<Vec<_>>(),
        vec![Some(0.0), None, None]);
    let window = execute(
        "SELECT COVAR(1, 2) OVER (PARTITION BY grp) AS both, \
         COVAR(v, 2) OVER (PARTITION BY grp) AS mixed FROM t",
        &inputs,
    );
    assert_eq!(must_ok(named_column(&window, "both").f64(), "both").iter().collect::<Vec<_>>(),
        vec![Some(0.0), None, Some(0.0), Some(0.0), Some(0.0)]);
    assert_eq!(must_ok(named_column(&window, "mixed").f64(), "mixed").iter().collect::<Vec<_>>(),
        vec![Some(0.0), None, Some(0.0), None, None]);
}

#[test]
fn constant_covariance_retains_native_float_and_nonfinite_behavior() {
    let inputs = single_table("t", must_ok(df! {
        "x" => [1.0_f32; 3], "y" => [2.0_f32; 3],
    }, "float inputs"));
    let result = execute(
        "SELECT COVAR(CAST(1 AS REAL), CAST(2 AS REAL)) AS scalar, COVAR(x, y) AS columns FROM t",
        &inputs,
    );
    assert_eq!(named_column(&result, "scalar").dtype(), named_column(&result, "columns").dtype());
    assert_eq!(must_ok(named_column(&result, "scalar").f32(), "scalar").get(0), Some(0.0));
    for (text, value) in [("NaN", f64::NAN), ("inf", f64::INFINITY), ("-inf", f64::NEG_INFINITY)] {
        let inputs = single_table("t", must_ok(df! {
            "x" => [value; 3], "y" => [2.0_f64; 3],
        }, "nonfinite inputs"));
        let result = execute(&format!(
            "SELECT COVAR(CAST('{text}' AS DOUBLE), 2) AS scalar, COVAR(x, y) AS columns FROM t"
        ), &inputs);
        for name in ["scalar", "columns"] {
            let value = must_ok(named_column(&result, name).get(0), name);
            assert!(must_ok(value.try_extract::<f64>(), name).is_nan(), "{name}({text})");
        }
    }
}

#[test]
fn distinct_covariance_deduplicates_complete_pairs_before_sample_counting() {
    let inputs = single_table("t", must_ok(df! {
        "x" => [Some(1.0_f64), Some(1.0), Some(3.0), Some(4.0), Some(4.0), None, Some(9.0), None],
        "y" => [Some(2.0_f64), Some(2.0), Some(6.0), Some(8.0), Some(8.0), Some(999.0), None, None],
        "grp" => ["a", "a", "a", "b", "b", "c", "c", "c"],
    }, "duplicate covariance pairs"));
    for (filter, expected) in [
        ("", Some(14.0_f64 / 3.0)), (" WHERE grp = 'a'", Some(4.0)),
        (" WHERE grp = 'b'", None), (" WHERE grp = 'c'", None), (" WHERE 1 = 0", None),
    ] {
        let result = execute(&format!(
            "SELECT COVAR(DISTINCT x, y) AS paired, COVAR(DISTINCT ABS(x), y) AS computed, \
             COVAR(DISTINCT x, 2) AS right_constant, COVAR(DISTINCT 2, x) AS left_constant, \
             COVAR(DISTINCT x, NULL) AS null_argument FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1);
        for name in ["paired", "computed", "right_constant", "left_constant"] {
            let value = must_ok(named_column(&result, name).get(0), name);
            if let Some(expected) = expected {
                let expected = if matches!(name, "right_constant" | "left_constant") { 0.0 } else { expected };
                assert!((must_ok(value.try_extract::<f64>(), name) - expected).abs() < 1e-12,
                    "{name}{filter}");
            } else {
                assert!(value.is_null(), "{name}{filter}");
            }
        }
        assert!(must_ok(named_column(&result, "null_argument").get(0), "NULL pair").is_null());
    }
    let grouped = execute(
        "SELECT grp, COVAR(DISTINCT x, y) AS paired, COVAR(x, y) AS ordinary \
         FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b", "c"]);
    assert_eq!(must_ok(named_column(&grouped, "paired").f64(), "paired").iter().collect::<Vec<_>>(),
        vec![Some(4.0), None, None]);
    let ordinary = must_ok(named_column(&grouped, "ordinary").f64(), "ordinary");
    assert!((must_some(ordinary.get(0), "ordinary a") - 8.0 / 3.0).abs() < 1e-12);
    assert_eq!(ordinary.get(1), Some(0.0));
    assert_eq!(ordinary.get(2), None);
}

#[test]
fn distinct_covariance_keeps_pair_associations_real_types_and_nonfinite_values() {
    let inputs = single_table("t", must_ok(df! {
        "x" => [1.0_f32, 1.0, 1.0, 3.0], "y" => [2.0_f32, 2.0, 4.0, 6.0],
    }, "REAL covariance pairs"));
    let result = execute(
        "SELECT COVAR(DISTINCT x, y) AS paired, COVAR(DISTINCT x, 2) AS mixed, \
         COVAR(x, 2) AS ordinary_mixed FROM t",
        &inputs,
    );
    assert_eq!(must_ok(named_column(&result, "paired").f32(), "REAL covariance").get(0), Some(2.0));
    assert_eq!(named_column(&result, "mixed").dtype(), named_column(&result, "ordinary_mixed").dtype());
    let mixed = must_ok(named_column(&result, "mixed").get(0), "mixed");
    assert_eq!(must_ok(mixed.try_extract::<f64>(), "mixed covariance"), 0.0);
    let inputs = single_table("t", must_ok(df! {
        "x" => [f32::NAN, f32::NAN, 1.0], "y" => [2.0_f32, 2.0, 4.0],
    }, "nonfinite covariance pairs"));
    let result = execute("SELECT COVAR(DISTINCT x, y) AS paired FROM t", &inputs);
    assert!(must_some(must_ok(named_column(&result, "paired").f32(), "REAL NaN").get(0), "NaN covariance").is_nan());
}

#[test]
fn distinct_correlation_deduplicates_complete_pairs_without_reweighting() {
    let inputs = single_table("t", must_ok(df! {
        "x" => [Some(1.0_f64), Some(1.0), Some(2.0), Some(3.0), None, Some(999.0)],
        "y" => [Some(1.0_f64), Some(1.0), Some(4.0), Some(2.0), Some(999.0), None],
    }, "correlation pairs"));
    let result = execute(
        "SELECT CORR(DISTINCT x, y) AS paired, CORR(DISTINCT ABS(x), y) AS computed, \
         CORR(x, y) AS ordinary FROM t",
        &inputs,
    );
    assert_eq!(result.height(), 1);
    for name in ["paired", "computed"] {
        let value = must_ok(named_column(&result, name).get(0), name);
        assert!((must_ok(value.try_extract::<f64>(), name) - 0.5 / (7.0_f64 / 3.0).sqrt()).abs() < 1e-12);
    }
    let ordinary = must_ok(named_column(&result, "ordinary").get(0), "ordinary");
    assert!((must_ok(ordinary.try_extract::<f64>(), "ordinary") - 0.4923659639173309).abs() < 1e-12);
    let empty = execute("SELECT CORR(DISTINCT x, y) AS paired FROM t WHERE 1 = 0", &inputs);
    assert_eq!(empty.height(), 1);
    assert!(must_ok(named_column(&empty, "paired").get(0), "empty correlation").is_null());
}

#[test]
fn distinct_correlation_guards_each_group_after_pair_deduplication() {
    let inputs = single_table("t", must_ok(df! {
        "x" => [Some(1.0_f32), Some(1.0), Some(2.0), Some(3.0), Some(4.0), Some(4.0), Some(1.0), Some(1.0), None],
        "y" => [Some(1.0_f32), Some(1.0), Some(4.0), Some(2.0), Some(8.0), Some(8.0), Some(2.0), Some(3.0), Some(2.0)],
        "grp" => ["a", "a", "a", "a", "b", "b", "c", "c", "d"],
    }, "grouped correlation pairs"));
    let grouped = execute(
        "SELECT grp, CORR(DISTINCT x, y) AS paired, CORR(DISTINCT x, 2) AS mixed, \
         CORR(DISTINCT 1, 2) AS constants FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b", "c", "d"]);
    let values = must_ok(named_column(&grouped, "paired").f32(), "REAL correlation");
    assert!((must_some(values.get(0), "valid correlation") - 0.32732683).abs() < 1e-6);
    assert_eq!(values.get(1), None);
    assert_eq!(values.get(2), None);
    assert_eq!(values.get(3), None);
    for name in ["mixed", "constants"] {
        assert_eq!(named_column(&grouped, name).null_count(), 4);
    }
    let inputs = single_table("t", must_ok(df! {
        "x" => [f64::NAN, f64::NAN, 1.0], "y" => [2.0_f64, 2.0, 4.0],
    }, "nonfinite correlation pairs"));
    let result = execute("SELECT CORR(DISTINCT x, y) AS paired FROM t", &inputs);
    let value = must_ok(named_column(&result, "paired").get(0), "NaN correlation");
    assert!(must_ok(value.try_extract::<f64>(), "nonfinite correlation").is_nan());
}

#[test]
fn correlation_variance_ignores_unpaired_values_in_each_group() {
    let inputs = single_table("t", must_ok(df! {
        "x" => [Some(1.0_f64), Some(1.0), Some(9.0), Some(2.0), Some(3.0), None,
                Some(1.0), Some(2.0), Some(999.0)],
        "y" => [Some(2.0_f64), Some(3.0), None, Some(1.0), Some(1.0), Some(9.0),
                Some(2.0), Some(4.0), None],
        "grp" => ["a", "a", "a", "b", "b", "b", "c", "c", "c"],
    }, "paired variance inputs"));
    for filter in [" WHERE grp = 'a'", " WHERE grp = 'b'"] {
        let result = execute(&format!(
            "SELECT CORR(x, y) AS forward, CORR(y, x) AS reverse FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1);
        for name in ["forward", "reverse"] {
            assert!(must_ok(named_column(&result, name).get(0), name).is_null(), "{name}{filter}");
        }
    }
    let grouped = execute(
        "SELECT grp, CORR(x, y) AS correlation FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b", "c"]);
    let values = must_ok(named_column(&grouped, "correlation").f64(), "group correlation");
    assert_eq!(values.get(0), None);
    assert_eq!(values.get(1), None);
    assert!((must_some(values.get(2), "valid paired correlation") - 1.0).abs() < 1e-12);
    let window = execute(
        "SELECT CORR(x, y) OVER (PARTITION BY grp) AS forward, \
         CORR(y, x) OVER (PARTITION BY grp) AS reverse FROM t",
        &inputs,
    );
    assert_eq!(window.height(), 9);
    for name in ["forward", "reverse"] {
        let values = must_ok(named_column(&window, name).f64(), name);
        for index in 0..6 {
            assert_eq!(values.get(index), None, "{name} row {index}");
        }
        for index in 6..9 {
            assert!((must_some(values.get(index), name) - 1.0).abs() < 1e-12);
        }
    }
}

#[test]
fn count_null_and_null_rate_are_aggregates() {
    let expression = "CASE WHEN name = 'Alice' THEN NULL ELSE name END";
    let result = execute(
        &format!(
            "SELECT COUNT_NULL({expression}) AS c, NULL_RATE({expression}) AS r FROM employees"
        ),
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "c").get(0), "c").to_string(),
        "1"
    );
    assert_eq!(
        must_ok(named_column(&result, "r").get(0), "r").to_string(),
        "0.2"
    );

    let empty = execute(
        "SELECT NULL_RATE(name) AS r FROM employees WHERE 1 = 0",
        &tables(),
    );
    assert!(
        must_ok(named_column(&empty, "r").get(0), "r").is_null(),
        "NULL_RATE over no rows must be NULL, not NaN"
    );
}

#[test]
fn quartile_uses_the_inclusive_quartile_convention() {
    let result = execute(
        "SELECT QUARTILE(salary, 1) AS q1, QUARTILE(salary, 2) AS median, \
         QUARTILE(salary, 3) AS q3 FROM employees",
        &tables(),
    );
    for (name, expected) in [
        ("q1", "70000.0"),
        ("median", "80000.0"),
        ("q3", "95000.0"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn percentile_returns_the_requested_quantile() {
    let result = execute(
        "SELECT PERCENTILE(salary, 0.5) AS median, PERCENTILE(salary, 1.0) AS maximum \
         FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "median").get(0), "median").to_string(),
        "80000.0"
    );
    assert_eq!(
        must_ok(named_column(&result, "maximum").get(0), "maximum").to_string(),
        "110000.0"
    );
}

#[test]
fn quantile_parameter_columns_must_supply_exactly_one_value() {
    let frame = must_ok(df!("value" => [1.0_f64, 3.0], "parameter" => [0.5_f64, 0.75]), "quantile parameter input");
    for input in [frame.clone(), frame.head(Some(1)), frame.head(Some(0))] {
        let valid = input.height() == 1;
        let inputs = single_table("t", input);
        for function in ["PERCENTILE", "QUARTILE"] {
            let query = format!("SELECT {function}(value, parameter) AS result FROM t");
            let result = seaglass_sql::engine::statement_translator::execute(&query, &inputs);
            if valid {
                let frame = must_ok(result, &query);
                let values: Vec<_> = must_ok(named_column(&frame, "result").f64(), &query).iter().collect();
                assert_eq!(values, [Some(1.0)], "{query}");
            } else {
                assert!(matches!(result, Err(seaglass_sql::ExpressionError::EvaluationError(_))), "{query}");
            }
        }
    }
}

#[test]
fn null_quantile_list_parameters_return_errors_instead_of_panicking() {
    use polars::prelude::{IntoLazy, QuantileMethod, col, lit};
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;
    let input = must_ok(df!("value" => [1.0_f64, 3.0]), "quantile list input");
    let parameter = lit(polars::prelude::NULL).cast(DataType::List(Box::new(DataType::Float64)));
    let result = input.lazy().select([col("value").quantile(parameter, QuantileMethod::Linear)]).collect_in_memory();
    assert!(result.is_err());
}

#[test]
fn mode_returns_the_most_frequent_value() {
    let result = execute("SELECT MODE(dept) AS m FROM employees", &tables());
    assert_eq!(
        must_ok(named_column(&result, "m").get(0), "m")
            .to_string()
            .trim_matches('"'),
        "Eng"
    );

    // A tie returns one SQL row, choosing the first mode.
    let tied = execute(
        "SELECT MODE(CASE name WHEN 'Alice' THEN 1 WHEN 'Bob' THEN 2 \
         WHEN 'Carol' THEN 1 WHEN 'Dave' THEN 2 ELSE 3 END) AS m FROM employees",
        &tables(),
    );
    assert_eq!(tied.height(), 1, "MODE must return one aggregate row");
    assert_eq!(
        must_ok(named_column(&tied, "m").get(0), "m").to_string(),
        "1"
    );
}

#[test]
fn count_distinct_function_matches_the_aggregate_form() {
    let result = execute(
        "SELECT COUNT_DISTINCT(dept) AS direct, \
         COUNT(DISTINCT dept) AS aggregate_form FROM employees",
        &tables(),
    );
    for name in ["direct", "aggregate_form"] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            "2",
            "{name}"
        );
    }
}

#[test]
fn numeric_alpha_and_alphanumeric_validation_helpers() {
    let result = execute(
        "SELECT IS_NUMERIC(' 12.5 ') AS n1, IS_NUMERIC('1e3') AS n2, \
         IS_NUMERIC('abc') AS n3, IS_ALPHA('Abé') AS a1, IS_ALPHA('a1') AS a2, \
         IS_ALPHANUMERIC('a1') AS an1, IS_ALPHANUMERIC('a-1') AS an2, \
         IS_ALPHA(NULL) AS empty, IS_NUMERIC(TRUE) AS bool_num, \
         IS_NUMERIC(DATE '2024-01-15') AS date_num, IS_ALPHA(TRUE) AS bool_alpha, \
         IS_ALPHANUMERIC(1) AS num_alnum, IS_NUMERIC('NaN') AS nan, \
         IS_NUMERIC('inf') AS inf, IS_NUMERIC('1e400') AS big, \
         IS_NUMERIC(' 12 ') AS trimmed FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("n1", "true"),
        ("n2", "true"),
        ("n3", "false"),
        ("a1", "true"),
        ("a2", "false"),
        ("an1", "true"),
        ("an2", "false"),
        ("empty", "false"),
        ("bool_num", "false"),
        ("date_num", "false"),
        ("bool_alpha", "false"),
        ("num_alnum", "false"),
        ("nan", "false"),
        ("inf", "false"),
        ("big", "false"),
        ("trimmed", "true"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn numeric_validation_rejects_null_numeric_cells_and_preserves_empty_inputs() {
    let frame = must_ok(polars::df! {
        "integer" => [Some(7_i64), None, Some(0)],
        "fraction" => [Some(1.5_f64), None, Some(0.0)],
        "missing_integer" => [None::<i64>; 3],
        "missing_fraction" => [None::<f64>; 3]
    }, "nullable numeric inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let expected_rows = input.height();
        let tables = std::collections::HashMap::from([("numbers".to_string(), input)]);
        for (expression, expected) in [
            ("integer", [Some(true), Some(false), Some(true)]),
            ("fraction", [Some(true), Some(false), Some(true)]),
            ("missing_integer", [Some(false); 3]),
            ("missing_fraction", [Some(false); 3]),
            ("CAST(NULL AS BIGINT)", [Some(false); 3]),
        ] {
            let query = format!("SELECT IS_NUMERIC({expression}) AS valid FROM numbers");
            let result = execute(&query, &tables);
            let values: Vec<_> = must_ok(named_column(&result, "valid").bool(), &query).iter().collect();
            assert_eq!(values, expected[..expected_rows], "{query}");
        }
    }
}

#[test]
fn phone_validation_accepts_us_and_international_formats() {
    let result = execute(
        "SELECT IS_PHONE('(555) 123-4567') AS us, \
         IS_PHONE('+447911123456') AS intl, \
         IS_PHONE('not a phone') AS bad, IS_PHONE(NULL) AS empty \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("us", "true"), ("intl", "true"), ("bad", "false"), ("empty", "false")] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn url_and_uuid_validation_helpers_check_whole_values() {
    let result = execute(
        "SELECT IS_URL('https://example.com/a') AS url_ok, \
         IS_URL('https://a b') AS url_space, \
         IS_URL('not a url') AS url_bad, \
         IS_UUID('123e4567-e89b-12d3-a456-426614174000') AS uuid_ok, \
         IS_UUID('not-a-uuid') AS uuid_bad, IS_UUID(NULL) AS empty \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("url_ok", "true"),
        ("url_space", "false"),
        ("url_bad", "false"),
        ("uuid_ok", "true"),
        ("uuid_bad", "false"),
        ("empty", "false"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn is_email_checks_the_whole_value() {
    let result = execute(
        "SELECT IS_EMAIL('a@b.com') AS ok, IS_EMAIL('not-an-email') AS bad, \
         IS_EMAIL(NULL) AS empty FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("ok", "true"), ("bad", "false"), ("empty", "false")] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn position_returns_character_offsets() {
    let result = execute(
        "SELECT POSITION('b' IN 'abc') AS b, POSITION('z' IN 'abc') AS z, \
         POSITION('' IN 'abc') AS empty, POSITION('é' IN 'aé') AS unicode, \
         POSITION(NULL IN 'abc') AS null_substring, POSITION('b' IN NULL) AS null_text \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("b", "2"),
        ("z", "0"),
        ("empty", "1"),
        ("unicode", "2"),
        ("null_substring", "null"),
        ("null_text", "null"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn regex_predicate_aliases_preserve_nullable_rows_and_native_pattern_casts() {
    let mut frame = must_ok(df! {
        "text" => [Some("123"), Some("true 2.5 1970-01-03"), None],
        "pattern" => [Some("[0-9]+"), Some("^z$"), Some("")],
        "n" => [2_i64, 8, 4],
    }, "nullable regex predicate inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 3, &DataType::Null).into()), "Null-typed predicate source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["REGEX_MATCH", "REGEXP_MATCH", "REGEXP_LIKE", "RLIKE"] {
            let output = execute(&format!(
                "SELECT {function}(text, pattern) AS dynamic, {function}(text, n) AS numeric_pattern, \
                 {function}(text, 2.5) AS float_pattern, {function}(text, TRUE) AS boolean_pattern, \
                 {function}(text, DATE '1970-01-03') AS date_pattern, {function}(NULL, 'x') AS null_text, \
                 {function}(untyped, 'x') AS null_column, {function}(text, NULL) AS null_pattern, \
                 {function}(NULL, n) AS null_numeric_pattern FROM texts"
            ), &inputs);
            for name in ["dynamic", "numeric_pattern"] {
                assert_eq!(must_ok(named_column(&output, name).bool(), name).iter().collect::<Vec<_>>(), [Some(true), Some(false), None][..rows]);
            }
            for name in ["float_pattern", "boolean_pattern", "date_pattern"] {
                assert_eq!(must_ok(named_column(&output, name).bool(), name).iter().collect::<Vec<_>>(), [Some(false), Some(true), None][..rows]);
            }
            for name in ["null_text", "null_column", "null_pattern", "null_numeric_pattern"] {
                assert_eq!(must_ok(named_column(&output, name).bool(), name).iter().collect::<Vec<_>>(), vec![None; rows]);
            }
        }
    }
}

#[test]
fn regex_predicate_aliases_preserve_type_pattern_and_binding_errors_with_nulls() {
    let frame = must_ok(df! { "text" => [Some("abc"), None], "n" => [1_i64, 2] }, "regex predicate error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["REGEX_MATCH", "REGEXP_MATCH", "REGEXP_LIKE", "RLIKE"] {
            for arguments in ["n, NULL", "missing, NULL", "NULL, missing", "text, '['", "CAST(NULL AS STRING), '['", "NULL, '['"] {
                let query = format!("SELECT {function}({arguments}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn regex_match_checks_for_a_substring_match() {
    let result = execute(
        "SELECT REGEX_MATCH('a1b2', '[0-9]') AS hit, \
         REGEX_MATCH('abc', '[0-9]') AS miss FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("hit", "true"), ("miss", "false")] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn regex_extractors_preserve_nullable_dynamic_patterns_and_native_casts() {
    let mut frame = must_ok(df! {
        "text" => [Some("é😊é"), Some("a12b"), Some(""), None, Some("true 2.5 1970-01-03")],
        "pattern" => [Some("😊"), Some("[0-9]+"), Some(""), Some("x"), None],
        "n" => [1_i64, 2, 3, 4, 8],
    }, "nullable extraction inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 5, &DataType::Null).into()), "Null-typed extraction source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["REGEX_EXTRACT", "REGEXP_EXTRACT", "REGEXP_SUBSTR"] {
            let output = execute(&format!(
                "SELECT {function}(text, pattern) AS dynamic, {function}(text, n) AS numeric_pattern, \
                 {function}(text, 2.5) AS float_pattern, {function}(text, TRUE) AS boolean_pattern, \
                 {function}(text, DATE '1970-01-03') AS date_pattern, {function}(NULL, 'x') AS null_text, \
                 {function}(untyped, 'x') AS null_column, {function}(text, NULL) AS null_pattern FROM texts"
            ), &inputs);
            assert_eq!(column_optional_string_values(&output, "dynamic"), [Some("😊"), Some("12"), Some(""), None, None][..rows]);
            assert_eq!(column_optional_string_values(&output, "numeric_pattern"), [None, Some("2"), None, None, None][..rows]);
            for (name, value) in [("float_pattern", "2.5"), ("boolean_pattern", "true"), ("date_pattern", "1970-01-03")] {
                assert_eq!(column_optional_string_values(&output, name), [None, None, None, None, Some(value)][..rows]);
            }
            for name in ["null_text", "null_column", "null_pattern"] {
                assert_eq!(named_column(&output, name).dtype(), &DataType::String);
                assert_eq!(column_optional_string_values(&output, name), vec![None; rows]);
            }
        }
    }
}

#[test]
fn regex_extract_capture_groups_preserve_missing_group_nulls_and_row_alignment() {
    let frame = must_ok(df! { "text" => [Some("a12b"), Some("z7"), Some("!"), None] }, "capture group inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["REGEX_EXTRACT", "REGEXP_EXTRACT"] {
            let output = execute(&format!(
                "SELECT {function}(text, '([a-z])([0-9]+)', +1) AS first, \
                 {function}(text, '([a-z])([0-9]+)', 2) AS second, {function}(text, '([a-z])([0-9]+)', 3) AS missing FROM texts"
            ), &inputs);
            assert_eq!(column_optional_string_values(&output, "first"), [Some("a"), Some("z"), None, None][..rows]);
            assert_eq!(column_optional_string_values(&output, "second"), [Some("12"), Some("7"), None, None][..rows]);
            assert_eq!(column_optional_string_values(&output, "missing"), vec![None; rows]);
        }
    }
}

#[test]
fn regex_extractors_preserve_pattern_binding_and_group_errors_with_nulls() {
    let frame = must_ok(df! { "text" => [Some("abc"), None], "n" => [1_i64, 2] }, "extraction error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["REGEX_EXTRACT", "REGEXP_EXTRACT", "REGEXP_SUBSTR"] {
            for arguments in ["n, NULL", "missing, NULL", "NULL, missing", "text, '['", "CAST(NULL AS STRING), '['", "NULL, '['"] {
                let query = format!("SELECT {function}({arguments}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
            if function != "REGEXP_SUBSTR" {
                for group in ["-1", "NULL", "n", "1.5", "(1)"] {
                    let query = format!("SELECT {function}(NULL, '(x)', {group}) FROM texts");
                    assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
                }
            }
        }
    }
}

#[test]
fn regex_replacement_aliases_preserve_unicode_captures_coercions_and_nullable_sources() {
    let mut frame = must_ok(df! {
        "text" => [Some("é😊é"), Some("a12b"), Some(""), None, Some("aaa")],
        "n" => [1_i64, 2, 3, 4, 5],
    }, "regex replacement inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 5, &DataType::Null).into()), "Null-typed replacement source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["REGEX_REPLACE", "REGEXP_REPLACE"] {
            let output = execute(&format!(
                "SELECT {function}(text, 'é', 'X') AS unicode, {function}(text, '', '-') AS empty_pattern, \
                 {function}(text, '[0-9]', n) AS numeric_replacement, \
                 {function}('a12b34', '([a-z])([0-9]+)', '${{2}}${{1}}') AS captures, \
                 {function}('2a5', 2.5, 'X') AS float_pattern, {function}('true-true', TRUE, 'X') AS boolean_pattern, \
                 {function}('1970-01-03!', DATE '1970-01-03', 'X') AS date_pattern, \
                 {function}('a1', '[0-9]', TRUE) AS boolean_replacement, \
                 {function}('a1', '[0-9]', DATE '1970-01-03') AS date_replacement, \
                 {function}(NULL, 'x', 'y') AS null_text, {function}(untyped, 'x', 'y') AS null_column FROM texts"
            ), &inputs);
            assert_eq!(column_optional_string_values(&output, "unicode"), [Some("X😊X"), Some("a12b"), Some(""), None, Some("aaa")][..rows]);
            assert_eq!(column_optional_string_values(&output, "empty_pattern"), [Some("-é-😊-é-"), Some("-a-1-2-b-"), Some("-"), None, Some("-a-a-a-")][..rows]);
            assert_eq!(column_optional_string_values(&output, "numeric_replacement"), [Some("é😊é"), Some("a22b"), Some(""), None, Some("aaa")][..rows]);
            for (name, value) in [("captures", "12a34b"), ("float_pattern", "X"), ("boolean_pattern", "X-X"), ("date_pattern", "X!"), ("boolean_replacement", "atrue"), ("date_replacement", "a1970-01-03")] {
                assert_eq!(column_optional_string_values(&output, name), vec![Some(value); rows], "{function}: {name}");
            }
            for name in ["null_text", "null_column"] {
                assert_eq!(named_column(&output, name).dtype(), &DataType::String);
                assert_eq!(column_optional_string_values(&output, name), vec![None; rows]);
            }
        }
    }
}

#[test]
fn regex_replacement_aliases_preserve_value_type_and_binding_errors_with_nulls() {
    let frame = must_ok(df! { "text" => [Some("abc"), None], "pattern" => ["x", "y"], "n" => [1_i64, 2] }, "replacement error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["REGEX_REPLACE", "REGEXP_REPLACE"] {
            for arguments in ["n, NULL, NULL", "missing, NULL, NULL", "NULL, missing, 'x'", "NULL, 'x', missing", "text, '[', 'x'", "CAST(NULL AS STRING), '[', 'x'", "NULL, '[', 'x'"] {
                let query = format!("SELECT {function}({arguments}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn regex_helpers_replace_and_extract() {
    let result = execute(
        "SELECT REGEX_REPLACE('a1b2', '[0-9]', '') AS r, \
         REGEX_EXTRACT('a1b2', '[0-9]') AS e FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "r").get(0), "r")
            .to_string()
            .trim_matches('"'),
        "ab"
    );
    assert_eq!(
        must_ok(named_column(&result, "e").get(0), "e")
            .to_string()
            .trim_matches('"'),
        "1"
    );
}

#[test]
fn concat_ws_ignores_null_arguments() {
    let result = execute(
        "SELECT CONCAT_WS('-', 'a', NULL, 'b') AS s, \
         CONCAT_WS('-', NULL, NULL) AS empty, CONCAT_WS('-') AS no_values, \
         CONCAT_WS(NULL, 'a', 'b') AS null_separator \
         FROM employees LIMIT 1",
        &tables(),
    );
    for name in ["s", "empty", "no_values", "null_separator"] {
        let value = must_ok(named_column(&result, name).get(0), name)
            .to_string()
            .trim_matches('"')
            .to_string();
        let expected = match name {
            "s" => "a-b",
            "null_separator" => "null",
            _ => "",
        };
        assert_eq!(value, expected, "{name}");
    }
}

#[test]
fn date_add_and_date_diff_use_whole_days() {
    let result = execute(
        "SELECT DATE_ADD(DATE '2024-01-15', 5) AS added, \
         DATE_ADD(DATE '2024-01-15', ' 5 ') AS padded, \
         DATE_DIFF(DATE '2024-01-20', DATE '2024-01-15') AS diff FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "added").get(0), "added").to_string(),
        "2024-01-20"
    );
    assert_eq!(
        must_ok(named_column(&result, "padded").get(0), "padded").to_string(),
        "2024-01-20"
    );
    assert_eq!(
        must_ok(named_column(&result, "diff").get(0), "diff").to_string(),
        "5"
    );
}

#[test]
fn logarithm_helpers_use_their_documented_bases() {
    let result = execute(
        "SELECT LN(1) AS a, LOG(100) AS b, LOG10(1000) AS c, LOG2(8) AS d, \
         LN(' 1 ') AS e FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("a", "0.0"),
        ("b", "2.0"),
        ("c", "3.0"),
        ("d", "3.0"),
        ("e", "0.0"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn ceiling_is_an_alias_for_ceil() {
    let result = execute(
        "SELECT CEIL(1.2) AS a, CEILING(1.2) AS b, CEILING(-1.2) AS c FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("a", "2.0"), ("b", "2.0"), ("c", "-1.0")] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn null_check_functions_match_their_predicates() {
    let result = execute(
        "SELECT IS_NULL(NULL) AS a, IS_NULL(1) AS b, \
         IS_NOT_NULL(NULL) AS c, IS_NOT_NULL(1) AS d FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("a", "true"), ("b", "false"), ("c", "false"), ("d", "true")] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn today_matches_current_date_with_statement_context() {
    let result = execute_at("SELECT TODAY() AS today FROM employees", &tables());
    assert_eq!(result.height(), 5);
    assert_eq!(named_column(&result, "today").dtype(), &DataType::Date);
}

#[test]
fn conversion_helpers_cast_like_their_names() {
    let result = execute(
        "SELECT TO_INT(' 5 ') AS i, TO_FLOAT(' 1.5 ') AS f, \
         TO_STRING(3) AS s, TO_DATE('2024-01-15') AS d, \
         TO_DATETIME('2024-01-15 10:30:00') AS dt, TO_BOOLEAN('yes') AS b \
         FROM employees LIMIT 1",
        &tables(),
    );
    let value = |name: &str| {
        must_ok(named_column(&result, name).get(0), name)
            .to_string()
            .trim_matches('"')
            .to_string()
    };
    assert_eq!(value("i"), "5");
    assert_eq!(value("f"), "1.5");
    assert_eq!(value("s"), "3");
    assert_eq!(value("d"), "2024-01-15");
    assert_eq!(value("dt"), "2024-01-15 10:30:00");
    assert_eq!(value("b"), "true");
}

#[test]
fn conditional_functions_match_case_and_coalesce() {
    let result = execute(
        "SELECT IF(TRUE, 1, 2) AS i, IIF(FALSE, 1, 2) AS ii, \
         IF(NULL, 1, 2) AS n, IFNULL(NULL, 5) AS f, NVL(NULL, 7) AS v \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("i", "1"),
        ("ii", "2"),
        ("n", "2"),
        ("f", "5"),
        ("v", "7"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn nullif_returns_null_only_for_equal_values() {
    let result = execute(
        "SELECT NULLIF(1, 1) AS a, NULLIF(1, 2) AS b, \
         NULLIF(NULL, 1) AS c, NULLIF('x', 'x') AS d FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("a", "null"), ("b", "1"), ("c", "null"), ("d", "null")] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

// --- COALESCE ---

#[test]
fn cast_string_column_to_date_parses_valid_input() {
    let result = execute(
        "SELECT CAST(raw_value AS DATE) AS parsed FROM temporal_values",
        &temporal_tables(VALID_DATE_TEXT),
    );

    assert_eq!(named_column(&result, "parsed").dtype(), &DataType::Date);
    assert_eq!(
        must_ok(named_column(&result, "parsed").get(0), "read parsed date").to_string(),
        VALID_DATE_TEXT
    );
}

#[test]
fn cast_date_column_to_date_is_idempotent() {
    let parsed = execute(
        "SELECT CAST(raw_value AS DATE) AS raw_value FROM temporal_values",
        &temporal_tables(VALID_DATE_TEXT),
    );
    assert_eq!(
        named_column(&parsed, TEMPORAL_COLUMN_NAME).dtype(),
        &DataType::Date
    );

    let result = execute(
        "SELECT CAST(raw_value AS DATE) AS parsed FROM temporal_values",
        &single_table(TEMPORAL_TABLE_NAME, parsed),
    );
    assert_eq!(named_column(&result, "parsed").dtype(), &DataType::Date);
}

#[test]
fn cast_string_column_to_datetime_parses_valid_input() {
    let result = execute(
        "SELECT CAST(raw_value AS TIMESTAMP) AS parsed FROM temporal_values",
        &temporal_tables(VALID_DATETIME_TEXT),
    );

    assert!(matches!(
        named_column(&result, "parsed").dtype(),
        DataType::Datetime(_, _)
    ));
    assert!(must_ok(
        named_column(&result, "parsed").get(0),
        "read parsed datetime"
    )
    .to_string()
    .starts_with(VALID_DATETIME_TEXT));
}

#[test]
fn cast_string_column_to_date_rejects_invalid_input_with_typed_error() {
    let error = execute_err(
        "SELECT CAST(raw_value AS DATE) AS parsed FROM temporal_values",
        &temporal_tables(INVALID_DATE_TEXT),
    );

    assert!(
        matches!(
            &error,
            seaglass_sql::ExpressionError::InvalidDate(message)
                if message == STABLE_INVALID_DATE_ERROR
        ),
        "unexpected temporal error: {error:?}"
    );
    assert!(!error.to_string().contains("conversion from"));
}

#[test]
fn temporal_parse_error_survives_an_order_by_cast() {
    let error = execute_err(
        "SELECT raw_value FROM temporal_values ORDER BY CAST(raw_value AS DATE)",
        &temporal_tables(INVALID_DATE_TEXT),
    );

    assert!(
        matches!(
            &error,
            seaglass_sql::ExpressionError::InvalidDate(message)
                if message == STABLE_INVALID_DATE_ERROR
        ),
        "unexpected temporal error: {error:?}"
    );
}

#[test]
fn temporal_comparison_with_a_number_is_refused() {
    for literal in ["1", "-1", "1 + 1"] {
        let error = execute_err(
            &format!(
                "SELECT raw_value FROM temporal_values WHERE CAST(raw_value AS DATE) = {literal}"
            ),
            &temporal_tables(VALID_DATE_TEXT),
        );

        assert!(
            matches!(
                &error,
                seaglass_sql::ExpressionError::TypeMismatch(message)
                    if message.contains("cannot compare a date or datetime")
            ),
            "{literal}: unexpected temporal comparison error: {error:?}"
        );
    }
}

#[test]
fn temporal_ranges_and_lists_with_numbers_are_refused() {
    for query in [
        "SELECT raw_value FROM temporal_values WHERE CAST(raw_value AS DATE) BETWEEN 1 AND 2",
        "SELECT raw_value FROM temporal_values WHERE CAST(raw_value AS DATE) BETWEEN -1 AND 2",
        "SELECT raw_value FROM temporal_values WHERE CAST(raw_value AS DATE) BETWEEN 1 + 1 AND 2",
        "SELECT raw_value FROM temporal_values WHERE CAST(raw_value AS DATE) IN (1, 2)",
        "SELECT raw_value FROM temporal_values WHERE CAST(raw_value AS DATE) IN (-1, 2)",
    ] {
        let error = execute_err(query, &temporal_tables(VALID_DATE_TEXT));
        assert!(
            matches!(
                &error,
                seaglass_sql::ExpressionError::TypeMismatch(message)
                    if message.contains("cannot compare a date or datetime")
            ),
            "{query}: unexpected error: {error:?}"
        );
    }
}

#[test]
fn temporal_comparison_with_a_boolean_is_refused() {
    let error = execute_err(
        "SELECT raw_value FROM temporal_values WHERE CAST(raw_value AS DATE) = TRUE",
        &temporal_tables(VALID_DATE_TEXT),
    );

    assert!(
        matches!(
            &error,
            seaglass_sql::ExpressionError::TypeMismatch(message)
                if message.contains("cannot compare a date or datetime")
        ),
        "unexpected temporal boolean comparison error: {error:?}"
    );
}

#[test]
fn try_cast_cannot_bypass_explicit_temporal_comparison_policy() {
    let frame = must_ok(df!("n" => [1_i64]), "TRY_CAST comparison input");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for (temporal,literal) in [("TRY_CAST('1970-01-02' AS DATE)","1"),("DATE '1970-01-02'","TRY_CAST(1 AS BIGINT)"),("(TRY_CAST('1970-01-02' AS DATE))","(TRY_CAST('1' AS BIGINT))"),("TRY_CAST('1970-01-01 00:00:00' AS TIMESTAMP)","TRUE")] {
            for (left,right) in [(temporal,literal),(literal,temporal)] {
                for expression in [format!("{left} = {right}"),format!("{left} IS DISTINCT FROM {right}"),format!("{left} IS NOT DISTINCT FROM {right}"),format!("{left} IN ({right})"),format!("{left} BETWEEN {right} AND {right}"),format!("CASE {left} WHEN {right} THEN TRUE ELSE FALSE END")] {
                    let query = format!("SELECT {expression} AS value FROM input");
                    assert!(matches!(execute_err(&query,&inputs),seaglass_sql::ExpressionError::TypeMismatch(_)),"{query}");
                }
            }
        }
    }
}

#[test]
fn try_cast_temporal_comparisons_keep_null_conversion_and_compatible_targets() {
    let frame = must_ok(df!("text" => [Some("1970-01-02"),Some("bad"),None]), "TRY_CAST temporal values");
    for (input,expected) in [(frame.clone(),vec![Some(true),None,None]),(frame.slice(1,2),vec![None,None]),(frame.head(Some(0)),vec![])] {
        let inputs = single_table("input",input);
        let output = execute("SELECT TRY_CAST(text AS DATE) = TRY_CAST('1970-01-02' AS DATE) AS value FROM input",&inputs);
        assert_eq!(must_ok(named_column(&output,"value").bool(),"TRY_CAST comparison Boolean").iter().collect::<Vec<_>>(),expected);
    }
    let output = execute("SELECT TRY_CAST('bad' AS DATE) IS NOT DISTINCT FROM NULL AS missing, TRY_CAST('1970-01-02' AS DATE) = TIMESTAMP '1970-01-02 00:00:00' AS compatible, TRY_CAST(1 AS BIGINT) = 1.0 AS numeric FROM input",&single_table("input",frame));
    for name in ["missing","compatible","numeric"] {
        assert_eq!(must_ok(named_column(&output,name).bool(),"compatible TRY_CAST result").iter().collect::<Vec<_>>(),vec![Some(true);3],"{name}");
    }
}

#[test]
fn null_safe_comparisons_reject_explicit_temporal_literal_coercions() {
    let frame = must_ok(df!("n" => [1_i64,2]), "null-safe comparison input");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for operator in ["IS DISTINCT FROM","IS NOT DISTINCT FROM"] {
            for temporal in ["DATE '1970-01-02'","TIMESTAMP '1970-01-01 00:00:00'","CAST('1970-01-02' AS DATE)","(DATE '1970-01-02')"] {
                for literal in ["1","1.0","TRUE","(1+0)"] {
                    for (left,right) in [(temporal,literal),(literal,temporal)] {
                        let query = format!("SELECT {left} {operator} {right} AS value FROM input");
                        assert!(matches!(execute_err(&query,&inputs),seaglass_sql::ExpressionError::TypeMismatch(_)),"{query}");
                    }
                }
                // A quoted date takes the temporal side's type, as in PostgreSQL.
                for (left,right) in [(temporal,"'1970-01-02'"),("'1970-01-02'",temporal)] {
                    let query = format!("SELECT {left} {operator} {right} AS value FROM input");
                    let output = execute(&query,&inputs);
                    let same = !temporal.starts_with("TIMESTAMP");
                    let distinct = operator == "IS DISTINCT FROM";
                    assert!(must_ok(named_column(&output,"value").bool(),"null-safe quoted date").iter().all(|value| value == Some(same != distinct)),"{query}");
                }
            }
        }
    }
}

#[test]
fn null_safe_temporal_comparisons_preserve_null_states_and_compatible_values() {
    let frame = must_ok(df!("day" => [Some("1970-01-02"),None,Some("1970-01-03")]), "null-safe temporal rows");
    for (input,start,rows) in [(frame.clone(),0,3),(frame.slice(1,2),1,2),(frame.head(Some(0)),0,0)] {
        let inputs = single_table("input",input);
        for (right,distinct) in [("DATE '1970-01-02'",[false,true,true]),("NULL",[true,false,true]),("CAST(NULL AS DATE)",[true,false,true]),("TIMESTAMP '1970-01-02 00:00:00'",[false,true,true])] {
            for operator in ["IS DISTINCT FROM","IS NOT DISTINCT FROM"] {
                let query = format!("SELECT CAST(day AS DATE) {operator} {right} AS value FROM input");
                let output = execute(&query,&inputs);
                let expected = distinct.map(|value| Some(if operator == "IS NOT DISTINCT FROM" {!value} else {value}));
                assert_eq!(must_ok(named_column(&output,"value").bool(),"null-safe temporal Boolean").iter().collect::<Vec<_>>(),expected[start..start+rows],"{query}");
            }
        }
    }
}

#[test]
fn simple_case_refuses_temporal_literal_coercions_in_every_candidate() {
    let frame = must_ok(df!("n" => [1_i64,2]), "simple CASE comparison input");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for temporal in ["DATE '1970-01-02'","TIMESTAMP '1970-01-01 00:00:00'","CAST('1970-01-02' AS DATE)","(DATE '1970-01-02')"] {
            for literal in ["1","1.0","TRUE","(1+0)"] {
                for (selector,candidate) in [(temporal,literal),(literal,temporal)] {
                    let query = format!("SELECT CASE {selector} WHEN {candidate} THEN 1 ELSE 0 END AS value FROM input");
                    assert!(matches!(execute_err(&query,&inputs),seaglass_sql::ExpressionError::TypeMismatch(_)),"{query}");
                }
            }
        }
        let query = "SELECT CASE DATE '1970-01-02' WHEN DATE '1970-01-02' THEN 1 WHEN 1 THEN 2 ELSE 0 END FROM input";
        assert!(matches!(execute_err(query,&inputs),seaglass_sql::ExpressionError::TypeMismatch(_)));
    }
}

#[test]
fn simple_case_preserves_typed_temporal_and_null_candidates_and_numeric_promotion() {
    let frame = must_ok(df!("day" => [Some("1970-01-02"),None,Some("1970-01-03")], "n" => [1_i64,2,3]), "valid simple CASE inputs");
    for (input,expected) in [(frame.clone(),vec![Some("hit"),Some("other"),Some("other")]),(frame.slice(1,2),vec![Some("other"),Some("other")]),(frame.head(Some(0)),vec![])] {
        let inputs = single_table("input",input);
        let output = execute("SELECT CASE CAST(day AS DATE) WHEN NULL THEN 'null' WHEN CAST('1970-01-02' AS DATE) THEN 'hit' ELSE 'other' END AS value FROM input",&inputs);
        assert_eq!(column_optional_string_values(&output,"value"),expected);
    }
    let inputs = single_table("input",frame);
    let output = execute("SELECT CASE n WHEN 1.0 THEN 'one' WHEN NULL THEN 'null' ELSE 'other' END AS numeric, CASE NULL WHEN DATE '1970-01-02' THEN 'hit' ELSE 'other' END AS missing, CASE TIMESTAMP '1970-01-02 00:00:00' WHEN DATE '1970-01-02' THEN 'hit' ELSE 'other' END AS temporal FROM input",&inputs);
    assert_eq!(column_optional_string_values(&output,"numeric"),[Some("one"),Some("other"),Some("other")]);
    assert_eq!(column_optional_string_values(&output,"missing"),[Some("other");3]);
    assert_eq!(column_optional_string_values(&output,"temporal"),[Some("hit");3]);
}

#[test]
fn temporal_comparison_with_a_string_literal_reads_it_as_a_date() {
    // As in PostgreSQL, a quoted literal takes the date operand's type.
    let output = execute(
        "SELECT raw_value FROM temporal_values WHERE CAST(raw_value AS DATE) >= '2024-01-01'",
        &temporal_tables(VALID_DATE_TEXT),
    );
    assert!(output.height() > 0);
    // Text that is not a date fails the query and names itself.
    let error = execute_err(
        "SELECT raw_value FROM temporal_values WHERE CAST(raw_value AS DATE) = 'soon'",
        &temporal_tables(VALID_DATE_TEXT),
    );
    assert!(error.to_string().contains("'soon' is not a valid date"), "{error:?}");
}

#[test]
fn math_functions_turn_unparseable_text_into_null() {
    let result = execute(
        "SELECT FLOOR('not-a-number') AS f, SQRT('not-a-number') AS s, \
         POWER('2', 'not-a-number') AS p FROM employees LIMIT 1",
        &tables(),
    );
    for name in ["f", "s", "p"] {
        assert_eq!(named_column(&result, name).null_count(), 1, "{name}");
    }
}

#[test]
fn numeric_casts_to_temporal_values_are_refused() {
    let error = execute_err(
        "SELECT CAST(19737 AS DATE) AS d FROM employees LIMIT 1",
        &tables(),
    );
    assert!(
        matches!(error, seaglass_sql::ExpressionError::InvalidDate(_)),
        "unexpected numeric-to-date error: {error:?}"
    );
}

#[test]
fn is_datetime_accepts_typed_and_fractional_values() {
    let result = execute(
        "SELECT IS_DATETIME(CAST('2024-01-15 10:30:00' AS TIMESTAMP)) AS typed, \
         IS_DATETIME('2024-01-15 10:30:00.123') AS fractional, \
         IS_DATETIME('not-a-datetime') AS invalid, \
         IS_DATE(CAST('2024-01-15' AS DATE)) AS typed_date, \
         IS_DATE('2024-01-15') AS text_date, \
         IS_DATETIME(CAST('2024-01-15' AS DATE)) AS date_as_datetime \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("typed", true),
        ("fractional", true),
        ("invalid", false),
        ("typed_date", true),
        ("text_date", true),
        ("date_as_datetime", false),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), "read boolean").to_string(),
            expected.to_string(),
            "{name}"
        );
    }
}

#[test]
fn coalesce_promotes_temporal_arguments() {
    let result = execute(
        "SELECT COALESCE(DATE '2024-01-15', TIMESTAMP '2024-01-15 10:30:00') AS dt, \
         COALESCE(DATE '2024-01-15', DATE '2024-02-01') AS d \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert!(matches!(
        named_column(&result, "dt").dtype(),
        DataType::Datetime(_, _)
    ));
    assert_eq!(named_column(&result, "d").dtype(), &DataType::Date);
}

#[test]
fn coalesce_promotes_numeric_and_boolean_arguments() {
    let result = execute(
        "SELECT COALESCE(1, 2.5) AS f, COALESCE(TRUE, 2) AS b, \
         COALESCE(0, 2.5) AS z FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("f", 1.0_f64), ("z", 0.0_f64)] {
        let values: Vec<f64> = must_ok(named_column(&result, name).f64(), "view as f64")
            .into_no_null_iter()
            .collect();
        assert_eq!(values, vec![expected], "{name}");
    }
    let b: Vec<i32> = must_ok(named_column(&result, "b").i32(), "view b as i32")
        .into_no_null_iter()
        .collect();
    assert_eq!(b, vec![1]);
}

#[test]
fn case_with_a_literal_condition_keeps_the_selected_date_type() {
    let result = execute(
        "SELECT CASE WHEN TRUE THEN DATE '2024-01-15' ELSE 1 END AS x \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(named_column(&result, "x").dtype(), &DataType::Date);
    assert_eq!(
        must_ok(named_column(&result, "x").get(0), "read date").to_string(),
        "2024-01-15"
    );
}

#[test]
fn case_unifies_dynamic_string_branches() {
    let result = execute(
        "SELECT CASE WHEN salary > 0 THEN 1 ELSE 'a' END AS x \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "x"), vec!["1"]);
}

#[test]
fn case_unifies_mixed_branches_to_string() {
    let result = execute(
        "SELECT CASE WHEN TRUE THEN 1 ELSE 'a' END AS x FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "x"), vec!["1"]);
}

#[test]
fn coalesce_promotes_temporal_numeric_arguments() {
    let result = execute(
        "SELECT COALESCE(DATE '2024-01-15', 1.5) AS df, \
         COALESCE(TIMESTAMP '2024-01-15 10:30:00', 1) AS dti \
         FROM employees LIMIT 1",
        &tables(),
    );
    let df: Vec<f64> = must_ok(named_column(&result, "df").f64(), "view df as f64")
        .into_no_null_iter()
        .collect();
    let dti: Vec<i64> = must_ok(named_column(&result, "dti").i64(), "view dti as i64")
        .into_no_null_iter()
        .collect();
    assert_eq!(df, vec![19_737.0]);
    assert_eq!(dti, vec![1_705_314_600_000_000]);
}

#[test]
fn case_refuses_cross_family_branches_without_a_match() {
    let error = execute_err(
        "SELECT CASE WHEN FALSE THEN DATE '2024-01-15' WHEN FALSE THEN TRUE END AS x \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert!(
        error.to_string().contains("supertype"),
        "{error}"
    );
}

#[test]
fn case_promotes_temporal_numeric_branches() {
    let result = execute(
        "SELECT CASE WHEN salary > 0 THEN DATE '2024-01-15' ELSE 1 END AS x \
         FROM employees LIMIT 1",
        &tables(),
    );
    let values: Vec<i32> = must_ok(named_column(&result, "x").i32(), "view x as i32")
        .into_no_null_iter()
        .collect();
    assert_eq!(values, vec![19_737]);
}

#[test]
fn coalesce_refuses_boolean_date_cross_family() {
    let error = execute_err(
        "SELECT COALESCE(TRUE, DATE '2024-01-15') AS x FROM employees LIMIT 1",
        &tables(),
    );
    assert!(
        error.to_string().contains("supertype"),
        "{error}"
    );
}

#[test]
fn coalesce_unifies_mixed_types_to_string() {
    let result = execute(
        "SELECT COALESCE(1, 'a') AS x, COALESCE(NULL, 1, 'a') AS y, \
         COALESCE(DATE '2024-01-15', 'a') AS d, COALESCE(TRUE, 'a') AS b \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("x", "1"), ("y", "1"), ("d", "2024-01-15"), ("b", "true")] {
        assert_eq!(column_string_values(&result, name), vec![expected], "{name}");
    }
}

#[test]
fn math_functions_accept_boolean_arguments() {
    let result = execute(
        "SELECT FLOOR(TRUE) AS f, SQRT(TRUE) AS s, POWER(TRUE, 2) AS p \
         FROM employees LIMIT 1",
        &tables(),
    );
    for name in ["f", "s", "p"] {
        let values: Vec<f64> = must_ok(named_column(&result, name).f64(), "view as f64")
            .into_no_null_iter()
            .collect();
        assert_eq!(values, vec![1.0], "{name}");
    }
}

#[test]
fn temporal_casts_to_boolean_are_refused() {
    for cast in [
        "CAST(DATE '2024-01-15' AS BOOLEAN)",
        "CAST(TIMESTAMP '2024-01-15 10:30:00' AS BOOLEAN)",
    ] {
        let error = execute_err(
            &format!("SELECT {cast} AS x FROM employees LIMIT 1"),
            &tables(),
        );
        assert!(
            error.to_string().contains("to Boolean not supported"),
            "{cast}: {error}"
        );
    }
}

#[test]
fn casts_numbers_to_boolean_like_the_engine() {
    let result = execute(
        "SELECT CAST(1 AS BOOLEAN) AS a, CAST(0 AS BOOLEAN) AS b, \
         CAST(TRUE AS BOOLEAN) AS c, CAST(1.5 AS BOOLEAN) AS d \
         FROM employees LIMIT 1",
        &tables(),
    );
    for name in ["a", "c", "d"] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), "read boolean").to_string(),
            "true",
            "{name}"
        );
    }
    assert_eq!(
        must_ok(named_column(&result, "b").get(0), "read boolean").to_string(),
        "false"
    );
}

#[test]
fn float_and_double_casts_use_their_own_precision() {
    let value = 1_705_314_600_000_000_i64;
    let result = execute(
        &format!("SELECT CAST({value} AS FLOAT) AS f, CAST({value} AS DOUBLE) AS d FROM employees LIMIT 1"),
        &tables(),
    );
    let f: Vec<f64> = must_ok(
        named_column(&result, "f").cast(&DataType::Float64),
        "widen f",
    )
    .f64()
    .map(|column| column.into_no_null_iter().collect())
    .expect("view f");
    let d: Vec<f64> = must_ok(named_column(&result, "d").f64(), "view d as f64")
        .into_no_null_iter()
        .collect();
    assert_eq!(f, vec![f64::from(value as f32)]);
    assert_eq!(d, vec![value as f64]);
}

#[test]
fn casts_temporal_values_to_integers() {
    let result = execute(
        "SELECT CAST(CAST('2024-01-15' AS DATE) AS INT) AS d, \
         CAST(CAST('2024-01-15 10:30:00' AS TIMESTAMP) AS INT) AS dt, \
         CAST(CAST('2024-01-15' AS DATE) AS FLOAT) AS df, \
         CAST(CAST('2024-01-15 10:30:00' AS TIMESTAMP) AS FLOAT) AS dtf \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("d", 19_737_i64),
        ("dt", 1_705_314_600_000_000_i64),
    ] {
        let values: Vec<i64> = must_ok(named_column(&result, name).i64(), "view as i64")
            .into_no_null_iter()
            .collect();
        assert_eq!(values, vec![expected], "{name}");
    }
    for (name, expected) in [
        ("df", 19_737.0_f64),
        ("dtf", f64::from(1_705_314_600_000_000_i64 as f32)),
    ] {
        let column = must_ok(
            named_column(&result, name).cast(&DataType::Float64),
            "widen float cast",
        );
        let values: Vec<f64> = must_ok(column.f64(), "view as f64")
            .into_no_null_iter()
            .collect();
        assert_eq!(values, vec![expected], "{name}");
    }
}

#[test]
fn math_functions_accept_numeric_text() {
    let result = execute(
        "SELECT SQRT('9') AS s, POWER('2', '3') AS p, FLOOR('4.7') AS f, \
         CEIL('4.2') AS c, SQRT(' 9 ') AS ws, POWER(' 2 ', ' 3 ') AS wp, \
         FLOOR(' 4.7 ') AS wf, CEIL(' 4.2 ') AS wc FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("s", 3.0),
        ("p", 8.0),
        ("f", 4.0),
        ("c", 4.2f64.ceil()),
        ("ws", 3.0),
        ("wp", 8.0),
        ("wf", 4.0),
        ("wc", 5.0),
    ] {
        let values: Vec<f64> = must_ok(named_column(&result, name).f64(), "view as f64")
            .into_no_null_iter()
            .collect();
        assert_eq!(values, vec![expected], "{name}");
    }
}

#[test]
fn temporal_parse_error_survives_a_having_cast() {
    let error = execute_err(
        "SELECT COUNT(*) AS n FROM temporal_values GROUP BY raw_value \
         HAVING CAST(MAX(raw_value) AS DATE) IS NOT NULL",
        &temporal_tables(INVALID_DATE_TEXT),
    );

    assert!(
        matches!(
            &error,
            seaglass_sql::ExpressionError::InvalidDate(message)
                if message == STABLE_INVALID_DATE_ERROR
        ),
        "unexpected temporal error: {error:?}"
    );
}

#[test]
fn temporal_parse_error_survives_a_group_by_cast() {
    let error = execute_err(
        "SELECT COUNT(*) AS n FROM temporal_values GROUP BY CAST(raw_value AS DATE)",
        &temporal_tables(INVALID_DATE_TEXT),
    );

    assert!(
        matches!(
            &error,
            seaglass_sql::ExpressionError::InvalidDate(message)
                if message == STABLE_INVALID_DATE_ERROR
        ),
        "unexpected temporal error: {error:?}"
    );
}

#[test]
fn temporal_parse_error_survives_a_function_argument() {
    let error = execute_err(
        "SELECT COALESCE(CAST(raw_value AS DATE), CAST('2024-01-01' AS DATE)) AS parsed \
         FROM temporal_values",
        &temporal_tables(INVALID_DATE_TEXT),
    );

    assert!(
        matches!(
            &error,
            seaglass_sql::ExpressionError::InvalidDate(message)
                if message == STABLE_INVALID_DATE_ERROR
        ),
        "unexpected temporal error: {error:?}"
    );
}

#[test]
fn coalesce_returns_first_non_null() {
    let mut tables = tables();
    let df = must_ok(
        df! {
            "a" => &[Option::<&str>::None, Some("x"), None],
            "b" => &[Some("fallback"), None, Some("y")],
        },
        "build COALESCE dataframe",
    );
    tables.insert("t".to_string(), df);

    let result = execute("SELECT COALESCE(a, b) AS result FROM t", &tables);
    let values = column_optional_string_values(&result, "result");
    assert_eq!(values[0], Some("fallback"));
    assert_eq!(values[1], Some("x"));
    assert_eq!(values[2], Some("y"));
}

// --- UNION ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn union_all() {
    let mut tables = tables();
    debug_assert!(tables.contains_key("employees"));
    debug_assert_eq!(tables.len(), 1);

    tables.insert(
        "contractors".to_string(),
        must_ok(
            df! {
                "name" => &["Frank", "Grace"],
                "dept" => &["Eng", "Sales"],
                "salary" => &[90000i64, 75000],
                "age" => &[33i64, 29],
            },
            "build contractors dataframe",
        ),
    );

    let result = execute(
        "SELECT name FROM employees UNION ALL SELECT name FROM contractors",
        &tables,
    );
    assert_eq!(result.height(), 7); // 5 + 2
}

#[test]
fn set_operations_pair_columns_by_position() {
    let tables = tables();
    let names = |frame: &DataFrame| -> Vec<String> {
        frame
            .get_column_names()
            .iter()
            .map(|name| name.to_string())
            .collect()
    };

    // SQL pairs set-operation columns by position and names the result after the left
    // branch; matching by name made every one of these fail.
    let union = execute(
        "SELECT name FROM employees WHERE dept = 'Sales' \
         UNION ALL SELECT dept FROM employees WHERE dept = 'Eng'",
        &tables,
    );
    assert_eq!(names(&union), vec!["name".to_string()]);
    assert_eq!(union.height(), 5);
    assert_eq!(column_string_values(&union, "name")[0], "Carol");

    let distinct = execute(
        "SELECT dept FROM employees UNION SELECT name FROM employees",
        &tables,
    );
    assert_eq!(names(&distinct), vec!["dept".to_string()]);
    assert_eq!(distinct.height(), 7); // Eng, Sales, Alice, Bob, Carol, Dave, Eve

    let intersect = execute(
        "SELECT name FROM employees WHERE dept = 'Sales' \
         INTERSECT SELECT dept FROM employees",
        &tables,
    );
    assert_eq!(names(&intersect), vec!["name".to_string()]);
    assert_eq!(intersect.height(), 0);

    let except = execute(
        "SELECT name FROM employees WHERE dept = 'Sales' \
         EXCEPT SELECT dept FROM employees",
        &tables,
    );
    assert_eq!(names(&except), vec!["name".to_string()]);
    assert_eq!(except.height(), 2); // Carol, Dave

    // Renaming the right branch may reorder names freely, including a swap.
    let swapped = execute(
        "SELECT name, dept FROM employees UNION ALL SELECT dept, name FROM employees",
        &tables,
    );
    assert_eq!(
        names(&swapped),
        vec!["name".to_string(), "dept".to_string()]
    );
    assert_eq!(swapped.height(), 10);
    assert_eq!(column_string_values(&swapped, "name")[5], "Eng");

    let error = must_err(
        seaglass_sql::engine::statement_translator::execute(
            "SELECT name, dept FROM employees UNION ALL SELECT name FROM employees",
            &tables,
        ),
        "a set operation needs both branches to have the same degree",
    )
    .to_string();
    assert!(
        error.contains("UNION branches must have the same number of columns (left 2, right 1)"),
        "{error}"
    );
}

#[test]
fn intersect_and_except_are_set_operations() {
    let tables = tables();
    // `employees` holds Eng three times and Sales twice; a set operation returns each value
    // once. Joining the raw branches returned Eng nine times.
    let intersect = execute(
        "SELECT dept FROM employees INTERSECT SELECT dept FROM employees",
        &tables,
    );
    assert_eq!(intersect.height(), 2);
    let mut values = column_string_values(&intersect, "dept");
    values.sort();
    assert_eq!(values, vec!["Eng".to_string(), "Sales".to_string()]);

    let except = execute(
        "SELECT dept FROM employees EXCEPT SELECT name FROM employees",
        &tables,
    );
    assert_eq!(except.height(), 2);
    let mut values = column_string_values(&except, "dept");
    values.sort();
    assert_eq!(values, vec!["Eng".to_string(), "Sales".to_string()]);

    let empty = execute(
        "SELECT dept FROM employees EXCEPT SELECT dept FROM employees",
        &tables,
    );
    assert_eq!(empty.height(), 0);

    let explicit = execute(
        "SELECT dept FROM employees EXCEPT DISTINCT SELECT name FROM employees",
        &tables,
    );
    assert_eq!(explicit.height(), 2);
}

#[test]
fn set_operations_promote_numeric_branches() {
    let tables = tables();
    // SQL coerces both branches to a common type; an Int64 branch beside a Float64 one
    // failed with "type Float64 is incompatible with expected type Int64" before.
    let union = execute(
        "SELECT salary FROM employees \
         UNION ALL SELECT CAST(salary AS DOUBLE) AS salary FROM employees",
        &tables,
    );
    assert_eq!(union.height(), 10);
    assert_eq!(named_column(&union, "salary").dtype(), &DataType::Float64);

    let reverse = execute(
        "SELECT CAST(salary AS DOUBLE) AS salary FROM employees \
         UNION ALL SELECT salary FROM employees",
        &tables,
    );
    assert_eq!(reverse.height(), 10);
    assert_eq!(named_column(&reverse, "salary").dtype(), &DataType::Float64);

    let intersect = execute(
        "SELECT salary FROM employees \
         INTERSECT SELECT CAST(salary AS DOUBLE) AS salary FROM employees",
        &tables,
    );
    assert_eq!(intersect.height(), 5);
    assert_eq!(named_column(&intersect, "salary").dtype(), &DataType::Float64);

    let except = execute(
        "SELECT salary FROM employees \
         EXCEPT SELECT CAST(salary AS DOUBLE) AS salary FROM employees",
        &tables,
    );
    assert_eq!(except.height(), 0);

    // Types with no common form keep the operator's mismatch error.
    let error = must_err(
        seaglass_sql::engine::statement_translator::execute(
            "SELECT name FROM employees UNION ALL SELECT salary AS name FROM employees",
            &tables,
        ),
        "a string branch beside an integer branch cannot be coerced",
    )
    .to_string();
    assert!(error.contains("UNION failed"), "{error}");
}

// --- CTE (WITH) ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn with_clause() {
    let result = execute(
        "WITH eng AS (SELECT name, salary FROM employees WHERE dept = 'Eng') \
         SELECT name FROM eng WHERE salary > 90000",
        &tables(),
    );
    assert_eq!(result.height(), 2); // Bob, Eve
}

// --- Error cases ---

#[test]
fn empty_statement_boundary_error() {
    let error = execute_err("   ", &tables());
    assert!(matches!(
        error,
        seaglass_sql::ExpressionError::BoundaryViolation(_)
    ));
}

#[test]
fn oversized_statement_boundary_error() {
    let oversized_sql_bytes = "x".repeat(OVERSIZED_STATEMENT_LEN_BYTES);
    let error = execute_err(&oversized_sql_bytes, &tables());
    assert!(matches!(
        error,
        seaglass_sql::ExpressionError::BoundaryViolation(_)
    ));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn multi_statement_boundary_error() {
    let error = execute_err("SELECT * FROM employees; SELECT 1", &tables());
    assert!(matches!(
        error,
        seaglass_sql::ExpressionError::BoundaryViolation(_)
    ));
}

#[test]
fn numeric_casts_accept_surrounding_whitespace() {
    let result = execute(
        "SELECT CAST(' 5 ' AS INT) AS i, CAST(' 1.5 ' AS DOUBLE) AS f \
         FROM employees LIMIT 1",
        &tables(),
    );
    let i: Vec<i64> = must_ok(named_column(&result, "i").i64(), "view i as i64")
        .into_no_null_iter()
        .collect();
    let f: Vec<f64> = must_ok(named_column(&result, "f").f64(), "view f as f64")
        .into_no_null_iter()
        .collect();
    assert_eq!(i, vec![5]);
    assert_eq!(f, vec![1.5]);
}

#[test]
fn text_column_casts_trim_surrounding_whitespace() {
    let number = execute(
        "SELECT CAST(raw_value AS INT) AS parsed FROM temporal_values",
        &temporal_tables(" 5 "),
    );
    let values: Vec<i64> = must_ok(named_column(&number, "parsed").i64(), "view parsed as i64")
        .into_no_null_iter()
        .collect();
    assert_eq!(values, vec![5]);

    let date = execute(
        "SELECT CAST(raw_value AS DATE) AS parsed FROM temporal_values",
        &temporal_tables(" 2024-01-15 "),
    );
    assert_eq!(named_column(&date, "parsed").dtype(), &DataType::Date);
}


#[test]
fn unknown_tests_match_null_predicates() {
    let result = execute(
        "SELECT NULL IS UNKNOWN AS a, TRUE IS UNKNOWN AS b, FALSE IS UNKNOWN AS c, \
         NULL IS NOT UNKNOWN AS d, TRUE IS NOT UNKNOWN AS e FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("a", "true"),
        ("b", "false"),
        ("c", "false"),
        ("d", "false"),
        ("e", "true"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn distinct_from_is_null_safe() {
    let result = execute(
        "SELECT NULL IS DISTINCT FROM NULL AS a, NULL IS DISTINCT FROM 1 AS b, \
         1 IS DISTINCT FROM 1 AS c, 1 IS DISTINCT FROM 2 AS d, \
         NULL IS NOT DISTINCT FROM NULL AS e, NULL IS NOT DISTINCT FROM 1 AS f \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("a", "false"),
        ("b", "true"),
        ("c", "false"),
        ("d", "true"),
        ("e", "true"),
        ("f", "false"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn boolean_tests_treat_null_as_false() {
    let result = execute(
        "SELECT NULL IS TRUE AS a, NULL IS FALSE AS b, \
         NULL IS NOT TRUE AS c, NULL IS NOT FALSE AS d, \
         TRUE IS TRUE AS e, FALSE IS FALSE AS f FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("a", "false"),
        ("b", "false"),
        ("c", "true"),
        ("d", "true"),
        ("e", "true"),
        ("f", "true"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).to_string(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn not_null_is_null_not_false() {
    let result = execute(
        "SELECT NOT NULL AS n, NOT TRUE AS t, NOT FALSE AS f FROM employees LIMIT 1",
        &tables(),
    );
    let n = must_ok(named_column(&result, "n").get(0), "read n");
    assert!(n.is_null(), "NOT NULL must stay null");
    assert_eq!(
        must_ok(named_column(&result, "t").get(0), "read t").to_string(),
        "false"
    );
    assert_eq!(
        must_ok(named_column(&result, "f").get(0), "read f").to_string(),
        "true"
    );
}

#[test]
fn typed_timestamp_literals_accept_fractional_seconds() {
    let result = execute(
        "SELECT TIMESTAMP '2024-01-15 10:30:00.123' AS t FROM employees LIMIT 1",
        &tables(),
    );
    let value = must_ok(named_column(&result, "t").get(0), "read timestamp");
    assert_eq!(value.to_string(), "2024-01-15 10:30:00.123");
}

#[test]
fn typed_timestamp_literals_accept_date_only_and_t_separator() {
    let result = execute(
        "SELECT TIMESTAMP '2024-01-15' AS date_only, \
         TIMESTAMP '2024-01-15T10:30:00' AS separated, \
         IS_DATETIME(TIMESTAMP '2024-01-15 10:30:00.123') AS recognized \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "date_only").get(0), "read date_only").to_string(),
        "2024-01-15 00:00:00"
    );
    assert_eq!(
        must_ok(named_column(&result, "separated").get(0), "read separated").to_string(),
        "2024-01-15 10:30:00"
    );
    assert_eq!(
        must_ok(named_column(&result, "recognized").get(0), "read recognized").to_string(),
        "true"
    );
}

#[test]
fn evaluated_zero_divisors_fail_without_rejecting_nulls() {
    let inputs = single_table(
        "divisors",
        must_ok(df! { "divisor" => [2_i64, 0], "float_divisor" => [2.0_f64, -0.0] }, "zero divisors"),
    );
    for (sql, message) in [
        ("SELECT 7 / (2 - 2) FROM divisors LIMIT 1", "Division by zero"),
        ("SELECT 7 % divisor FROM divisors", "Modulo by zero"),
        ("SELECT MOD(7, float_divisor) FROM divisors", "Modulo by zero"),
    ] {
        let error = execute_err(sql, &inputs);
        assert!(error.to_string().contains(message), "{error}");
    }
    let safe = single_table(
        "divisors",
        must_ok(df! { "divisor" => [Some(2_i64), None], "float_divisor" => [Some(2.0_f64), None] }, "nullable divisors"),
    );
    let result = execute(
        "SELECT 7 / divisor AS quotient, 7 % divisor AS remainder, MOD(7, float_divisor) AS mod_value FROM divisors",
        &safe,
    );
    for (name, expected) in [("quotient", 3.0_f64), ("remainder", 1.0), ("mod_value", 1.0)] {
        let value = must_ok(named_column(&result, name).get(0), "valid arithmetic");
        assert_eq!(must_ok(value.try_extract::<f64>(), "numeric arithmetic"), expected);
        assert_eq!(must_ok(named_column(&result, name).get(1), "null arithmetic"), AnyValue::Null);
    }
    let unsigned = single_table("unsigned_values", must_ok(
        df! { "value" => [(1_u64 << 63) + 2] }, "unsigned dividend",
    ));
    let exact = execute("SELECT value / 2 AS quotient, MOD(value, 3) AS remainder FROM unsigned_values", &unsigned);
    assert_eq!(must_ok(named_column(&exact, "quotient").get(0), "exact quotient"), AnyValue::UInt64((1_u64 << 62) + 1));
    assert_eq!(must_ok(named_column(&exact, "remainder").get(0), "exact remainder"), AnyValue::UInt64(1));
}

#[test]
fn cast_divisors_validate_the_converted_value_instead_of_the_source_literal() {
    let frame = must_ok(df!("n" => [7_i64,9]), "cast divisor operands");
    for input in [frame.clone(),frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for divisor in ["CAST(CAST(0 AS VARCHAR(0)) AS BIGINT)","CAST(CAST(-0.0 AS CHAR(0)) AS BIGINT)","TRY_CAST(CAST(0 AS VARCHAR(0)) AS BIGINT)","-CAST(CAST(0 AS VARCHAR(0)) AS BIGINT)"] {
            for operator in ["/","%"] {
                let query = format!("SELECT n {operator} {divisor} AS value FROM input");
                let output = execute(&query,&inputs);
                assert_eq!(named_column(&output,"value").dtype(),&DataType::Int64,"{query}");
                assert_eq!(must_ok(named_column(&output,"value").i64(), "nullable cast divisor result").iter().collect::<Vec<_>>(),vec![None;rows],"{query}");
            }
        }
    }
    let inputs = single_table("input",frame);
    for divisor in ["CAST(0 AS BIGINT)","CAST(CAST(0 AS VARCHAR(1)) AS BIGINT)","CAST(0.1 AS BIGINT)","-CAST(0 AS BIGINT)"] {
        for operator in ["/","%"] {
            let query = format!("SELECT n {operator} {divisor} FROM input");
            assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
        }
    }
    let output = execute("SELECT n / CAST(2 AS BIGINT) AS quotient, n % CAST(2 AS BIGINT) AS remainder FROM input",&inputs);
    assert_eq!(column_i64_values(&output,"quotient"),[3,4]);
    assert_eq!(column_i64_values(&output,"remainder"),[1,1]);
}

#[test]
fn literal_callbacks_preserve_values_and_integer_precision() {
    let result = execute(
        "SELECT CAST(1 + 2 AS INTEGER) AS cast_value, FLOOR(9007199254740993) AS floored, \
         CEIL(-9007199254740993) AS ceiled, -(1 + 2) AS negated, \
         TRY_CAST(123 AS TIME) AS invalid_time FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("cast_value", 3_i64),
        ("floored", 9_007_199_254_740_993),
        ("ceiled", -9_007_199_254_740_993),
        ("negated", -3),
    ] {
        let column = named_column(&result, name);
        assert!(column.dtype().is_integer(), "{name} must retain integer values");
        let value = must_ok(column.get(0), "literal callback value");
        assert_eq!(must_ok(value.try_extract::<i64>(), "integer callback value"), expected);
    }
    assert_eq!(must_ok(named_column(&result, "invalid_time").get(0), "non-strict time cast"), AnyValue::Null);
}

#[test]
fn left_and_right_reject_numeric_text_arguments_without_panicking() {
    for sql in [
        "SELECT LEFT(123, 2) FROM employees LIMIT 1",
        "SELECT RIGHT(1.25, 2) FROM employees LIMIT 1",
    ] {
        let error = execute_err(sql, &tables());
        assert!(matches!(error, seaglass_sql::ExpressionError::EvaluationError(_)), "{error}");
    }
}

#[test]
fn left_and_right_preserve_null_character_counts() {
    let inputs = single_table(
        "texts",
        must_ok(
            df! {
                "text" => [Some("abcdef"), Some("é🙂xyz"), Some("abc"), None],
                "count" => [None, Some(2_i64), Some(0), Some(2)],
            },
            "nullable prefix inputs",
        ),
    );
    let result = execute(
        "SELECT LEFT(text, count) AS prefix, RIGHT(text, count) AS suffix, \
         LEFT(NULL, 2) AS null_text, LEFT('abcdef', NULL) AS null_count, \
         RIGHT(NULL, 2) AS null_suffix_text, RIGHT('abcdef', NULL) AS null_suffix_count FROM texts",
        &inputs,
    );
    assert_eq!(column_optional_string_values(&result, "prefix"), [None, Some("é🙂"), Some(""), None]);
    assert_eq!(column_optional_string_values(&result, "suffix"), [None, Some("yz"), Some(""), None]);
    for name in ["null_text", "null_count", "null_suffix_text", "null_suffix_count"] {
        assert_eq!(column_optional_string_values(&result, name), [None, None, None, None]);
    }
}

#[test]
fn replace_treats_search_and_replacement_as_literal_text() {
    let inputs = single_table(
        "texts",
        must_ok(
            df! {
                "text" => [Some("a.b.a"), Some("a[b"), Some("é🙂é"), Some("ab"), Some("ab"), Some("ab"), None],
                "needle" => [Some("."), Some("["), Some("🙂"), Some(""), Some(""), None, Some(".")],
                "replacement" => [Some("x"), Some("x"), Some("$1"), Some("x"), None, Some("x"), Some("x")],
            },
            "literal replacement inputs",
        ),
    );
    let result = execute("SELECT REPLACE(text, needle, replacement) AS replaced FROM texts", &inputs);
    assert_eq!(column_optional_string_values(&result, "replaced"),
        [Some("axbxa"), Some("axb"), Some("é$1é"), Some("ab"), None, None, None]);
}

#[test]
fn timestamp_to_date_casts_discard_time_without_losing_the_day() {
    let inputs = single_table(
        "timestamps",
        must_ok(
            df! { "raw" => [
                Some("1970-01-02 10:30:45.123456"),
                Some("1969-12-31 23:59:59.999999"),
                None,
            ] },
            "timestamp inputs",
        ),
    );
    let result = execute(
        "SELECT CAST(CAST(raw AS TIMESTAMP) AS DATE) AS strict_day, \
         TRY_CAST(CAST(raw AS TIMESTAMP) AS DATE) AS try_day FROM timestamps",
        &inputs,
    );
    for name in ["strict_day", "try_day"] {
        for (index, expected) in [AnyValue::Date(1), AnyValue::Date(-1), AnyValue::Null]
            .into_iter().enumerate()
        {
            assert_eq!(must_ok(named_column(&result, name).get(index), "cast date"), expected);
        }
    }
}

#[test]
fn timestamp_to_time_casts_preserve_clock_precision() {
    let inputs = single_table(
        "timestamps",
        must_ok(
            df! { "raw" => [
                Some("1970-01-02 10:30:45.123456"),
                Some("1969-12-31 23:59:59.999999"),
                None,
            ] },
            "timestamp inputs",
        ),
    );
    let result = execute(
        "SELECT CAST(CAST(raw AS TIMESTAMP) AS TIME) AS strict_clock, \
         TRY_CAST(CAST(raw AS TIMESTAMP) AS TIME) AS try_clock FROM timestamps",
        &inputs,
    );
    for name in ["strict_clock", "try_clock"] {
        for (index, expected) in [
            AnyValue::Time(37_845_123_456_000),
            AnyValue::Time(86_399_999_999_000),
            AnyValue::Null,
        ].into_iter().enumerate() {
            assert_eq!(must_ok(named_column(&result, name).get(index), "cast time"), expected);
        }
    }
}

#[test]
fn try_cast_promotes_iso_dates_to_midnight_timestamps() {
    let inputs = single_table(
        "dates",
        must_ok(
            df! { "raw" => [Some(" 1970-01-02 "), Some("1969-12-31"), Some("2024-02-30"), None] },
            "date inputs",
        ),
    );
    let result = execute(
        "SELECT CAST(TRY_CAST(raw AS DATE) AS TIMESTAMP) AS strict_value, \
         TRY_CAST(TRY_CAST(raw AS DATE) AS TIMESTAMP) AS typed_value, \
         TRY_CAST(raw AS TIMESTAMP) AS text_value FROM dates",
        &inputs,
    );
    for name in ["strict_value", "typed_value", "text_value"] {
        for (index, expected) in [
            AnyValue::Datetime(86_400_000_000, TimeUnit::Microseconds, None),
            AnyValue::Datetime(-86_400_000_000, TimeUnit::Microseconds, None),
            AnyValue::Null,
            AnyValue::Null,
        ].into_iter().enumerate() {
            assert_eq!(must_ok(named_column(&result, name).get(index), "promoted timestamp"), expected);
        }
    }
}

#[test]
fn substring_offsets_are_one_based_or_end_relative() {
    let inputs = single_table(
        "texts",
        must_ok(
            df! { "text" => [Some("abcdef"), Some("é🙂xyz"), None], "start" => [-2_i64, -2, -2], "length" => [-1_i64, -2, -3] },
            "substring inputs",
        ),
    );
    let result = execute(
        "SELECT SUBSTRING(text, start, 3) AS bounded, SUBSTR(text, start) AS suffix, \
         SUBSTRING(text, 0, 3) AS zero_start, SUBSTR(text, -7) AS before_start, \
         SUBSTRING(text FROM start FOR 3) AS sql_syntax, SUBSTRING(text, 1, 2) AS prefix, \
         SUBSTR(text, CAST(NULL AS BIGINT), 2) AS null_start, \
         SUBSTRING(text, 0, CAST(NULL AS BIGINT)) AS null_length, \
         SUBSTRING(text, 2, -1) AS negative_literal, \
         SUBSTRING(text FROM 2 FOR length) AS negative_column FROM texts",
        &inputs,
    );
    for name in ["bounded", "suffix", "sql_syntax"] {
        assert_eq!(column_optional_string_values(&result, name), [Some("ef"), Some("yz"), None]);
    }
    assert_eq!(column_optional_string_values(&result, "zero_start"), [Some("ab"), Some("é🙂"), None]);
    assert_eq!(column_optional_string_values(&result, "before_start"), [Some("abcdef"), Some("é🙂xyz"), None]);
    for name in ["negative_literal", "negative_column"] {
        assert_eq!(column_optional_string_values(&result, name), [Some("a"), Some("é"), None]);
    }
    assert_eq!(column_optional_string_values(&result, "prefix"), [Some("ab"), Some("é🙂"), None]);
    for name in ["null_start", "null_length"] {
        assert_eq!(column_optional_string_values(&result, name), [None, None, None]);
    }
}

#[test]
fn time_string_casts_preserve_round_trip_precision() {
    let inputs = single_table(
        "clocks",
        must_ok(
            df! { "raw" => [
                Some("10:30:45.123456789"),
                Some("00:00:00.000001"),
                Some("23:59:59"),
                None,
            ] },
            "clock inputs",
        ),
    );
    let result = execute(
        "SELECT CAST(raw AS TIME) AS original, \
         CAST(CAST(CAST(raw AS TIME) AS VARCHAR) AS TIME) AS restored, \
         CAST(TRY_CAST(CAST(raw AS TIME) AS VARCHAR) AS TIME) AS try_restored, \
         CAST(CAST(raw AS TIME) AS TIME) AS identity, \
         TRY_CAST(CAST(raw AS TIME) AS TIME) AS try_identity FROM clocks",
        &inputs,
    );
    for index in 0..4 {
        let original = must_ok(named_column(&result, "original").get(index), "original time");
        for name in ["restored", "try_restored", "identity", "try_identity"] {
            assert_eq!(must_ok(named_column(&result, name).get(index), "restored time"), original);
        }
    }
}

#[test]
fn try_cast_timestamp_accepts_fractional_seconds() {
    let inputs = single_table(
        "timestamps",
        must_ok(
            df! { "raw" => [
                Some("2024-05-15 10:30:45"),
                Some("2024-05-15 10:30:45.123456"),
                Some("2024-05-15T10:30:45"),
                Some(" 2024-05-15T10:30:45.123456 "),
                Some("bad"),
                None,
            ] },
            "mixed timestamp inputs",
        ),
    );
    let result = execute(
        "SELECT EXTRACT(MICROSECOND FROM TRY_CAST(raw AS TIMESTAMP)) AS micros FROM timestamps",
        &inputs,
    );
    for (index, expected) in [Some(45_000_000_i64), Some(45_123_456), Some(45_000_000), Some(45_123_456), None, None]
        .into_iter()
        .enumerate()
    {
        let actual = must_ok(named_column(&result, "micros").get(index), "timestamp fraction");
        match expected {
            Some(value) => assert_eq!(must_ok(actual.try_extract::<i64>(), "microseconds"), value),
            None => assert_eq!(actual, AnyValue::Null),
        }
    }
}

#[test]
fn try_cast_time_returns_null_for_invalid_values() {
    let inputs = single_table(
        "clocks",
        must_ok(
            df! { "clock" => [Some("10:30:45.123456"), Some("bad"), None] },
            "mixed time inputs",
        ),
    );
    let result = execute("SELECT TRY_CAST(clock AS TIME) AS parsed FROM clocks", &inputs);
    let parsed = named_column(&result, "parsed");
    assert_eq!(must_ok(parsed.get(0), "valid time"), AnyValue::Time(37_845_123_456_000));
    assert_eq!(must_ok(parsed.get(1), "invalid time"), AnyValue::Null);
    assert_eq!(must_ok(parsed.get(2), "null time"), AnyValue::Null);
    let invalid = execute("SELECT TRY_CAST('not-a-time' AS TIME) AS parsed FROM employees LIMIT 1", &tables());
    assert_eq!(must_ok(named_column(&invalid, "parsed").get(0), "invalid literal"), AnyValue::Null);
}

#[test]
fn try_cast_returns_null_for_unconvertible_values() {
    let result = execute(
        "SELECT TRY_CAST('abc' AS INT) AS i, TRY_CAST('bad' AS DATE) AS d, \
         TRY_CAST('2024-01-15' AS DATE) AS ok FROM employees LIMIT 1",
        &tables(),
    );
    for name in ["i", "d"] {
        assert!(
            must_ok(named_column(&result, name).get(0), name).is_null(),
            "{name} must be null"
        );
    }
    assert_eq!(
        must_ok(named_column(&result, "ok").get(0), "ok").to_string(),
        "2024-01-15"
    );
}

#[test]
fn sum_of_constant_expressions_does_not_panic() {
    let result = execute(
        "SELECT SUM(COALESCE(NULL, 1)) AS coalesced, SUM(ABS(-1)) AS absolute, \
         SUM(CASE WHEN TRUE THEN 1 ELSE 2 END) AS conditional FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "coalesced"), vec![5]);
    assert_eq!(column_i64_values(&result, "absolute"), vec![5]);
    assert_eq!(column_i64_values(&result, "conditional"), vec![5]);
}

#[test]
fn distinct_constant_sum_does_not_panic() {
    let result = execute(
        "SELECT SUM(DISTINCT 1) AS value FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "value"), vec![1]);
    let empty = execute(
        "SELECT SUM(DISTINCT 1) AS value FROM employees WHERE 1 = 0",
        &tables(),
    );
    assert!(must_ok(named_column(&empty, "value").get(0), "value").is_null());
    let float = execute(
        "SELECT SUM(DISTINCT 2.5) AS value FROM employees",
        &tables(),
    );
    let value = must_ok(named_column(&float, "value").get(0), "value")
        .try_extract::<f64>()
        .unwrap_or_else(|error| panic!("float: {error}"));
    assert!((value - 2.5).abs() < 1e-9, "{value}");
}

#[test]
fn constant_window_aggregates_use_partition_rows() {
    let result = execute(
        "SELECT COUNT(1) OVER () AS total, COUNT('x') OVER (PARTITION BY dept) AS grouped, \
         STDDEV(1) OVER (PARTITION BY dept) AS sd, \
         VARIANCE(1) OVER (PARTITION BY dept) AS var FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "total"), vec![5; 5]);
    assert_eq!(column_i64_values(&result, "grouped"), vec![3, 3, 2, 2, 3]);
    for name in ["sd", "var"] {
        for index in 0..result.height() {
            let value = must_ok(named_column(&result, name).get(index), name)
                .try_extract::<f64>()
                .unwrap_or_else(|error| panic!("{name} row {index}: {error}"));
            assert!(value.abs() < 1e-9, "{name} row {index}: {value}");
        }
    }
}

#[test]
fn constant_expression_windows_use_presence_and_rows() {
    let result = execute(
        "SELECT COUNT(ABS(-1)) OVER () AS count, \
         COUNT_DISTINCT(ABS(-1)) OVER () AS distinct, \
         COUNT_NULL(COALESCE(NULL, NULL)) OVER () AS nulls, \
         NULL_RATE(COALESCE(NULL, NULL)) OVER () AS rate, \
         STDDEV(ABS(-1)) OVER () AS sd, SUM(ABS(-1)) OVER () AS sum \
         FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "count"), vec![5; 5]);
    assert_eq!(column_i64_values(&result, "distinct"), vec![1; 5]);
    assert_eq!(column_i64_values(&result, "nulls"), vec![5; 5]);
    assert_eq!(column_i64_values(&result, "sum"), vec![5; 5]);
    for index in 0..result.height() {
        let rate = must_ok(named_column(&result, "rate").get(index), "rate")
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("rate row {index}: {error}"));
        assert!((rate - 1.0).abs() < 1e-9, "rate row {index}: {rate}");
        let sd = must_ok(named_column(&result, "sd").get(index), "sd")
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("sd row {index}: {error}"));
        assert!(sd.abs() < 1e-9, "sd row {index}: {sd}");
    }
}

#[test]
fn count_of_constant_expressions_uses_presence() {
    let result = execute(
        "SELECT COUNT(ABS(-1)) AS count, COUNT(COALESCE(NULL, 1)) AS coalesced, \
         COUNT(COALESCE(NULL, NULL)) AS null_constant, \
         COUNT_DISTINCT(ABS(-1)) AS distinct, \
         COUNT_NULL(COALESCE(NULL, NULL)) AS nulls, \
         NULL_RATE(COALESCE(NULL, NULL)) AS rate FROM employees",
        &tables(),
    );
    for name in ["count", "coalesced", "nulls"] {
        assert_eq!(column_i64_values(&result, name).len(), 1);
    }
    assert_eq!(column_i64_values(&result, "count"), vec![5]);
    assert_eq!(column_i64_values(&result, "coalesced"), vec![5]);
    assert_eq!(column_i64_values(&result, "null_constant"), vec![0]);
    assert_eq!(column_i64_values(&result, "distinct"), vec![1]);
    assert_eq!(column_i64_values(&result, "nulls"), vec![5]);
    let rate = must_ok(named_column(&result, "rate").get(0), "rate")
        .try_extract::<f64>()
        .unwrap_or_else(|error| panic!("rate: {error}"));
    assert!((rate - 1.0).abs() < 1e-9, "{rate}");
    let empty = execute(
        "SELECT COUNT(ABS(-1)) AS count, COUNT(COALESCE(NULL, NULL)) AS null_constant, \
         COUNT_NULL(COALESCE(NULL, NULL)) AS nulls, \
         NULL_RATE(COALESCE(NULL, NULL)) AS rate FROM employees WHERE 1 = 0",
        &tables(),
    );
    assert_eq!(column_i64_values(&empty, "count"), vec![0]);
    assert_eq!(column_i64_values(&empty, "null_constant"), vec![0]);
    assert_eq!(column_i64_values(&empty, "nulls"), vec![0]);
    assert!(must_ok(named_column(&empty, "rate").get(0), "rate").is_null());
}

#[test]
fn constant_expression_aggregates_handle_empty_and_rows() {
    let result = execute(
        "SELECT AVG(COALESCE(NULL, 1)) AS avg, MIN(ABS(-1)) AS min, \
         STDDEV(ABS(-1)) AS sd, VARIANCE(ABS(-1)) AS var, \
         STDDEV_POP(ABS(-1)) AS sdp, VAR_POP(ABS(-1)) AS vp FROM employees",
        &tables(),
    );
    assert!((must_ok(named_column(&result, "avg").get(0), "avg")
        .try_extract::<f64>()
        .unwrap_or_else(|error| panic!("avg: {error}")) - 1.0).abs() < 1e-9);
    assert_eq!(
        must_ok(named_column(&result, "min").get(0), "min").to_string(),
        "1"
    );
    for name in ["sd", "var", "sdp", "vp"] {
        let value = must_ok(named_column(&result, name).get(0), name)
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(value.abs() < 1e-9, "{name}: {value}");
    }
    let empty = execute(
        "SELECT AVG(COALESCE(NULL, 1)) AS avg, MIN(ABS(-1)) AS min, \
         STDDEV(ABS(-1)) AS sd, VARIANCE(ABS(-1)) AS var, \
         STDDEV_POP(ABS(-1)) AS sdp, VAR_POP(ABS(-1)) AS vp \
         FROM employees WHERE 1 = 0",
        &tables(),
    );
    for name in ["avg", "min", "sd", "var", "sdp", "vp"] {
        assert!(
            must_ok(named_column(&empty, name).get(0), name).is_null(),
            "{name} must be null"
        );
    }
}

#[test]
fn constant_avg_and_median_preserve_fractional_arithmetic() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [1_i64, 1, 1], "grp" => ["a", "b", "a"],
    }, "mean inputs"));
    for (scalar, column) in [
        ("1", "v"), ("ABS(-1)", "ABS(v)"),
        ("CAST(1 AS BIGINT)", "CAST(v AS BIGINT)"),
        ("CAST(1 AS REAL)", "CAST(v AS REAL)"),
    ] {
        for (filter, empty) in [("", false), (" WHERE 1 = 0", true)] {
            let result = execute(&format!(
                "SELECT AVG({scalar}) / 2 AS avg_ratio, MEDIAN({scalar}) / 2 AS median_ratio, \
                 AVG(DISTINCT {scalar}) / 2 AS distinct_avg, \
                 MEDIAN(DISTINCT {scalar}) / 2 AS distinct_median, \
                 AVG({column}) / 2 AS column_avg, MEDIAN({column}) / 2 AS column_median \
                 FROM t{filter}"
            ), &inputs);
            assert_eq!(result.height(), 1);
            for (name, reference) in [
                ("avg_ratio", "column_avg"), ("median_ratio", "column_median"),
                ("distinct_avg", "column_avg"), ("distinct_median", "column_median"),
            ] {
                assert_eq!(named_column(&result, name).dtype(), named_column(&result, reference).dtype(),
                    "{name}({scalar}){filter}");
            }
            for name in ["avg_ratio", "median_ratio", "distinct_avg", "distinct_median", "column_avg", "column_median"] {
                let value = must_ok(named_column(&result, name).get(0), name);
                if empty {
                    assert!(value.is_null());
                } else {
                    assert_eq!(must_ok(value.try_extract::<f64>(), name), 0.5, "{name}({scalar})");
                }
            }
        }
    }
    for filter in ["", " WHERE 1 = 0"] {
        let nulls = execute(&format!(
            "SELECT AVG(NULL) AS average, MEDIAN(NULL) AS median, \
             AVG(CAST(NULL AS BIGINT)) AS typed_average, \
             MEDIAN(CAST(NULL AS REAL)) AS typed_median FROM t{filter}"
        ), &inputs);
        assert_eq!(nulls.height(), 1);
        for name in ["average", "median", "typed_average", "typed_median"] {
            assert!(must_ok(named_column(&nulls, name).get(0), name).is_null());
        }
    }
    let grouped = execute(
        "SELECT grp, AVG(1) / 2 AS average, MEDIAN(ABS(-1)) / 2 AS median, \
         MIN(9007199254740993) AS minimum, MAX(9007199254740993) AS maximum, \
         MODE(9007199254740993) AS mode FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b"]);
    for name in ["average", "median"] {
        assert_eq!(must_ok(named_column(&grouped, name).f64(), name).iter().collect::<Vec<_>>(),
            vec![Some(0.5), Some(0.5)]);
    }
    for name in ["minimum", "maximum", "mode"] {
        assert_eq!(column_i64_values(&grouped, name), vec![9007199254740993_i64; 2]);
    }
}

#[test]
fn distinct_sample_statistics_require_two_distinct_values() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [Some(1_i64), Some(3), Some(1), Some(1), None],
        "grp" => ["a", "a", "b", "b", "c"],
    }, "statistic inputs"));
    for (operand, present) in [
        ("42", true), ("ABS(-42)", true),
        ("CAST(NULL AS BIGINT)", false), ("NULL", false),
    ] {
        for (filter, empty) in [("", false), (" WHERE 1 = 0", true), (" WHERE v = 3", false)] {
            let result = execute(&format!(
                "SELECT STDDEV(DISTINCT {operand}) AS sd, \
                 STDDEV_SAMP(DISTINCT {operand}) AS sd_sample, \
                 VARIANCE(DISTINCT {operand}) AS variance, \
                 VAR_SAMP(DISTINCT {operand}) AS var_sample, \
                 STDDEV_POP(DISTINCT {operand}) AS population_sd, \
                 VAR_POP(DISTINCT {operand}) AS population_variance FROM t{filter}"
            ), &inputs);
            assert_eq!(result.height(), 1);
            for name in ["sd", "sd_sample", "variance", "var_sample"] {
                assert!(must_ok(named_column(&result, name).get(0), name).is_null(),
                    "{name}({operand}){filter}");
            }
            for name in ["population_sd", "population_variance"] {
                let value = must_ok(named_column(&result, name).get(0), name);
                if present && !empty {
                    assert_eq!(must_ok(value.try_extract::<f64>(), name), 0.0);
                } else {
                    assert!(value.is_null());
                }
            }
        }
    }
    let grouped = execute(
        "SELECT grp, STDDEV(DISTINCT 42) AS constant_sd, \
         VARIANCE(DISTINCT ABS(-42)) AS constant_variance, \
         STDDEV(DISTINCT v) AS sd, VAR_SAMP(DISTINCT v) AS variance \
         FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b", "c"]);
    for name in ["constant_sd", "constant_variance"] {
        assert_eq!(named_column(&grouped, name).null_count(), 3);
    }
    for (name, expected) in [("sd", 2.0_f64.sqrt()), ("variance", 2.0)] {
        let values = must_ok(named_column(&grouped, name).f64(), name);
        assert!((must_some(values.get(0), name) - expected).abs() < 1e-12);
        assert_eq!(values.get(1), None);
        assert_eq!(values.get(2), None);
    }
}

#[test]
fn constant_sample_statistics_preserve_nonfinite_values() {
    for (text, value) in [("NaN", f64::NAN), ("inf", f64::INFINITY), ("-inf", f64::NEG_INFINITY)] {
        let inputs = single_table("t", must_ok(df! {
            "v" => [value; 3], "grp" => ["a", "b", "a"],
        }, "nonfinite sample inputs"));
        for name in ["STDDEV", "STDDEV_SAMP", "VARIANCE", "VAR_SAMP"] {
            let result = execute(&format!(
                "SELECT {name}(CAST('{text}' AS DOUBLE)) AS scalar, {name}(v) AS column_value FROM t"
            ), &inputs);
            assert_eq!(result.height(), 1);
            assert_eq!(named_column(&result, "scalar").dtype(), named_column(&result, "column_value").dtype());
            for field in ["scalar", "column_value"] {
                let value = must_ok(named_column(&result, field).get(0), field);
                assert!(must_ok(value.try_extract::<f64>(), field).is_nan(), "{name}({text}): {field}");
            }
            let grouped = execute(&format!(
                "SELECT grp, {name}(CAST('{text}' AS DOUBLE)) AS scalar FROM t GROUP BY grp ORDER BY grp"
            ), &inputs);
            assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b"]);
            let values = must_ok(named_column(&grouped, "scalar").f64(), "grouped statistic");
            assert!(must_some(values.get(0), "two-row sample").is_nan());
            assert_eq!(values.get(1), None);
        }
        for name in ["STDDEV", "VARIANCE"] {
            let window = execute(&format!(
                "SELECT {name}(CAST('{text}' AS DOUBLE)) OVER (PARTITION BY grp) AS scalar, \
                 {name}(v) OVER (PARTITION BY grp) AS column_value FROM t"
            ), &inputs);
            assert_eq!(window.height(), 3);
            for field in ["scalar", "column_value"] {
                let values = must_ok(named_column(&window, field).f64(), field);
                assert!(must_some(values.get(0), "first sample").is_nan());
                assert_eq!(values.get(1), None);
                assert!(must_some(values.get(2), "last sample").is_nan());
            }
        }
    }
}

#[test]
fn constant_sample_statistics_match_native_real_result_types() {
    for (text, value) in [("1", 1.0_f32), ("NaN", f32::NAN)] {
        let inputs = single_table("t", must_ok(df!("v" => [value; 3]), "REAL inputs"));
        for name in ["STDDEV", "STDDEV_SAMP", "VARIANCE", "VAR_SAMP"] {
            for (filter, empty) in [("", false), (" WHERE 1 = 0", true)] {
                let result = execute(&format!(
                    "SELECT {name}(CAST('{text}' AS REAL)) AS scalar, {name}(v) AS column_value FROM t{filter}"
                ), &inputs);
                assert_eq!(result.height(), 1);
                assert_eq!(named_column(&result, "scalar").dtype(), named_column(&result, "column_value").dtype());
                for field in ["scalar", "column_value"] {
                    let actual = must_ok(named_column(&result, field).f32(), field).get(0);
                    if empty {
                        assert_eq!(actual, None);
                    } else if value.is_nan() {
                        assert!(must_some(actual, field).is_nan());
                    } else {
                        assert_eq!(actual, Some(0.0));
                    }
                }
            }
        }
    }
}

#[test]
fn constant_population_statistics_preserve_nonfinite_boundaries() {
    for (text, value) in [("NaN", f64::NAN), ("inf", f64::INFINITY), ("-inf", f64::NEG_INFINITY)] {
        let inputs = single_table("t", must_ok(df! {
            "v" => [value; 3], "grp" => ["a", "b", "a"],
        }, "population inputs"));
        for name in ["STDDEV_POP", "VAR_POP"] {
            for distinct in ["", "DISTINCT "] {
                for (filter, empty) in [("", false), (" WHERE grp = 'b'", false), (" WHERE 1 = 0", true)] {
                    let result = execute(&format!(
                        "SELECT {name}({distinct}CAST('{text}' AS DOUBLE)) AS scalar, \
                         {name}({distinct}v) AS column_value FROM t{filter}"
                    ), &inputs);
                    assert_eq!(result.height(), 1);
                    assert_eq!(named_column(&result, "scalar").dtype(), named_column(&result, "column_value").dtype());
                    for field in ["scalar", "column_value"] {
                        let value = must_ok(named_column(&result, field).get(0), field);
                        if empty {
                            assert!(value.is_null());
                        } else {
                            assert!(must_ok(value.try_extract::<f64>(), field).is_nan(), "{name}({distinct}{text}){filter}");
                        }
                    }
                }
            }
            let grouped = execute(&format!(
                "SELECT grp, {name}(CAST('{text}' AS DOUBLE)) AS scalar FROM t GROUP BY grp ORDER BY grp"
            ), &inputs);
            assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b"]);
            let values = must_ok(named_column(&grouped, "scalar").f64(), "grouped population");
            assert!(must_some(values.get(0), "two values").is_nan());
            assert!(must_some(values.get(1), "one value").is_nan());
        }
    }
}

#[test]
fn constant_population_statistics_match_real_types_and_nulls() {
    for (text, value) in [("1", 1.0_f32), ("NaN", f32::NAN)] {
        let inputs = single_table("t", must_ok(df! {
            "v" => [value; 3], "grp" => ["a", "b", "a"],
        }, "REAL population inputs"));
        for name in ["STDDEV_POP", "VAR_POP"] {
            for (filter, empty) in [("", false), (" WHERE grp = 'b'", false), (" WHERE 1 = 0", true)] {
                let result = execute(&format!(
                    "SELECT {name}(CAST('{text}' AS REAL)) AS scalar, {name}(v) AS column_value FROM t{filter}"
                ), &inputs);
                assert_eq!(result.height(), 1);
                assert_eq!(named_column(&result, "scalar").dtype(), named_column(&result, "column_value").dtype());
                for field in ["scalar", "column_value"] {
                    let actual = must_ok(named_column(&result, field).f32(), field).get(0);
                    if empty {
                        assert_eq!(actual, None);
                    } else if value.is_nan() {
                        assert!(must_some(actual, field).is_nan());
                    } else {
                        assert_eq!(actual, Some(0.0));
                    }
                }
            }
        }
    }
    let inputs = single_table("t", must_ok(df!("v" => [1.0_f32]), "NULL population context"));
    for name in ["STDDEV_POP", "VAR_POP"] {
        let nulls = execute(&format!(
            "SELECT {name}(NULL) AS untyped, {name}(CAST(NULL AS REAL)) AS typed FROM t"
        ), &inputs);
        assert!(must_ok(named_column(&nulls, "untyped").get(0), "NULL population").is_null());
        assert!(must_ok(named_column(&nulls, "typed").get(0), "REAL NULL population").is_null());
    }
}

#[test]
fn aggregate_fast_paths_validate_argument_count_before_empty_or_constant_results() {
    let inputs = single_table("t", must_ok(df!("v" => [1_i64, 2, 3]), "arity inputs"));
    for name in [
        "COUNT", "COUNT_BIG", "SUM", "AVG", "MIN", "MAX", "MEDIAN", "MODE",
        "STDDEV", "STDDEV_SAMP", "VARIANCE", "VAR_SAMP", "STDDEV_POP", "VAR_POP",
        "COUNT_NULL", "NULL_RATE",
    ] {
        for (arguments, count) in [("", 0), ("1, 999", 2), ("NULL, 999", 2), ("v, 999", 2)] {
            for filter in ["", " WHERE 1 = 0"] {
                let error = execute_err(&format!("SELECT {name}({arguments}) FROM t{filter}"), &inputs);
                match error {
                    seaglass_sql::ExpressionError::InvalidArgumentCount { function, expected, actual } => {
                        assert_eq!(function, name);
                        assert_eq!(expected, 1);
                        assert_eq!(actual, count);
                    }
                    other => panic!("{name}({arguments}){filter}: {other:?}"),
                }
            }
        }
    }
}

#[test]
fn wildcard_count_rejects_additional_arguments_without_disabling_distinct_tuples() {
    let inputs = single_table("t", must_ok(df! {
        "v" => [1_i64, 2, 3], "grp" => ["a", "b", "a"],
    }, "wildcard inputs"));
    for (call, name) in [
        ("COUNT(*, 999)", "COUNT"), ("COUNT_BIG(*, 999)", "COUNT_BIG"),
        ("COUNT(DISTINCT *, 999)", "COUNT"),
        ("COUNT(*, 999) OVER ()", "COUNT"),
        ("COUNT(*, 999) OVER (PARTITION BY grp)", "COUNT"),
    ] {
        let error = execute_err(&format!("SELECT {call} FROM t"), &inputs);
        match error {
            seaglass_sql::ExpressionError::InvalidArgumentCount { function, expected, actual } => {
                assert_eq!(function, name);
                assert_eq!(expected, 1);
                assert_eq!(actual, 2);
            }
            other => panic!("{call}: {other:?}"),
        }
    }
    let valid = execute(
        "SELECT COUNT(*) AS rows, COUNT_BIG(*) AS big_rows, \
         COUNT(DISTINCT v, 1) AS tuples, COUNT_BIG(DISTINCT v, 1) AS big_tuples FROM t",
        &inputs,
    );
    for name in ["rows", "big_rows", "tuples", "big_tuples"] {
        assert_eq!(column_i64_values(&valid, name), vec![3]);
    }
}

#[test]
fn constant_aggregates_handle_rows_and_empty_input() {
    let result = execute(
        "SELECT AVG(1) AS avg, MIN(1) AS min, MAX(1) AS max, MEDIAN(1) AS median, \
         MODE(1) AS mode, STDDEV(1) AS sd, VARIANCE(1) AS var, \
         STDDEV_POP(1) AS sdp, VAR_POP(1) AS vp, COUNT_DISTINCT(1) AS distinct \
         FROM employees",
        &tables(),
    );
    let floats = |name: &str| {
        must_ok(named_column(&result, name).get(0), name)
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    };
    for name in ["avg", "median"] {
        assert!((floats(name) - 1.0).abs() < 1e-9, "{name}");
    }
    for name in ["sd", "var", "sdp", "vp"] {
        assert!(floats(name).abs() < 1e-9, "{name}");
    }
    for name in ["min", "max", "mode", "distinct"] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).try_extract::<i64>().ok(),
            Some(1),
            "{name}"
        );
    }
    let empty = execute(
        "SELECT AVG(1) AS avg, MIN(1) AS min, MAX(1) AS max, MEDIAN(1) AS median, \
         MODE(1) AS mode, STDDEV(1) AS sd, VARIANCE(1) AS var, \
         STDDEV_POP(1) AS sdp, VAR_POP(1) AS vp, COUNT_DISTINCT(1) AS distinct, \
         PERCENTILE(1, 0.5) AS percentile, QUARTILE(1, 2) AS quartile \
         FROM employees WHERE 1 = 0",
        &tables(),
    );
    for name in [
        "avg", "min", "max", "median", "mode", "sd", "var", "sdp", "vp",
        "percentile", "quartile",
    ] {
        assert!(
            must_ok(named_column(&empty, name).get(0), name).is_null(),
            "{name} must be null"
        );
    }
    assert_eq!(column_i64_values(&empty, "distinct"), vec![0]);
}

#[test]
fn sum_of_a_non_null_constant_multiplies_by_the_row_count() {
    let result = execute(
        "SELECT SUM(1) AS one, SUM(2.5) AS float, \
         SUM(CAST(NULL AS INT)) AS nulls FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "one"), vec![5]);
    let value = must_ok(named_column(&result, "float").get(0), "float")
        .try_extract::<f64>()
        .unwrap_or_else(|error| panic!("float: {error}"));
    assert!((value - 12.5).abs() < 1e-9, "{value}");
    assert!(must_ok(named_column(&result, "nulls").get(0), "nulls").is_null());
    let grouped = execute(
        "SELECT dept, SUM(1) OVER (PARTITION BY dept) AS grouped FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&grouped, "grouped"), vec![3, 3, 2, 2, 3]);
}

#[test]
fn count_distinct_window_supports_multiple_arguments() {
    let result = execute(
        "SELECT dept, COUNT(DISTINCT name, salary) OVER (PARTITION BY dept) AS pairs, \
         COUNT_DISTINCT(name, salary) OVER (PARTITION BY dept) AS pairs_alt FROM employees",
        &tables(),
    );
    let depts = column_string_values(&result, "dept");
    let pairs = column_i64_values(&result, "pairs");
    let pairs_alt = column_i64_values(&result, "pairs_alt");
    assert_eq!(depts.len(), result.height());
    for ((dept, pairs), pairs_alt) in depts.iter().zip(pairs).zip(pairs_alt) {
        let expected = if *dept == "Eng" { 3 } else { 2 };
        assert_eq!(pairs, expected);
        assert_eq!(pairs_alt, expected);
    }
}

#[test]
fn count_distinct_supports_multiple_arguments() {
    let result = execute(
        "SELECT COUNT(DISTINCT dept, salary) AS pairs, \
         COUNT_DISTINCT(dept, salary) AS pairs_alt FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "pairs"), vec![5]);
    assert_eq!(column_i64_values(&result, "pairs_alt"), vec![5]);
}

#[test]
fn multi_column_distinct_counts_exclude_null_arguments_and_empty_inputs() {
    let inputs = single_table("t", must_ok(df! {
        "a" => [Some(1_i64), Some(1), None, Some(1), None],
        "b" => [Some(1_i64), Some(1), Some(1), None, None],
        "c" => [Some(1_i64), None, Some(1), Some(1), Some(1)],
        "grp" => ["x", "x", "y", "y", "y"],
    }, "distinct tuple inputs"));
    for (filter, pairs, constants, mixed) in [
        ("", 1_i64, 1_i64, 1_i64),
        (" WHERE 1 = 0", 0, 0, 0),
        (" WHERE grp = 'y'", 0, 1, 1),
    ] {
        let result = execute(&format!(
            "SELECT COUNT(DISTINCT a, b) AS counted, COUNT_BIG(DISTINCT a, b) AS big, \
             COUNT_DISTINCT(a, b) AS direct, APPROX_COUNT_DISTINCT(a, b) AS approximate, \
             COUNT(DISTINCT a, b, c) AS triples, COUNT(DISTINCT 1, 2) AS constants, \
             COUNT_DISTINCT(1, b) AS mixed, COUNT_DISTINCT(1, NULL) AS null_constant, \
             COUNT_DISTINCT(a, NULLIF(b, b)) AS computed_null FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1);
        for (name, expected) in [
            ("counted", pairs), ("big", pairs), ("direct", pairs), ("approximate", pairs),
            ("triples", pairs), ("constants", constants), ("mixed", mixed),
            ("null_constant", 0), ("computed_null", 0),
        ] {
            assert_eq!(named_column(&result, name).dtype(), &DataType::Int64);
            assert_eq!(column_i64_values(&result, name), vec![expected], "{name}{filter}");
        }
    }
}

#[test]
fn multi_column_distinct_counts_share_group_and_window_null_policy() {
    let inputs = single_table("t", must_ok(df! {
        "a" => [Some(1_i64), Some(1), None, Some(1), None],
        "b" => [Some(1_i64), Some(1), Some(1), None, None],
        "grp" => ["x", "x", "y", "y", "y"],
    }, "distinct tuple groups"));
    let grouped = execute(
        "SELECT grp, COUNT(DISTINCT a, b) AS counted, COUNT_DISTINCT(a, b) AS direct, \
         COUNT_DISTINCT(1, 2) AS constants, COUNT(DISTINCT 1, NULL) AS nulls \
         FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["x", "y"]);
    for name in ["counted", "direct"] {
        assert_eq!(column_i64_values(&grouped, name), vec![1, 0]);
    }
    assert_eq!(column_i64_values(&grouped, "constants"), vec![1, 1]);
    assert_eq!(column_i64_values(&grouped, "nulls"), vec![0, 0]);
    let window = execute(
        "SELECT COUNT(DISTINCT a, b) OVER (PARTITION BY grp) AS counted, \
         COUNT_DISTINCT(a, b) OVER (PARTITION BY grp) AS direct, \
         COUNT(DISTINCT 1, 2) OVER (PARTITION BY grp) AS constants, \
         COUNT_DISTINCT(1, NULL) OVER (PARTITION BY grp) AS nulls, \
         COUNT_DISTINCT(1, b) OVER (PARTITION BY grp) AS mixed FROM t",
        &inputs,
    );
    for name in ["counted", "direct"] {
        assert_eq!(column_i64_values(&window, name), vec![1, 1, 0, 0, 0]);
    }
    for name in ["constants", "mixed"] {
        assert_eq!(column_i64_values(&window, name), vec![1; 5]);
    }
    assert_eq!(column_i64_values(&window, "nulls"), vec![0; 5]);
}

#[test]
fn count_of_a_non_null_constant_counts_rows() {
    let result = execute(
        "SELECT COUNT(1) AS one, COUNT('x') AS text, COUNT(1 + 2) AS arithmetic, \
         COUNT(CAST(NULL AS INT)) AS nulls FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "one"), vec![5]);
    assert_eq!(column_i64_values(&result, "text"), vec![5]);
    assert_eq!(column_i64_values(&result, "arithmetic"), vec![5]);
    assert_eq!(column_i64_values(&result, "nulls"), vec![0]);
}

#[test]
fn count_null_and_null_rate_count_every_row_for_a_literal_null() {
    let result = execute(
        "SELECT COUNT_NULL(CAST(NULL AS INT)) AS nulls, \
         NULL_RATE(CAST(NULL AS INT)) AS rate FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "nulls"), vec![5]);
    let rate = must_ok(named_column(&result, "rate").get(0), "rate")
        .try_extract::<f64>()
        .unwrap_or_else(|error| panic!("rate: {error}"));
    assert!((rate - 1.0).abs() < 1e-9, "{rate}");
}

#[test]
fn qualify_filters_after_projected_window_aliases() {
    let result = execute(
        "SELECT name, ROW_NUMBER() OVER (PARTITION BY dept) AS rn \
         FROM employees QUALIFY rn = 1",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "name"), vec!["Alice", "Carol"]);
    let ordered = execute(
        "SELECT dept, ROW_NUMBER() OVER (PARTITION BY dept ORDER BY salary DESC) AS rn \
         FROM employees QUALIFY rn = 1",
        &tables(),
    );
    assert_eq!(column_string_values(&ordered, "dept"), vec!["Sales", "Eng"]);
    assert_eq!(column_i64_values(&ordered, "rn"), vec![1, 1]);
}

#[test]
fn scalar_select_without_from_returns_one_row() {
    let result = execute("SELECT 1 AS one, 'x' AS text", &tables());
    assert_eq!(result.height(), 1);
    assert_eq!(
        must_ok(named_column(&result, "one").get(0), "one").to_string(),
        "1"
    );
    assert_eq!(
        must_ok(named_column(&result, "text").get(0), "text").get_str(),
        Some("x")
    );
    let empty = execute("SELECT 1 AS one WHERE 1 = 0", &tables());
    assert_eq!(empty.height(), 0);
}

#[test]
fn group_by_all_uses_non_aggregate_projection_expressions() {
    let result = execute(
        "SELECT dept, COUNT(*) AS n FROM employees GROUP BY ALL ORDER BY dept",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "dept"), vec!["Eng", "Sales"]);
    assert_eq!(column_i64_values(&result, "n"), vec![3, 2]);
    let expression = execute(
        "SELECT age / 10 AS decade, COUNT(*) AS n FROM employees GROUP BY ALL \
         ORDER BY decade",
        &tables(),
    );
    assert_eq!(column_i64_values(&expression, "decade"), vec![2, 3, 4]);
    assert_eq!(column_i64_values(&expression, "n"), vec![2, 2, 1]);
}

#[test]
fn qualified_wildcard_expands_an_aliased_relation() {
    let result = execute(
        "SELECT e.* FROM employees AS e LIMIT 1",
        &tables(),
    );
    let mut names: Vec<&str> = result
        .get_column_names()
        .into_iter()
        .map(|name| name.as_str())
        .collect();
    names.sort();
    assert_eq!(names, vec!["age", "dept", "name", "salary"]);
    let extra = execute(
        "SELECT e.*, e.salary * 2 AS doubled FROM employees AS e LIMIT 1",
        &tables(),
    );
    assert_eq!(column_i64_values(&extra, "doubled"), vec![160_000]);
    let unaliased = execute("SELECT employees.* FROM employees LIMIT 1", &tables());
    let mut names: Vec<&str> = unaliased
        .get_column_names()
        .into_iter()
        .map(|name| name.as_str())
        .collect();
    names.sort();
    assert_eq!(names, vec!["age", "dept", "name", "salary"]);
}

#[test]
fn wildcard_order_by_ordinal_uses_expanded_columns() {
    let result = execute("SELECT * FROM employees ORDER BY 3", &tables());
    assert_eq!(
        column_string_values(&result, "name"),
        vec!["Carol", "Dave", "Alice", "Bob", "Eve"]
    );
    let extra = execute(
        "SELECT *, salary * 2 AS doubled FROM employees ORDER BY 5",
        &tables(),
    );
    assert_eq!(
        column_string_values(&extra, "name"),
        vec!["Carol", "Dave", "Alice", "Bob", "Eve"]
    );
}

#[test]
fn select_star_with_extra_projection_expands_columns() {
    let result = execute(
        "SELECT *, salary * 2 AS doubled FROM employees LIMIT 1",
        &tables(),
    );
    let mut names: Vec<&str> = result
        .get_column_names()
        .into_iter()
        .map(|name| name.as_str())
        .collect();
    names.sort();
    assert_eq!(names, vec!["age", "dept", "doubled", "name", "salary"]);
    assert_eq!(column_i64_values(&result, "doubled"), vec![160_000]);
}

#[test]
fn select_star_exclude_and_except_remove_columns() {
    let excluded = execute("SELECT * EXCLUDE (salary) FROM employees LIMIT 1", &tables());
    let mut names: Vec<&str> = excluded
        .get_column_names()
        .into_iter()
        .map(|name| name.as_str())
        .collect();
    names.sort();
    assert_eq!(names, vec!["age", "dept", "name"]);
    let excepted = execute("SELECT * EXCEPT (salary, age) FROM employees LIMIT 1", &tables());
    let mut names: Vec<&str> = excepted
        .get_column_names()
        .into_iter()
        .map(|name| name.as_str())
        .collect();
    names.sort();
    assert_eq!(names, vec!["dept", "name"]);
    let replaced = execute(
        "SELECT * REPLACE (salary * 2 AS salary) FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_i64_values(&replaced, "salary"), vec![160_000]);
    let renamed = execute("SELECT * RENAME (salary AS pay) FROM employees LIMIT 1", &tables());
    let mut names: Vec<&str> = renamed
        .get_column_names()
        .into_iter()
        .map(|name| name.as_str())
        .collect();
    names.sort();
    assert_eq!(names, vec!["age", "dept", "name", "pay"]);
}

#[test]
fn distinct_on_keeps_the_first_row_per_key_after_order_by() {
    let result = execute(
        "SELECT DISTINCT ON (dept) dept, name FROM employees \
         ORDER BY dept, salary DESC",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "dept"), vec!["Eng", "Sales"]);
    assert_eq!(column_string_values(&result, "name"), vec!["Eve", "Dave"]);
}

#[test]
fn distinct_on_alias_matches_case_insensitively() {
    let result = execute(
        "SELECT DISTINCT ON (D) dept AS d, name FROM employees \
         ORDER BY D, salary DESC",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "d"), vec!["Eng", "Sales"]);
    assert_eq!(column_string_values(&result, "name"), vec!["Eve", "Dave"]);
    let reversed = execute(
        "SELECT DISTINCT ON (d) dept AS D, name FROM employees \
         ORDER BY d, salary DESC",
        &tables(),
    );
    assert_eq!(column_string_values(&reversed, "D"), vec!["Eng", "Sales"]);
}

#[test]
fn fetch_first_limits_rows_after_order_by() {
    let result = execute(
        "SELECT name FROM employees ORDER BY salary DESC FETCH FIRST 2 ROWS ONLY",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "name"), vec!["Eve", "Bob"]);
    let none = execute("SELECT name FROM employees FETCH FIRST 0 ROWS ONLY", &tables());
    assert_eq!(none.height(), 0);
    let default = execute(
        "SELECT name FROM employees ORDER BY salary DESC FETCH FIRST ROWS ONLY",
        &tables(),
    );
    assert_eq!(column_string_values(&default, "name"), vec!["Eve"]);
}

#[test]
fn list_join_stringifies_numeric_lists() {
    let result = execute(
        "SELECT LIST_JOIN(ARRAY_AGG(salary ORDER BY salary), ',') AS salaries \
         FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "salaries").get(0), "salaries").get_str(),
        Some("60000,70000,80000,95000,110000")
    );
}

#[test]
fn row_locks_are_a_local_engine_no_op() {
    let result = execute("SELECT name FROM employees LIMIT 5 FOR UPDATE", &tables());
    assert_eq!(result.height(), 5);
}

#[test]
fn distribute_by_is_a_single_partition_no_op() {
    let result = execute("SELECT name FROM employees DISTRIBUTE BY dept", &tables());
    assert_eq!(result.height(), 5);
}

#[test]
fn limit_by_keeps_n_rows_per_group() {
    let result = execute(
        "SELECT name, dept FROM employees ORDER BY salary DESC LIMIT 1 BY dept",
        &tables(),
    );
    assert_eq!(
        column_string_values(&result, "name"),
        vec!["Eve", "Dave"]
    );
    let two_per_group = execute(
        "SELECT name, dept FROM employees ORDER BY salary DESC LIMIT 2 BY dept",
        &tables(),
    );
    assert_eq!(
        column_string_values(&two_per_group, "name"),
        vec!["Eve", "Bob", "Dave", "Carol"]
    );
}

#[test]
fn cluster_and_sort_by_order_rows_globally() {
    let clustered = execute("SELECT name FROM employees CLUSTER BY salary", &tables());
    assert_eq!(
        column_string_values(&clustered, "name"),
        vec!["Carol", "Dave", "Alice", "Bob", "Eve"]
    );
    let sorted = execute("SELECT name FROM employees SORT BY salary", &tables());
    assert_eq!(
        column_string_values(&sorted, "name"),
        vec!["Carol", "Dave", "Alice", "Bob", "Eve"]
    );
}

#[test]
fn array_flatten_preserves_nested_nulls_empty_lists_and_exactly_one_level() {
    let nested = |name: &str, first: Series, last: Series| {
        let empty = Series::new_empty("".into(), first.dtype());
        let first_row = Series::new("".into(), vec![Some(first),None,Some(empty.clone())]);
        let empty_row = Series::new_empty("".into(), first_row.dtype());
        let last_row = Series::new("".into(), vec![Some(empty),Some(last)]);
        Series::new(name.into(), vec![Some(first_row),None,Some(empty_row),Some(last_row)])
    };
    let mut frame = must_ok(df! { "id" => [1_i64,2,3,4] }, "flatten rows");
    for column in [
        nested("numbers",Series::new("".into(),[Some(1_i64),None]),Series::new("".into(),[2_i64,3])),
        nested("strings",Series::new("".into(),[Some("é"),None]),Series::new("".into(),["😊","x"])),
        nested("booleans",Series::new("".into(),[Some(true),None]),Series::new("".into(),[false,true])),
        nested("dates",must_ok(Series::new("".into(),[Some(0_i32),None]).cast(&DataType::Date),"date leaf"),must_ok(Series::new("".into(),[1_i32,2]).cast(&DataType::Date),"date leaves")),
        nested("deep",Series::new("".into(),[Series::new("".into(),[1_i64,2]),Series::new("".into(),[3_i64])]),Series::new("".into(),[Series::new("".into(),[4_i64,5])])),
    ] { must_ok(frame.with_column(column.into()), "nested input column"); }
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,2)), "chunked flatten input");
    for (input, start) in [(frame.clone(),0), (frame.head(Some(1)),0), (frame.head(Some(0)),0), (frame.slice(1,2),1), (chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        let output = execute("SELECT ARRAY_FLATTEN(numbers) AS numbers, ARRAY_FLATTEN(strings) AS strings, ARRAY_FLATTEN(booleans) AS booleans, ARRAY_FLATTEN(dates) AS dates, ARRAY_FLATTEN(deep) AS deep FROM input", &inputs);
        assert_eq!(output.height(), rows);
        for (name, dtype) in [("numbers",DataType::Int64), ("strings",DataType::String), ("booleans",DataType::Boolean), ("dates",DataType::Date), ("deep",DataType::List(Box::new(DataType::Int64)))] {
            assert_eq!(named_column(&output, name).dtype(), &DataType::List(Box::new(dtype)), "{name}");
            assert_eq!(named_column(&output, name).is_null().iter().collect::<Vec<_>>(), [Some(false),Some(true),Some(false),Some(false)][start..start + rows], "{name}");
        }
        for row in 0..rows {
            let index = start + row;
            if index == 1 { continue; }
            let list = |name| must_some(must_ok(named_column(&output, name).list(), name).get_as_series(row), "flattened row");
            assert_eq!(must_ok(list("numbers").i64(), "numeric leaves").iter().collect::<Vec<_>>(), [vec![Some(1),None,None],vec![],vec![],vec![Some(2),Some(3)]][index]);
            assert_eq!(must_ok(list("strings").str(), "string leaves").iter().collect::<Vec<_>>(), [vec![Some("é"),None,None],vec![],vec![],vec![Some("😊"),Some("x")]][index]);
            assert_eq!(must_ok(list("booleans").bool(), "Boolean leaves").iter().collect::<Vec<_>>(), [vec![Some(true),None,None],vec![],vec![],vec![Some(false),Some(true)]][index]);
            let deep = list("deep");
            let deep = must_ok(deep.list(), "one-level nested output");
            if index == 0 {
                let first = must_some(deep.get_as_series(0), "first nested leaf");
                assert_eq!(must_ok(first.i64(), "nested integers").iter().collect::<Vec<_>>(), [Some(1),Some(2)]);
                let second = must_some(deep.get_as_series(1), "second nested leaf");
                assert_eq!(must_ok(second.i64(), "second integers").iter().collect::<Vec<_>>(), [Some(3)]);
                assert_eq!(deep.len(), 3);
                assert!(deep.get_as_series(2).is_none());
            } else if index == 2 { assert_eq!(deep.len(), 0); }
            else {
                assert_eq!(deep.len(), 1);
                let first = must_some(deep.get_as_series(0), "last nested leaf");
                assert_eq!(must_ok(first.i64(), "last integers").iter().collect::<Vec<_>>(), [Some(4),Some(5)]);
            }
        }
        let days = execute("SELECT CAST(LIST_FIRST(ARRAY_FLATTEN(dates)) AS VARCHAR) AS first_day FROM input", &inputs);
        assert_eq!(must_ok(named_column(&days,"first_day").str(),"flattened dates").iter().collect::<Vec<_>>(), [Some("1970-01-01"),None,None,Some("1970-01-02")][start..start + rows]);
    }
}

#[test]
fn array_flatten_distinguishes_null_lists_null_elements_and_flat_lists() {
    let mut frame = must_ok(df! { "id" => [1_i64,2] }, "NULL flatten inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),2,&DataType::Null).into()),"NULL flatten column");
    for input in [frame.clone(),frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input",input);
        let output = execute("SELECT ARRAY_FLATTEN(NULL) AS null_literal, ARRAY_FLATTEN(untyped) AS null_column, ARRAY_FLATTEN(ARRAY[NULL,NULL]) AS null_elements, ARRAY_FLATTEN(LIST_DROP_NULLS(ARRAY[NULL])) AS empty, ARRAY_FLATTEN(ARRAY[CAST(1 AS BIGINT),NULL,2]) AS flat FROM input", &inputs);
        assert_eq!(output.height(),rows);
        for name in ["null_literal","null_column","null_elements","empty"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::Null))); }
        for name in ["null_literal","null_column"] { assert_eq!(named_column(&output,name).null_count(),rows); }
        assert_eq!(named_column(&output,"flat").dtype(),&DataType::List(Box::new(DataType::Int64)));
        for row in 0..rows {
            let list = |name| must_some(must_ok(named_column(&output,name).list(),name).get_as_series(row),"flattened scalar row");
            assert_eq!(list("null_elements").len(),2);
            assert_eq!(list("null_elements").null_count(),2);
            assert_eq!(list("empty").len(),0);
            assert_eq!(must_ok(list("flat").i64(),"flat integers").iter().collect::<Vec<_>>(),[Some(1),None,Some(2)]);
        }
        for source in ["id","TRUE","'text'","DATE '1970-01-01'","missing"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT ARRAY_FLATTEN({source}) FROM input"),&inputs).is_err(),"{source}");
        }
    }
}

#[test]
fn difference_aliases_keep_null_lists_distinct_from_null_elements_and_empty_lists() {
    let mut frame = must_ok(df! { "id" => [1_i64,2,3] }, "difference inputs");
    let lists = Series::new("numbers".into(),vec![Some(Series::new("".into(),[Some(1_i64),Some(4),None,Some(10)])),None,Some(Series::new_empty("".into(),&DataType::Int64))]);
    must_ok(frame.with_column(lists.into()),"difference lists");
    must_ok(frame.with_column(Series::full_null("untyped".into(),3,&DataType::Null).into()),"NULL source");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,2)),"chunked difference input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["LIST_DIFF","ARRAY_DIFF"] {
            for (lag,expected) in [("1",vec![None,Some(3),None,None]),("-1",vec![Some(-3),None,None,None]),("0",vec![Some(0),Some(0),None,Some(0)]),("-9223372036854775808",vec![None;4]),("9223372036854775807",vec![None;4])] {
                let output = execute(&format!("SELECT {function}(numbers,{lag}) AS dynamic, {function}(NULL,{lag}) AS null_literal, {function}(untyped,{lag}) AS null_column, {function}(ARRAY[NULL,NULL],{lag}) AS null_elements FROM input"),&inputs);
                assert_eq!(output.height(),rows);
                assert_eq!(named_column(&output,"dynamic").dtype(),&DataType::List(Box::new(DataType::Int64)));
                for name in ["null_literal","null_column","null_elements"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::Null))); }
                for name in ["null_literal","null_column"] { assert_eq!(named_column(&output,name).null_count(),rows); }
                let lists = must_ok(named_column(&output,"dynamic").list(),"difference output");
                for row in 0..rows {
                    match start + row {
                        0 => { let values = must_some(lists.get_as_series(row),"difference row"); assert_eq!(must_ok(values.i64(),"differences").iter().collect::<Vec<_>>(),expected); }
                        1 => assert!(lists.get_as_series(row).is_none()),
                        _ => assert_eq!(must_some(lists.get_as_series(row),"empty differences").len(),0),
                    }
                    let nulls = must_some(must_ok(named_column(&output,"null_elements").list(),"NULL differences").get_as_series(row),"NULL-element row");
                    assert_eq!(nulls.len(),2);
                    assert_eq!(nulls.null_count(),2);
                }
            }
            for source in ["id","TRUE","'text'","missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({source},1) FROM input"),&inputs).is_err(),"{function}: {source}");
            }
        }
    }
}

#[test]
fn array_compact_reverse_and_slice_aliases_work() {
    let result = execute(
        "SELECT ARRAY_JOIN(ARRAY_REVERSE(ARRAY_COMPACT(ARRAY['a', NULL, 'b'])), '-') AS values, \
                ARRAY_JOIN(ARRAY_SLICE(ARRAY['a', 'b', 'c'], 2, 2), '-') AS middle \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("b-a")
    );
    assert_eq!(
        must_ok(named_column(&result, "middle").get(0), "middle").get_str(),
        Some("b")
    );
}

#[test]
fn array_to_list_roundtrips_a_fixed_width_array() {
    let result = execute(
        "SELECT LIST_JOIN(ARRAY_TO_LIST(LIST_TO_ARRAY(SPLIT('a,b', ','), 2)), '-') AS values \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-b")
    );
}

#[test]
fn list_to_array_returns_an_array_dtype() {
    let result = execute(
        "SELECT LIST_TO_ARRAY(SPLIT('a,b', ','), 2) AS arr FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        named_column(&result, "arr").dtype(),
        &DataType::Array(Box::new(DataType::String), 2)
    );
}

#[test]
fn list_to_array_preserves_nullable_rows_element_types_and_roundtrip_values() {
    let mut frame = must_ok(df! { "text" => [Some("a,b"),None,Some("é,😊")], "id" => [1_i64,2,3] }, "fixed-array inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(), 3, &DataType::Null).into()), "NULL conversion source");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,2)), "chunked fixed-array input");
    for (input, start) in [(frame.clone(),0), (frame.head(Some(1)),0), (frame.head(Some(0)),0), (frame.slice(1,2),1), (chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        let output = execute("SELECT LIST_TO_ARRAY(SPLIT(text, ','), 2) AS strings, LIST_TO_ARRAY(ARRAY[id,NULL],2) AS numbers, LIST_TO_ARRAY(ARRAY[TRUE,NULL],2) AS booleans, LIST_TO_ARRAY(ARRAY[DATE '2026-11-06',NULL],2) AS dates, LIST_TO_ARRAY(ARRAY[NULL,NULL],2) AS null_elements, LIST_TO_ARRAY(NULL,2) AS null_literal, LIST_TO_ARRAY(untyped, CAST(2 AS BIGINT)) AS null_column FROM input", &inputs);
        assert_eq!(output.height(), rows);
        for (name, dtype) in [("strings",DataType::String), ("numbers",DataType::Int64), ("booleans",DataType::Boolean), ("dates",DataType::Date), ("null_elements",DataType::Null), ("null_literal",DataType::Null), ("null_column",DataType::Null)] {
            assert_eq!(named_column(&output, name).dtype(), &DataType::Array(Box::new(dtype),2), "{name}");
        }
        assert_eq!(named_column(&output, "strings").is_null().iter().collect::<Vec<_>>(), [Some(false),Some(true),Some(false)][start..start + rows]);
        assert_eq!(named_column(&output, "null_elements").null_count(), 0);
        for name in ["null_literal", "null_column"] { assert_eq!(named_column(&output, name).null_count(), rows); }
        let roundtrip = execute("SELECT ARRAY_JOIN(ARRAY_TO_LIST(LIST_TO_ARRAY(SPLIT(text, ','),2)), ':') AS strings, ARRAY_TO_LIST(LIST_TO_ARRAY(ARRAY[id,NULL],2)) AS numbers, ARRAY_TO_LIST(LIST_TO_ARRAY(ARRAY[TRUE,NULL],2)) AS booleans, CAST(LIST_FIRST(ARRAY_TO_LIST(LIST_TO_ARRAY(ARRAY[DATE '2026-11-06',NULL],2))) AS VARCHAR) AS day, ARRAY_TO_LIST(LIST_TO_ARRAY(ARRAY[NULL,NULL],2)) AS null_elements, ARRAY_TO_LIST(LIST_TO_ARRAY(NULL,2)) AS null_list FROM input", &inputs);
        assert_eq!(must_ok(named_column(&roundtrip, "strings").str(), "roundtrip strings").iter().collect::<Vec<_>>(), [Some("a:b"),None,Some("é:😊")][start..start + rows]);
        assert_eq!(must_ok(named_column(&roundtrip, "day").str(), "roundtrip dates").iter().collect::<Vec<_>>(), vec![Some("2026-11-06");rows]);
        assert_eq!(named_column(&roundtrip, "null_list").dtype(), &DataType::List(Box::new(DataType::Null)));
        assert_eq!(named_column(&roundtrip, "null_list").null_count(), rows);
        for row in 0..rows {
            let list = |name| must_some(must_ok(named_column(&roundtrip, name).list(), name).get_as_series(row), "roundtrip list row");
            assert_eq!(must_ok(list("numbers").i64(), "roundtrip numbers").iter().collect::<Vec<_>>(), [Some((start + row + 1) as i64),None]);
            assert_eq!(must_ok(list("booleans").bool(), "roundtrip booleans").iter().collect::<Vec<_>>(), [Some(true),None]);
            let nulls = list("null_elements");
            assert_eq!(nulls.len(), 2);
            assert_eq!(nulls.null_count(), 2);
        }
    }
}

#[test]
fn list_to_array_refuses_invalid_widths_sources_and_nonmatching_lengths() {
    let frame = must_ok(df! { "text" => ["a,b"], "id" => [2_i64] }, "invalid fixed-array inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for source in ["NULL", "SPLIT(text, ',')"] {
            for width in ["0", "-1", "1.5", "NULL", "id"] {
                let query = format!("SELECT LIST_TO_ARRAY({source},{width}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
        for source in ["text", "id", "TRUE", "missing"] {
            let query = format!("SELECT LIST_TO_ARRAY({source},2) FROM input");
            assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
        }
    }
    let inputs = single_table("input", frame);
    for source in ["ARRAY[1]", "ARRAY[1,2,3]", "LIST_DROP_NULLS(ARRAY[NULL])"] {
        let query = format!("SELECT LIST_TO_ARRAY({source},2) FROM input");
        assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
    }
}

#[test]
fn array_first_last_and_median_aliases_work() {
    let result = execute(
        "SELECT ARRAY_FIRST(ARRAY['a', 'b']) AS first, \
                ARRAY_LAST(ARRAY['a', 'b']) AS last, \
                ARRAY_MEDIAN(ARRAY[1, 2, 3]) AS median \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "first").get(0), "first").get_str(),
        Some("a")
    );
    assert_eq!(
        must_ok(named_column(&result, "last").get(0), "last").get_str(),
        Some("b")
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "median").get(0), "median")
                .try_extract::<f64>(),
            "extract median"
        ),
        2.0
    );
}

#[test]
fn array_aggregate_aliases_match_list_helpers() {
    let result = execute(
        "SELECT ARRAY_SUM(ARRAY[1, 2, 3]) AS total, \
                ARRAY_AVG(ARRAY[1, 2, 3]) AS average, \
                ARRAY_MIN(ARRAY[1, 2, 3]) AS minimum, \
                ARRAY_MAX(ARRAY[1, 2, 3]) AS maximum \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "total").get(0), "total").try_extract::<i64>(),
            "extract sum"
        ),
        6
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "average").get(0), "average").try_extract::<f64>(),
            "extract average"
        ),
        2.0
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "minimum").get(0), "minimum").try_extract::<i64>(),
            "extract minimum"
        ),
        1
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "maximum").get(0), "maximum").try_extract::<i64>(),
            "extract maximum"
        ),
        3
    );
}

#[test]
fn array_range_preserves_values_across_signed_endpoints_and_direction_boundaries() {
    let frame = must_ok(df! { "n" => [1_i64, 2] }, "scalar range inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for (start, end, step, expected) in [
            (i64::MAX, i64::MIN, i64::MIN, vec![i64::MAX, -1]),
            (i64::MAX, i64::MIN, -i64::MAX, vec![i64::MAX, 0, -i64::MAX]),
            (i64::MAX, i64::MIN + 1, -i64::MAX, vec![i64::MAX, 0]),
            (i64::MIN, i64::MAX, i64::MAX, vec![i64::MIN, -1, i64::MAX - 1]),
            (-1, i64::MAX, i64::MAX, vec![-1, i64::MAX - 1]),
            (-3, 4, 4_294_967_296, vec![-3]), (3, -4, -4_294_967_296, vec![3]),
            (1, i64::MIN, i64::MIN, vec![1, i64::MIN + 1]), (0, i64::MIN, i64::MIN, vec![0]),
            (i64::MAX, i64::MAX - 3, -2, vec![i64::MAX, i64::MAX - 2]),
            (i64::MIN + 3, i64::MIN, -2, vec![i64::MIN + 3, i64::MIN + 1]),
            (5, -5, -3, vec![5, 2, -1, -4]), (5, 5, -1, vec![]), (-5, 5, -1, vec![]),
            (-3, 4, 2, vec![-3, -1, 1, 3])
        ] {
            let output = execute(&format!(
                "SELECT ARRAY_RANGE(CAST('{start}' AS BIGINT), CAST('{end}' AS BIGINT), CAST('{step}' AS BIGINT)) AS result FROM input"
            ), &inputs);
            let lists = must_ok(named_column(&output, "result").list(), "scalar ranges");
            assert_eq!(lists.inner_dtype(), &DataType::Int64);
            assert_eq!(lists.len(), rows);
            assert_eq!(lists.null_count(), 0);
            if rows > 0 {
                let values = must_ok(lists.get_as_series(0).ok_or("missing range row"), "range row");
                assert_eq!(must_ok(values.i64(), "range integers").iter().collect::<Vec<_>>(), expected.into_iter().map(Some).collect::<Vec<_>>());
            }
        }
    }
}

#[test]
fn array_range_retains_dynamic_endpoint_values_nulls_and_empty_schemas() {
    let frame = must_ok(df! {
        "start" => [Some(i64::MAX), Some(i64::MAX), Some(3), None, Some(5)],
        "end" => [Some(i64::MIN), Some(i64::MIN), Some(0), Some(i64::MIN), Some(5)],
        "step" => [Some(i64::MIN), Some(-i64::MAX), Some(-1), Some(i64::MIN), None]
    }, "dynamic range inputs");
    let expected = [Some(vec![i64::MAX, -1]), Some(vec![i64::MAX, 0, -i64::MAX]), Some(vec![3, 2, 1]), None, None];
    for (input, start) in [(frame.clone(), 0), (frame.head(Some(1)), 0), (frame.head(Some(0)), 0), (frame.slice(3, 2), 3)] {
        let rows = input.height();
        let output = execute("SELECT ARRAY_RANGE(start, end, step) AS result FROM input", &single_table("input", input));
        let lists = must_ok(named_column(&output, "result").list(), "dynamic ranges");
        assert_eq!(lists.inner_dtype(), &DataType::Int64);
        assert_eq!(lists.len(), rows);
        for row in 0..rows {
            let actual = lists.get_as_series(row).map(|values| {
                must_ok(values.i64(), "dynamic range integers").iter().collect::<Vec<_>>()
            });
            assert_eq!(actual, expected[start + row].as_ref().map(|values| values.iter().copied().map(Some).collect::<Vec<_>>()));
        }
    }
}

#[test]
fn array_range_rejects_literal_computed_and_column_zero_steps_without_panicking() {
    let frame = must_ok(df! { "zero" => [0_i64, 0] }, "zero range steps");
    let inputs = single_table("input", frame.clone());
    for step in ["0", "1 - 1", "zero", "zero + 0", "CAST(0 AS BIGINT)", "0.5", "FALSE"] {
        let query = format!("SELECT ARRAY_RANGE(1,4,{step}) FROM input");
        assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
    }
    let inputs = single_table("input", frame.head(Some(0)));
    for step in ["0", "1 - 1"] {
        let query = format!("SELECT ARRAY_RANGE(1,4,{step}) FROM input");
        assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
    }
    let output = execute("SELECT ARRAY_RANGE(1,4,zero) AS result FROM input", &inputs);
    let lists = must_ok(named_column(&output, "result").list(), "empty column-step ranges");
    assert_eq!(lists.inner_dtype(), &DataType::Int64);
    assert_eq!(lists.len(), 0);
}

#[test]
fn array_range_builds_integer_lists() {
    let result = execute(
        "SELECT LIST_JOIN(ARRAY_RANGE(1, 4), '-') AS unit, \
                LIST_JOIN(ARRAY_RANGE(1, 6, 2), '-') AS stepped \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "unit").get(0), "unit").get_str(),
        Some("1-2-3")
    );
    assert_eq!(
        must_ok(named_column(&result, "stepped").get(0), "stepped").get_str(),
        Some("1-3-5")
    );
}

#[test]
fn array_repeat_rejects_negative_fractional_counts_before_unsigned_truncation() {
    let frame = must_ok(df! {
        "value" => [Some("x"), None, Some("😊"), Some("")],
        "count64" => [Some(2.0_f64), None, Some(-0.5), Some(0.0)],
        "count32" => [Some(2.0_f32), None, Some(-0.25), Some(0.0)]
    }, "negative repeat counts");
    for input in [frame.clone(), frame.slice(2, 1)] {
        let inputs = single_table("input", input);
        for value in ["value", "NULL"] {
            for count in ["-1", "0 - 1", "-0.5", "0.0 - 0.5", "-1.0 / 2", "-1e-300", "CAST(-0.5 AS REAL)", "count64", "count32", "count64 + 0.0", "CAST(count64 AS REAL)", "CAST(count32 AS DOUBLE)", "'2.9'", "'-0.5'"] {
                let query = format!("SELECT ARRAY_REPEAT({value}, {count}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn array_repeat_preserves_nonnegative_casts_nulls_and_empty_output_schemas() {
    let frame = must_ok(df! {
        "value" => [Some("x"), None, Some(""), Some("😊")],
        "count64" => [Some(2.9_f64), Some(2.0), Some(0.0), None],
        "count32" => [Some(2.9_f32), Some(2.0), Some(0.0), None],
        "n" => [Some(2_i64), Some(2), Some(0), None],
        "count_text" => [Some("2"), Some("2"), Some("0"), None],
        "flag" => [Some(true), Some(true), Some(false), None]
    }, "valid repeat counts");
    let standard = [Some(2_usize), Some(2), Some(0), None];
    for (input, start) in [(frame.clone(), 0), (frame.head(Some(1)), 0), (frame.head(Some(0)), 0), (frame.slice(1, 1), 1)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for (count, lengths) in [
            ("count64", standard), ("count32", standard), ("n", standard), ("count_text", standard),
            ("flag", [Some(1), Some(1), Some(0), None]), ("2", [Some(2); 4]), ("2.9", [Some(2); 4]),
            ("CAST(2.9 AS REAL)", [Some(2); 4]), ("TRUE", [Some(1); 4]), ("FALSE", [Some(0); 4]),
            ("-0.0", [Some(0); 4]), ("CAST(-0.0 AS REAL)", [Some(0); 4]), ("NULL", [None; 4])
        ] {
            let output = execute(&format!("SELECT ARRAY_REPEAT(value, {count}) AS result FROM input"), &inputs);
            let lists = must_ok(named_column(&output, "result").list(), "repeated lists");
            assert_eq!(lists.inner_dtype(), &DataType::String);
            assert_eq!(lists.len(), rows);
            for (row, length) in lengths[start..start + rows].iter().enumerate() {
                match (lists.get_as_series(row), length) {
                    (Some(values), Some(length)) => assert_eq!(
                        must_ok(values.str(), "repeated text").iter().collect::<Vec<_>>(),
                        vec![[Some("x"), None, Some(""), Some("😊")][start + row]; *length], "{count} row {row}"
                    ),
                    (None, None) => {},
                    (actual, expected) => panic!("{count} row {row}: expected length {expected:?}, got {actual:?}"),
                }
            }
        }
    }
}

#[test]
fn array_repeat_validates_only_counts_on_rows_reaching_the_expression() {
    let inputs = single_table("input", must_ok(df! {
        "value" => [Some("x"), Some("invalid"), None, Some("😊")],
        "count" => [Some(2.9_f64), Some(-0.5), None, Some(0.0)]
    }, "filtered repeat counts"));
    let output = execute("SELECT ARRAY_REPEAT(value, count) AS result FROM input WHERE count >= 0", &inputs);
    let lists = must_ok(named_column(&output, "result").list(), "filtered repeated lists");
    assert_eq!(lists.len(), 2);
    let values = must_ok(lists.get_as_series(0).ok_or("missing repeated row"), "repeated row");
    assert_eq!(must_ok(values.str(), "repeated text").iter().collect::<Vec<_>>(), [Some("x"), Some("x")]);
    let empty = must_ok(lists.get_as_series(1).ok_or("missing zero-count row"), "zero-count row");
    assert_eq!(empty.len(), 0);
    let output = execute("SELECT ARRAY_REPEAT(value, count) AS result FROM input WHERE FALSE", &inputs);
    let lists = must_ok(named_column(&output, "result").list(), "filtered-to-empty lists");
    assert_eq!(lists.inner_dtype(), &DataType::String);
    assert_eq!(lists.len(), 0);
}

#[test]
fn array_repeat_builds_a_repeated_list() {
    let result = execute(
        "SELECT LIST_JOIN(ARRAY_REPEAT('x', 3), '-') AS values FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("x-x-x")
    );
}

#[test]
fn list_join_aliases_broadcast_scalar_lists_over_each_separator_row() {
    let frame = must_ok(df! { "sep" => [Some("|"), Some(""), None, Some("•")] }, "per-row join separators");
    for input in [frame.clone(), frame.head(Some(1)), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["LIST_JOIN", "ARRAY_JOIN"] {
            let skips_nulls = function == "ARRAY_JOIN";
            for (arguments, expected) in [
                ("ARRAY[1,2], sep", vec![Some("1|2"), Some("12"), None, Some("1•2")]),
                ("ARRAY[1,NULL,3], sep", if skips_nulls { vec![Some("1|3"), Some("13"), None, Some("1•3")] } else { vec![None; 4] }),
                ("ARRAY[1,NULL,3], sep, 'x'", vec![Some("1|x|3"), Some("1x3"), None, Some("1•x•3")]),
                ("LIST_DROP_NULLS(ARRAY[NULL]), sep", vec![Some(""), Some(""), None, Some("")]),
                ("NULL, sep", vec![None; 4])
            ] {
                let output = execute(&format!("SELECT {function}({arguments}) AS result FROM texts"), &inputs);
                assert_eq!(must_ok(named_column(&output, "result").str(), "joined values").iter().collect::<Vec<_>>(), expected[..rows], "{function}({arguments})");
            }
        }
    }
}

#[test]
fn list_join_aliases_preserve_null_element_policy_and_nullable_string_schemas() {
    let mut frame = must_ok(df! {
        "text" => [Some("a,b"), Some(""), None, Some("😊")],
        "sep" => [Some("|"), Some(""), None, Some("•")]
    }, "list join inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed join source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["LIST_JOIN", "ARRAY_JOIN"] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ','), sep) AS dynamic, {function}(ARRAY[1,NULL,3], ':') AS defaults, \
                 {function}(ARRAY[1,NULL,3], ':', 'x') AS replacement, {function}(ARRAY[1,NULL,3], ':', 0) AS numeric_replacement, \
                 {function}(ARRAY[1,NULL,3], ':', TRUE) AS boolean_replacement, {function}(ARRAY[1,NULL,3], ':', NULL) AS null_replacement, \
                 {function}(LIST_DROP_NULLS(ARRAY[NULL]), ':') AS empty, {function}(ARRAY[NULL], ':') AS null_element, \
                 {function}(NULL, ':') AS null_literal, {function}(untyped, ':') AS null_column, \
                 {function}(ARRAY[1,2], NULL) AS null_separator, {function}(ARRAY[1,2], untyped) AS null_separator_column, \
                 {function}(NULL, NULL, 'x') AS both_null, {function}(untyped, ':', 'x') AS null_source_with_replacement, \
                 {function}(ARRAY[1,NULL,3], NULL, 'x') AS null_separator_with_replacement FROM texts"
            ), &inputs);
            let skips_nulls = function == "ARRAY_JOIN";
            for (name, expected) in [
                ("dynamic", vec![Some("a|b"), Some(""), None, Some("😊")]),
                ("defaults", vec![if skips_nulls { Some("1:3") } else { None }; 4]),
                ("replacement", vec![Some("1:x:3"); 4]), ("numeric_replacement", vec![Some("1:0:3"); 4]),
                ("boolean_replacement", vec![Some("1:true:3"); 4]), ("null_replacement", vec![Some("1:3"); 4]),
                ("empty", vec![Some(""); 4]), ("null_element", vec![if skips_nulls { Some("") } else { None }; 4]),
                ("null_literal", vec![None; 4]), ("null_column", vec![None; 4]), ("null_separator", vec![None; 4]),
                ("null_separator_column", vec![None; 4]), ("both_null", vec![None; 4]),
                ("null_source_with_replacement", vec![None; 4]), ("null_separator_with_replacement", vec![None; 4])
            ] {
                assert_eq!(must_ok(named_column(&output, name).str(), name).iter().collect::<Vec<_>>(), expected[..rows], "{function}: {name}");
            }
        }
    }
}

#[test]
fn list_join_aliases_preserve_type_and_binding_errors() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "list join error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["LIST_JOIN", "ARRAY_JOIN"] {
            for arguments in ["text, NULL", "n, ':'", "NULL, n", "ARRAY[1], TRUE", "ARRAY[1], DATE '1970-01-03'", "missing, NULL", "NULL, missing"] {
                let query = format!("SELECT {function}({arguments}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn array_join_filters_nulls_without_a_replacement() {
    let result = execute(
        "SELECT ARRAY_JOIN(ARRAY['a', NULL, 'b'], '-') AS values FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-b")
    );
}

#[test]
fn list_join_replaces_nulls_with_a_third_argument() {
    let result = execute(
        "SELECT LIST_JOIN(ARRAY['a', NULL, 'b'], '-', 'x') AS values FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-x-b")
    );
}

#[test]
fn array_sort_accepts_a_literal_descending_flag() {
    let result = execute(
        "SELECT ARRAY_JOIN(ARRAY_SORT(ARRAY['b', 'a'], TRUE), '-') AS descending, \
                ARRAY_JOIN(ARRAY_SORT(ARRAY['b', 'a']), '-') AS ascending \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "descending").get(0), "descending").get_str(),
        Some("b-a")
    );
    assert_eq!(
        must_ok(named_column(&result, "ascending").get(0), "ascending").get_str(),
        Some("a-b")
    );
}

#[test]
fn conversion_helpers_accept_a_format() {
    let result = execute(
        "SELECT DATE_DIFF(TO_DATE('15/05/2024', '%d/%m/%Y'), DATE '2024-05-15') AS parsed_date, \
                STRFTIME(TO_DATETIME('15/05/2024', '%d/%m/%Y'), '%Y-%m-%d') AS parsed_datetime, \
                STRFTIME(TO_TIMESTAMP('15/05/2024', '%d/%m/%Y'), '%Y-%m-%d') AS parsed_timestamp \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "parsed_date").get(0), "parsed_date")
                .try_extract::<i64>(),
            "extract parsed date difference"
        ),
        0
    );
    assert_eq!(
        must_ok(
            named_column(&result, "parsed_datetime").get(0),
            "parsed_datetime"
        )
        .get_str(),
        Some("2024-05-15")
    );
    assert_eq!(
        must_ok(
            named_column(&result, "parsed_timestamp").get(0),
            "parsed_timestamp"
        )
        .get_str(),
        Some("2024-05-15")
    );
}

#[test]
fn strptime_parses_with_a_format() {
    let result = execute(
        "SELECT STRFTIME(STRPTIME('2024-05-15', '%Y-%m-%d'), '%Y-%m-%d') AS roundtrip \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "roundtrip").get(0), "roundtrip").get_str(),
        Some("2024-05-15")
    );
}

#[test]
fn cbrt_returns_cube_roots() {
    let result = execute(
        "SELECT CBRT(27) AS positive, CBRT(-8) AS negative FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("positive", 3.0), ("negative", -2.0)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<f64>(),
                "extract cube root"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn reciprocal_trig_helpers_evaluate() {
    let result = execute(
        "SELECT COT(PI() / 4) AS cot, SEC(0) AS sec, CSC(PI() / 2) AS csc FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("cot", 1.0), ("sec", 1.0), ("csc", 1.0)] {
        let value = must_ok(
            must_ok(named_column(&result, column).get(0), column).try_extract::<f64>(),
            "extract reciprocal trig value",
        );
        assert!(
            (value - expected).abs() < 1e-12,
            "unexpected value for {column}: {value}"
        );
    }
}

#[test]
fn hyperbolic_helpers_evaluate() {
    let result = execute(
        "SELECT SINH(0) AS sinh_zero, COSH(0) AS cosh_zero, TANH(0) AS tanh_zero FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("sinh_zero", 0.0), ("cosh_zero", 1.0), ("tanh_zero", 0.0)] {
        let value = must_ok(
            must_ok(named_column(&result, column).get(0), column).try_extract::<f64>(),
            "extract hyperbolic value",
        );
        assert!(
            (value - expected).abs() < 1e-12,
            "unexpected value for {column}: {value}"
        );
    }
}

#[test]
fn trigonometric_helpers_evaluate() {
    let result = execute(
        "SELECT SIN(0) AS sin_zero, COS(0) AS cos_zero, TAN(0) AS tan_zero, ATAN(1) AS atan_one FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("sin_zero", 0.0),
        ("cos_zero", 1.0),
        ("tan_zero", 0.0),
    ] {
        let value = must_ok(
            must_ok(named_column(&result, column).get(0), column).try_extract::<f64>(),
            "extract trig value",
        );
        assert!(
            (value - expected).abs() < 1e-12,
            "unexpected value for {column}: {value}"
        );
    }
    let atan_one = must_ok(
        must_ok(named_column(&result, "atan_one").get(0), "atan_one")
            .try_extract::<f64>(),
        "extract atan",
    );
    assert!((atan_one - std::f64::consts::FRAC_PI_4).abs() < 1e-12);
}

#[test]
fn log_accepts_a_base_argument() {
    let result = execute(
        "SELECT LOG(10, 100) AS base_ten, LOG(2, 8) AS base_two FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("base_ten", 2.0), ("base_two", 3.0)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<f64>(),
                "extract logarithm"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn angle_conversions_roundtrip() {
    let result = execute(
        "SELECT DEGREES(PI()) AS degrees, RADIANS(180) AS radians FROM employees LIMIT 1",
        &tables(),
    );
    let degrees = must_ok(
        must_ok(named_column(&result, "degrees").get(0), "degrees").try_extract::<f64>(),
        "extract degrees",
    );
    assert!((degrees - 180.0).abs() < 1e-12);
    let radians = must_ok(
        must_ok(named_column(&result, "radians").get(0), "radians").try_extract::<f64>(),
        "extract radians",
    );
    assert!((radians - std::f64::consts::PI).abs() < 1e-12);
}

#[test]
fn mod_returns_the_remainder() {
    let result = execute(
        "SELECT MOD(7, 3) AS positive, MOD(-7, 3) AS negative FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "positive").get(0), "positive")
                .try_extract::<i64>(),
            "extract positive remainder"
        ),
        1
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "negative").get(0), "negative")
                .try_extract::<i64>(),
            "extract negative remainder"
        ),
        2
    );
}

#[test]
fn binary_log_preserves_scalar_broadcasting_and_nullable_float_outputs() {
    let frame = must_ok(df! {
        "base" => [Some(2.0_f64), Some(4.0), Some(8.0), None],
        "value" => [Some(8.0_f64), Some(16.0), None, Some(8.0)],
    }, "binary logarithm inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("logarithms", input);
        let output = execute(
            "SELECT LOG(base,value) AS paired, LOG(2,value) AS scalar_base, LOG(base,8) AS scalar_value, \
             LOG(NULL,value) AS null_base, LOG(base,NULL) AS null_value FROM logarithms",
            &inputs,
        );
        for (name, expected) in [
            ("paired", [Some(3.0), Some(2.0), None, None]),
            ("scalar_base", [Some(3.0), Some(4.0), None, Some(3.0)]),
            ("scalar_value", [Some(3.0), Some(1.5), Some(1.0), None]),
            ("null_base", [None; 4]), ("null_value", [None; 4]),
        ] {
            let actual = must_ok(named_column(&output, name).f64(), name).iter().collect::<Vec<_>>();
            assert_eq!(actual.len(), rows, "{name}");
            for (actual, expected) in actual.into_iter().zip(expected[..rows].iter().copied()) {
                match (actual, expected) {
                    (Some(actual), Some(expected)) => assert!((actual - expected).abs() < 1e-12, "{name}: {actual}"),
                    _ => assert_eq!(actual, expected, "{name}"),
                }
            }
        }
        let aggregate = execute("SELECT LOG(MIN(base), SUM(value)) AS result FROM logarithms", &inputs);
        let actual = must_ok(named_column(&aggregate, "result").f64(), "aggregate logarithm").get(0);
        if rows == 0 {
            assert_eq!(actual, None);
        } else {
            let value = must_ok(must_ok(named_column(&aggregate, "result").get(0), "aggregate result").try_extract::<f64>(), "aggregate logarithm");
            assert!((value - 5.0).abs() < 1e-12);
        }
    }
}

#[test]
fn binary_log_keeps_ieee_domain_results_and_text_coercion() {
    let inputs = single_table("logarithms", must_ok(df! {
        "base" => [1.0_f64, 2.0, 1.0, -2.0, 0.0],
        "value" => [8.0_f64, 0.0, 1.0, 8.0, 8.0],
    }, "logarithm IEEE inputs"));
    let output = execute("SELECT LOG(base,value) AS result, LOG(' 2 ',' 8 ') AS trimmed FROM logarithms", &inputs);
    let results = must_ok(named_column(&output, "result").f64(), "IEEE results");
    assert_eq!(results.get(0), Some(f64::INFINITY));
    assert_eq!(results.get(1), Some(f64::NEG_INFINITY));
    for index in [2, 3] {
        let value = must_ok(must_ok(named_column(&output, "result").get(index), "NaN row").try_extract::<f64>(), "NaN result");
        assert!(value.is_nan(), "row {index} must be NaN, not NULL or a finite value");
    }
    let negative_zero = must_ok(must_ok(named_column(&output, "result").get(4), "negative zero").try_extract::<f64>(), "negative zero");
    assert_eq!(negative_zero.to_bits(), (-0.0_f64).to_bits());
    let trimmed = must_ok(must_ok(named_column(&output, "trimmed").get(0), "trimmed text").try_extract::<f64>(), "trimmed text");
    assert!((trimmed - 3.0).abs() < 1e-12);
}

#[test]
fn trunc_removes_decimals_toward_zero() {
    let result = execute(
        "SELECT TRUNC(3.789, 2) AS positive, TRUNC(-3.789, 2) AS negative FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("positive", 3.78), ("negative", -3.78)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<f64>(),
                "extract trunc"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn sign_propagates_null_and_failed_numeric_casts_without_losing_real_zero() {
    let frame = must_ok(polars::df! {
        "integer" => [Some(7_i64), Some(-7), Some(0), None],
        "fraction" => [Some(1.25_f64), Some(-1.25), Some(0.0), None],
        "text" => [Some(" 7 "), Some("-7"), Some("bad"), None],
        "boolean" => [Some(true), Some(false), None, Some(false)],
        "missing" => [None::<i64>; 4]
    }, "nullable sign inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let expected_rows = input.height();
        let tables = std::collections::HashMap::from([("numbers".to_string(), input)]);
        for (argument, expected) in [
            ("integer", [Some(1), Some(-1), Some(0), None]),
            ("fraction", [Some(1), Some(-1), Some(0), None]),
            ("text", [Some(1), Some(-1), None, None]),
            ("boolean", [Some(1), Some(0), None, Some(0)]),
            ("missing", [None; 4]),
            ("NULL", [None; 4]),
            ("''", [None; 4]),
        ] {
            let query = format!("SELECT SIGN({argument}) AS result FROM numbers");
            let result = execute(&query, &tables);
            let column = named_column(&result, "result");
            assert!(column.dtype().is_integer(), "{query}");
            let wide = must_ok(column.cast(&polars::prelude::DataType::Int64), &query);
            let values: Vec<_> = must_ok(wide.i64(), &query).iter().collect();
            assert_eq!(values, expected[..expected_rows], "{query}");
        }
    }
}

#[test]
fn exp_accepts_null_typed_exponents_and_preserves_projection_shape() {
    let frame = must_ok(DataFrame::new(3, vec![
        polars::prelude::Column::full_null("untyped".into(), 3, &DataType::Null),
    ]), "Null-typed exponential input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t", input);
        for expression in ["EXP(NULL)", "EXP(untyped)", "EXP(CAST(NULL AS DOUBLE))", "EXP(CASE WHEN untyped IS NULL THEN NULL ELSE NULL END)", "EXP(COALESCE(NULL, NULL))", "EXP(NULL) + 1"] {
            let query = format!("SELECT {expression} AS result FROM t");
            let result = execute(&query, &inputs);
            let values: Vec<_> = must_ok(named_column(&result, "result").f64(), &query).iter().collect();
            assert_eq!(values, vec![None; rows], "{query}");
        }
        let result = execute("SELECT COALESCE(EXP(NULL), 3.0) AS result FROM t", &inputs);
        let values: Vec<_> = must_ok(named_column(&result, "result").f64(), "numeric fallback").iter().collect();
        assert_eq!(values, vec![Some(3.0); rows]);
    }
}

#[test]
fn nullable_exp_keeps_nonnumeric_and_missing_operand_errors() {
    let frame = must_ok(df!("text" => [Some("1"), Some("bad"), None]), "invalid exponent input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("t", input);
        for argument in ["text", "TRUE", "DATE '1970-01-02'", "TIMESTAMP '1970-01-01 00:00:00.000001'"] {
            let query = format!("SELECT EXP({argument}) FROM t");
            assert!(matches!(execute_err(&query, &inputs), seaglass_sql::ExpressionError::EvaluationError(_)), "{query}");
        }
        let error = execute_err("SELECT EXP(missing) FROM t", &inputs);
        assert!(matches!(error, seaglass_sql::ExpressionError::ColumnNotFound(_) | seaglass_sql::ExpressionError::EvaluationError(_)));
    }
}

#[test]
fn sign_exp_and_pi_work() {
    let result = execute(
        "SELECT SIGN(-5) AS sign, EXP(0) AS exp_zero, PI() AS pi FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "sign").get(0), "sign").try_extract::<i64>(),
            "extract sign"
        ),
        -1
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "exp_zero").get(0), "exp_zero")
                .try_extract::<f64>(),
            "extract exp"
        ),
        1.0
    );
    let pi = must_ok(
        must_ok(named_column(&result, "pi").get(0), "pi").try_extract::<f64>(),
        "extract pi",
    );
    assert!((pi - std::f64::consts::PI).abs() < 1e-12);
}

#[test]
fn byte_and_bit_lengths_count_bytes() {
    let result = execute(
        "SELECT OCTET_LENGTH('é') AS octets, \
                BYTE_LENGTH('é') AS bytes, \
                BIT_LENGTH('a') AS bits \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("octets", 2), ("bytes", 2), ("bits", 8)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract byte length"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn case_and_length_aliases_work() {
    let result = execute(
        "SELECT UCASE('abc') AS upper_alias, LCASE('ABC') AS lower_alias, \
                CHARACTER_LENGTH('abc') AS char_length \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "upper_alias").get(0), "upper_alias").get_str(),
        Some("ABC")
    );
    assert_eq!(
        must_ok(named_column(&result, "lower_alias").get(0), "lower_alias").get_str(),
        Some("abc")
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "char_length").get(0), "char_length")
                .try_extract::<i64>(),
            "extract character length"
        ),
        3
    );
}

#[test]
fn regexp_extract_all_alias_returns_all_matches() {
    let result = execute(
        "SELECT LIST_JOIN(REGEXP_EXTRACT_ALL('a1b22', '[0-9]+'), '-') AS values \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("1-22")
    );
}

#[test]
fn bool_constant_aggregates_return_null_over_empty_input() {
    let inputs = single_table("t", must_ok(df! { "x" => [1_i64, 2] }, "boolean aggregate rows"));
    for filter in ["", " WHERE 1 = 0"] {
        let result = execute(&format!(
            "SELECT BOOL_AND(TRUE) AS literal_all, BOOL_OR(FALSE) AS literal_any, \
             BOOL_AND(NULL IS NULL) AS computed_all, BOOL_OR(1 BETWEEN 2 AND 3) AS computed_any, \
             BOOL_AND(NULL) AS missing_all, BOOL_OR(NULL) AS missing_any FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1, "whole-table boolean aggregates emit one row");
        for (name, value) in [("literal_all", true), ("literal_any", false), ("computed_all", true), ("computed_any", false)] {
            let expected = if filter.is_empty() { AnyValue::Boolean(value) } else { AnyValue::Null };
            assert_eq!(must_ok(named_column(&result, name).get(0), "boolean aggregate"), expected);
        }
        for name in ["missing_all", "missing_any"] {
            assert_eq!(must_ok(named_column(&result, name).get(0), "null boolean aggregate"), AnyValue::Null);
        }
    }
}

#[test]
fn bool_aggregates_return_null_without_any_value() {
    let tables = single_table(
        "bools",
        must_ok(
            df! { "v" => [Some(true), None] },
            "build nullable boolean dataframe",
        ),
    );
    let result = execute(
        "SELECT BOOL_AND(v) AS all_true, BOOL_OR(v) AS any_true FROM bools",
        &tables,
    );
    assert!(matches!(
        must_ok(named_column(&result, "all_true").get(0), "all_true"),
        AnyValue::Boolean(true)
    ));
    assert!(matches!(
        must_ok(named_column(&result, "any_true").get(0), "any_true"),
        AnyValue::Boolean(true)
    ));

    for sql in [
        "SELECT BOOL_AND(v) AS all_true, BOOL_OR(v) AS any_true FROM bools WHERE v IS NULL",
        "SELECT BOOL_AND(v) AS all_true, BOOL_OR(v) AS any_true FROM bools WHERE 1 = 0",
    ] {
        let result = execute(sql, &tables);
        assert!(matches!(
            must_ok(named_column(&result, "all_true").get(0), "empty all_true"),
            AnyValue::Null
        ));
        assert!(matches!(
            must_ok(named_column(&result, "any_true").get(0), "empty any_true"),
            AnyValue::Null
        ));
    }
}

#[test]
fn percentile_and_quartile_honor_distinct() {
    let tables = single_table(
        "numbers",
        must_ok(df! { "v" => [1_i64, 1, 2] }, "build percentile dataframe"),
    );
    let result = execute(
        "SELECT PERCENTILE(DISTINCT v, 0.5) AS distinct_median, \
                PERCENTILE(v, 0.5) AS raw_median, \
                QUARTILE(DISTINCT v, 2) AS distinct_quartile \
         FROM numbers",
        &tables,
    );
    let distinct_median = must_some(
        must_ok(named_column(&result, "distinct_median").f64(), "distinct median").get(0),
        "distinct median value",
    );
    let raw_median = must_some(
        must_ok(named_column(&result, "raw_median").f64(), "raw median").get(0),
        "raw median value",
    );
    let distinct_quartile = must_some(
        must_ok(named_column(&result, "distinct_quartile").f64(), "distinct quartile").get(0),
        "distinct quartile value",
    );
    assert_eq!(distinct_median, 1.5);
    assert_eq!(raw_median, 1.0);
    assert_eq!(distinct_quartile, 1.5);
}

#[test]
fn additional_aggregate_helpers_work() {
    let result = execute(
        "SELECT ANY_VALUE(name) AS one, \
                GROUP_CONCAT(name) AS joined, \
                GROUP_CONCAT(name, '|') AS piped, \
                BOOL_AND(salary > 0) AS all_positive, \
                BOOL_OR(name = 'Alice') AS has_alice, \
                COUNT_IF(salary > 90000) AS high_earners \
         FROM employees",
        &tables(),
    );
    assert_eq!(result.height(), 1, "whole-table aggregate helpers emit one row");
    let one = column_string_values(&result, "one");
    let joined = column_string_values(&result, "joined");
    let piped = column_string_values(&result, "piped");
    assert!(["Alice", "Bob", "Carol", "Dave", "Eve"]
        .iter().any(|name| *name == one[0]));
    assert_eq!(joined[0], "Alice,Bob,Carol,Dave,Eve");
    assert_eq!(piped[0], "Alice|Bob|Carol|Dave|Eve");
    assert!(matches!(
        must_ok(named_column(&result, "all_positive").get(0), "bool_and"),
        AnyValue::Boolean(true)
    ));
    assert!(matches!(
        must_ok(named_column(&result, "has_alice").get(0), "bool_or"),
        AnyValue::Boolean(true)
    ));
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "high_earners").get(0), "count_if").try_extract::<i64>(),
            "extract count_if"
        ),
        2
    );
}

#[test]
fn any_value_uses_input_cardinality_for_scalar_operands() {
    let inputs = single_table("t", must_ok(df! {
        "value" => [Some(7_i64), None, Some(9)],
    }, "ANY_VALUE input"));
    for (filter, has_rows) in [
        ("", true),
        (" WHERE 1 = 0", false),
        (" WHERE value IS NULL", true),
    ] {
        let result = execute(&format!(
            "SELECT ANY_VALUE(42) AS number, ANY_VALUE(UPPER('x')) AS text, \
             ANY_VALUE(DISTINCT 'x') AS distinct_text, ANY_VALUE(value) AS column_value, \
             ANY_VALUE(DATE '2024-01-02') AS day, ANY_VALUE(NULL) AS untyped_null, \
             ANY_VALUE(CAST(NULL AS BIGINT)) AS typed_null FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1);
        let number = must_ok(named_column(&result, "number").get(0), "number");
        if has_rows {
            assert_eq!(must_ok(number.try_extract::<i64>(), "number"), 42);
        } else {
            assert!(number.is_null());
        }
        assert_eq!(column_optional_string_values(&result, "text"),
            vec![has_rows.then_some("X")]);
        assert_eq!(column_optional_string_values(&result, "distinct_text"),
            vec![has_rows.then_some("x")]);
        let column = must_ok(named_column(&result, "column_value").get(0), "column");
        let selected = if column.is_null() {
            None
        } else {
            Some(must_ok(column.try_extract::<i64>(), "column"))
        };
        if filter.is_empty() {
            assert!([Some(7_i64), None, Some(9)].contains(&selected));
        } else {
            assert_eq!(selected, None);
        }
        assert_eq!(named_column(&result, "day").dtype(), &DataType::Date);
        let day = must_ok(named_column(&result, "day").cast(&DataType::String), "date text");
        assert_eq!(must_ok(day.str(), "date strings").get(0),
            has_rows.then_some("2024-01-02"));
        for name in ["untyped_null", "typed_null"] {
            assert!(must_ok(named_column(&result, name).get(0), name).is_null());
        }
        assert_eq!(named_column(&result, "typed_null").dtype(), &DataType::Int64);
    }
}

#[test]
fn count_if_counts_constant_predicates_per_input_row() {
    let inputs = single_table("predicates", must_ok(df! {
        "grp" => ["a", "b", "a", "c"],
        "flag" => [Some(true), Some(false), None, None],
        "label" => ["first", "second", "third", "fourth"],
    }, "COUNT_IF input rows"));
    for (filter, expected) in [
        ("", [Some(4_i64), Some(0), None, Some(1)]),
        (" WHERE 1 = 0", [None, None, None, None]),
    ] {
        let result = execute(&format!(
            "SELECT COUNT_IF(TRUE) AS yes, COUNT_IF(FALSE) AS no, COUNT_IF(NULL) AS missing, \
             COUNT_IF(flag) AS matched FROM predicates{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1, "whole-table COUNT_IF emits one aggregate row");
        for (name, expected) in ["yes", "no", "missing", "matched"].into_iter().zip(expected) {
            assert_eq!(column_optional_i64_values(&result, name), [expected], "{name}, {filter}");
        }
    }
    let grouped = execute(
        "SELECT grp, COUNT_IF(TRUE) AS total, COUNT_IF(flag) AS matched, GROUP_CONCAT(label, '|') AS labels \
         FROM predicates GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), ["a", "b", "c"]);
    assert_eq!(column_i64_values(&grouped, "total"), [2, 1, 1]);
    assert_eq!(column_optional_i64_values(&grouped, "matched"), [Some(1), Some(0), None]);
    assert_eq!(column_string_values(&grouped, "labels"), ["first|third", "second", "fourth"]);
}

#[test]
fn count_if_counts_truthy_numeric_rows_not_numeric_sums() {
    let inputs = single_table("t", must_ok(df! {
        "integer" => [Some(2_i64), Some(-1), Some(0), None],
        "fraction" => [Some(0.5_f64), Some(-0.5), Some(0.0), None],
        "large" => [Some(i64::MAX), Some(i64::MAX), None, None],
        "grp" => ["a", "a", "b", "b"],
    }, "numeric predicate rows"));
    for (filter, expected) in [
        ("", [Some(2_i64), Some(2), Some(2), Some(4), Some(4), Some(4), Some(0), None]),
        (" WHERE 1=0", [None; 8]),
    ] {
        let query = format!("SELECT COUNT_IF(integer) AS integers, COUNT_IF(fraction) AS fractions, COUNT_IF(large) AS wide, COUNT_IF(2) AS positive, COUNT_IF(-1) AS negative, COUNT_IF(0.5) AS small, COUNT_IF(0) AS zero, COUNT_IF(NULL) AS missing FROM t{filter}");
        let result = execute(&query, &inputs);
        for (name, expected) in ["integers", "fractions", "wide", "positive", "negative", "small", "zero", "missing"].into_iter().zip(expected) {
            assert_eq!(column_optional_i64_values(&result, name), [expected], "{name}, {filter}");
        }
        let grouped = execute(&format!("SELECT grp, COUNT_IF(integer) AS integers, COUNT_IF(fraction) AS fractions, COUNT_IF(-1) AS constants FROM t{filter} GROUP BY grp ORDER BY grp"), &inputs);
        for name in ["integers", "fractions"] {
            assert_eq!(column_optional_i64_values(&grouped, name), if filter.is_empty() { vec![Some(2), Some(0)] } else { vec![] }, "{name}, {filter}");
        }
        assert_eq!(column_optional_i64_values(&grouped, "constants"), if filter.is_empty() { vec![Some(2), Some(2)] } else { vec![] });
    }
}

#[test]
fn count_if_rejects_nonnumeric_nonboolean_inputs_even_without_rows() {
    let inputs = single_table("t", must_ok(df!("text" => [Some("1"), Some("true"), None]), "invalid predicate rows"));
    for filter in ["", " WHERE 1=0"] {
        for argument in ["text", "DATE '2026-01-02'", "TIMESTAMP '2026-01-02 03:04:05'"] {
            let query = format!("SELECT COUNT_IF({argument}) FROM t{filter}");
            assert!(matches!(execute_err(&query, &inputs), seaglass_sql::ExpressionError::EvaluationError(_)), "{query}");
        }
    }
}

#[test]
fn constant_predicate_syntax_counts_each_input_row() {
    let inputs = single_table("t", must_ok(df! { "x" => [Some(1_i64), Some(3), None] }, "predicate rows"));
    for filter in ["", " WHERE 1 = 0"] {
        let result = execute(&format!(
            "SELECT COUNT_IF(NULL IS NULL) AS null_test, COUNT_IF(1 BETWEEN 0 AND 2) AS range_test, \
             COUNT_IF(1 IN (1, 2)) AS list_test, COUNT_IF('abc' LIKE 'a%') AS pattern_test, \
             COUNT_IF(NULL IS NOT DISTINCT FROM NULL) AS distinct_test, \
             COUNT_IF(x IS NULL) AS missing, COUNT_IF(x BETWEEN 0 AND 2) AS dependent FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1, "whole-table predicates emit one aggregate row");
        let constant = if filter.is_empty() { Some(3_i64) } else { None };
        for name in ["null_test", "range_test", "list_test", "pattern_test", "distinct_test"] {
            assert_eq!(column_optional_i64_values(&result, name), [constant], "{name}, {filter}");
        }
        let dependent = if filter.is_empty() { Some(1_i64) } else { None };
        for name in ["missing", "dependent"] {
            assert_eq!(column_optional_i64_values(&result, name), [dependent], "{name}, {filter}");
        }
    }
}

#[test]
fn constant_scalar_syntax_accumulates_once_per_input_row() {
    let inputs = single_table("t", must_ok(df! {
        "start_at" => [1_i64, 6, 2], "grp" => ["a", "b", "a"],
    }, "scalar aggregate rows"));
    let result = execute(
        "SELECT SUM(EXTRACT(YEAR FROM DATE '2024-01-01')) AS years, \
         SUM(LENGTH(SUBSTRING('abcdef' FROM 2 FOR 3))) AS slices, \
         SUM(LENGTH(TRIM(BOTH ' ' FROM ' ab '))) AS trimmed, \
         SUM(LENGTH(OVERLAY('abc' PLACING 'Z' FROM 2))) AS overlaid, \
         SUM(POSITION('b' IN 'abc')) AS positions, SUM(CARDINALITY(ARRAY[1, 2])) AS arrays, \
         SUM(TRY_CAST('4' AS INT)) AS cast_value, SUM(FLOOR(1.8)) AS floors, \
         SUM(LENGTH(SUBSTRING('abcdef' FROM start_at FOR 2))) AS dependent FROM t",
        &inputs,
    );
    assert_eq!(result.height(), 1, "scalar and dependent sums stay aggregated");
    for (name, expected) in [
        ("years", 6072.0_f64), ("slices", 9.0), ("trimmed", 6.0), ("overlaid", 9.0),
        ("positions", 6.0), ("arrays", 6.0), ("cast_value", 12.0), ("floors", 3.0), ("dependent", 5.0),
    ] {
        let value = must_ok(named_column(&result, name).get(0), "scalar sum");
        assert_eq!(must_ok(value.try_extract::<f64>(), "numeric scalar sum"), expected, "{name}");
    }
    let window = execute(
        "SELECT SUM(EXTRACT(YEAR FROM DATE '2024-01-01')) OVER (PARTITION BY grp) AS years FROM t",
        &inputs,
    );
    assert_eq!(column_i64_values(&window, "years"), [4048, 2024, 4048]);
}

#[test]
fn current_time_functions_honor_precision() {
    let now = must_ok(
        chrono::DateTime::parse_from_rfc3339("2026-04-29T12:34:56.123456789Z"),
        "parse fixed timestamp",
    )
    .with_timezone(&chrono::Utc);
    let result = must_ok(
        seaglass_sql::engine::statement_translator::execute_at(
            "SELECT CURRENT_TIMESTAMP(3) AS ts, CURRENT_TIME(0) AS t FROM employees LIMIT 1",
            &tables(),
            now,
        ),
        "execute current time functions",
    );
    match must_ok(named_column(&result, "ts").get(0), "timestamp value") {
        AnyValue::Datetime(value, _, _) | AnyValue::DatetimeOwned(value, _, _) => {
            assert_eq!(value % 1_000_000, 0, "millisecond precision");
        }
        other => panic!("expected datetime, got {other:?}"),
    }
    match must_ok(named_column(&result, "t").get(0), "time value") {
        AnyValue::Time(value) => {
            assert_eq!(value % 1_000_000_000, 0, "whole seconds");
        }
        other => panic!("expected time, got {other:?}"),
    }
}

#[test]
fn overlay_replaces_inside_text() {
    let result = execute(
        "SELECT OVERLAY('abcdef' PLACING 'XY' FROM 2 FOR 3) AS fixed, \
                OVERLAY('abcdef' PLACING 'XY' FROM 2) AS default_length, \
                OVERLAY(name PLACING 'X' FROM 2 FOR 2) AS column_input \
         FROM employees WHERE name = 'Alice'",
        &tables(),
    );
    let fixed = column_string_values(&result, "fixed");
    let default_length = column_string_values(&result, "default_length");
    let column_input = column_string_values(&result, "column_input");
    assert_eq!(fixed[0], "aXYef");
    assert_eq!(default_length[0], "aXYdef");
    assert_eq!(column_input[0], "AXce");
}

#[test]
fn overlay_rejects_negative_lengths_and_preserves_zero_and_null() {
    let negative = single_table("lengths", must_ok(df! { "length" => [0_i64, -1] }, "overlay lengths"));
    for sql in [
        "SELECT OVERLAY('abcdef' PLACING 'X' FROM 3 FOR -1) FROM lengths",
        "SELECT OVERLAY('abcdef' PLACING 'X' FROM 3 FOR length) FROM lengths",
    ] {
        let error = execute_err(sql, &negative);
        assert!(error.to_string().contains("OVERLAY length must be non-negative"), "{error}");
    }
    let inputs = single_table("texts", must_ok(df! {
        "text" => ["abcdef", "é🙂abc", "abcdef"],
        "length" => [Some(0_i64), Some(2), None],
    }, "nullable overlay lengths"));
    let result = execute("SELECT OVERLAY(text PLACING 'X' FROM 3 FOR length) AS replaced FROM texts", &inputs);
    assert_eq!(column_optional_string_values(&result, "replaced"), [Some("abXcdef"), Some("é🙂Xc"), None]);
}

#[test]
fn overlay_large_positive_bounds_do_not_duplicate_text() {
    let inputs = single_table("texts", must_ok(df! {
        "text" => ["abcdef", "abcdef", "abcdef", "é🙂abc", "abcdef"],
        "start" => [Some(3_i64), Some(i64::MAX), Some(i64::MAX), Some(3), None],
        "length" => [i64::MAX, 3, i64::MAX, i64::MAX, i64::MAX],
    }, "large overlay bounds"));
    let result = execute("SELECT OVERLAY(text PLACING 'X' FROM start FOR length) AS replaced FROM texts", &inputs);
    assert_eq!(column_optional_string_values(&result, "replaced"),
        [Some("abX"), Some("abcdefX"), Some("abcdefX"), Some("é🙂X"), None]);
}

#[test]
fn overlay_rejects_nonpositive_starts() {
    let inputs = single_table("starts", must_ok(df! { "start" => [1_i64, -1] }, "overlay starts"));
    for sql in [
        "SELECT OVERLAY('abcdef' PLACING 'X' FROM 0 FOR 1) FROM starts",
        "SELECT OVERLAY('abcdef' PLACING 'X' FROM start FOR 1) FROM starts",
    ] {
        let error = execute_err(sql, &inputs);
        assert!(error.to_string().contains("OVERLAY start must be positive"), "{error}");
    }
}

#[test]
fn current_time_returns_a_time_column() {
    let result = execute_at("SELECT CURRENT_TIME AS current_time FROM employees LIMIT 1", &tables());
    assert_eq!(
        named_column(&result, "current_time").dtype(),
        &DataType::Time
    );
    assert!(!must_ok(named_column(&result, "current_time").get(0), "current time").is_null());
}

#[test]
fn ilike_matches_case_insensitively() {
    let result = execute(
        "SELECT 'ABC' ILIKE 'a%' AS yes, 'ABC' LIKE 'a%' AS no FROM employees LIMIT 1",
        &tables(),
    );
    assert!(matches!(
        must_ok(named_column(&result, "yes").get(0), "yes"),
        AnyValue::Boolean(true)
    ));
    assert!(matches!(
        must_ok(named_column(&result, "no").get(0), "no"),
        AnyValue::Boolean(false)
    ));
}

#[test]
fn more_regexp_aliases_work() {
    let result = execute(
        "SELECT REGEXP_SUBSTR('abc123', '[0-9]+') AS extracted, \
                LIST_JOIN(REGEXP_SPLIT('a,b', ','), '-') AS split, \
                REGEXP_COUNT('a1b2', '[0-9]') AS matches \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "extracted").get(0), "extracted").get_str(),
        Some("123")
    );
    assert_eq!(
        must_ok(named_column(&result, "split").get(0), "split").get_str(),
        Some("a-b")
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "matches").get(0), "matches")
                .try_extract::<i64>(),
            "extract regexp count"
        ),
        2
    );
}

#[test]
fn regexp_instr_preserves_pattern_coercions_and_zero_for_nullable_sources() {
    let mut frame = must_ok(df! {
        "text" => [Some("é2"), Some("true 2.5 1970-01-03"), None],
        "n" => [2_i64, 8, 4],
    }, "regex position coercion inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 3, &DataType::Null).into()), "Null-typed position source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let output = execute(
            "SELECT REGEXP_INSTR(text,n) AS numeric_pattern, REGEXP_INSTR(text,2.5) AS float_pattern, \
             REGEXP_INSTR(text,TRUE) AS boolean_pattern, REGEXP_INSTR(text,DATE '1970-01-03') AS date_pattern, \
             REGEXP_INSTR(NULL,'x') AS null_text, REGEXP_INSTR(untyped,'x') AS null_column, \
             REGEXP_INSTR(NULL,NULL) AS null_both FROM texts",
            &single_table("texts", input),
        );
        for (name, expected) in [
            ("numeric_pattern", [Some(2), Some(0), Some(0)]),
            ("float_pattern", [Some(0), Some(6), Some(0)]),
            ("boolean_pattern", [Some(0), Some(1), Some(0)]),
            ("date_pattern", [Some(0), Some(10), Some(0)]),
            ("null_text", [Some(0); 3]), ("null_column", [Some(0); 3]), ("null_both", [Some(0); 3]),
        ] {
            assert_eq!(must_ok(named_column(&output, name).i64(), name).iter().collect::<Vec<_>>(), expected[..rows], "{name}");
        }
    }
}

#[test]
fn regexp_instr_does_not_hide_invalid_regexes_types_or_bindings_with_null_text() {
    let frame = must_ok(df! { "text" => [Some("abc"), None], "n" => [1_i64, 2] }, "regex position error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for arguments in ["n,NULL", "missing,NULL", "NULL,missing", "text,'['", "CAST(NULL AS STRING),'['", "NULL,'['"] {
            let query = format!("SELECT REGEXP_INSTR({arguments}) FROM texts");
            assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
        }
    }
}

#[test]
fn regexp_instr_reports_unicode_character_positions_for_scalar_and_dynamic_searches() {
    let frame = must_ok(df! {
        "text" => [Some("é😊x"), Some("ééabc"), Some("a9"), None, Some(""), Some("nomatch")],
        "pattern" => [Some("x"), Some("a"), Some("[0-9]"), Some("x"), Some(""), Some("z")],
    }, "Unicode regex position inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let output = execute(
            "SELECT REGEXP_INSTR(text, pattern) AS dynamic, REGEXP_INSTR(text, 'x') AS scalar_pattern, \
             REGEXP_INSTR('é😊x', pattern) AS scalar_text, REGEXP_INSTR(text, NULL) AS null_pattern FROM texts",
            &single_table("texts", input),
        );
        for (name, expected) in [
            ("dynamic", [Some(3), Some(3), Some(2), Some(0), Some(1), Some(0)]),
            ("scalar_pattern", [Some(3), Some(0), Some(0), Some(0), Some(0), Some(0)]),
            ("scalar_text", [Some(3), Some(0), Some(0), Some(3), Some(1), Some(0)]),
            ("null_pattern", [Some(0); 6]),
        ] {
            assert_eq!(must_ok(named_column(&output, name).i64(), name).iter().collect::<Vec<_>>(), expected[..rows], "{name}");
        }
    }
}

#[test]
fn regexp_instr_returns_a_one_based_position() {
    let result = execute(
        "SELECT REGEXP_INSTR('abc123', '[0-9]+') AS present, REGEXP_INSTR('abc', '[0-9]+') AS absent \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "present").get(0), "present")
                .try_extract::<u32>(),
            "extract regexp position"
        ),
        4
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "absent").get(0), "absent")
                .try_extract::<u32>(),
            "extract missing regexp position"
        ),
        0
    );
}

#[test]
fn regexp_like_and_rlike_alias_regex_match() {
    let result = execute(
        "SELECT REGEXP_LIKE('abc', 'b') AS like_match, RLIKE('abc', 'z') AS rlike_match \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "like_match").get(0), "like_match")
            .extract_bool(),
        Some(true)
    );
    assert_eq!(
        must_ok(named_column(&result, "rlike_match").get(0), "rlike_match")
            .extract_bool(),
        Some(false)
    );
}

#[test]
fn regexp_spellings_match_regex_helpers() {
    let result = execute(
        "SELECT REGEXP_EXTRACT('abc123', '[0-9]+') AS extracted, \
                REGEXP_REPLACE('abc123', '[0-9]+', 'x') AS replaced, \
                REGEXP_MATCH('abc', 'b') AS matched \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "extracted").get(0), "extracted").get_str(),
        Some("123")
    );
    assert_eq!(
        must_ok(named_column(&result, "replaced").get(0), "replaced").get_str(),
        Some("abcx")
    );
    assert_eq!(
        must_ok(named_column(&result, "matched").get(0), "matched").extract_bool(),
        Some(true)
    );
}

#[test]
fn unicode_aliases_match_ascii_and_chr() {
    let result = execute(
        "SELECT UNICODE('A') AS code, NCHAR(65) AS character FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "code").get(0), "code").try_extract::<i64>(),
            "extract unicode"
        ),
        65
    );
    assert_eq!(
        must_ok(named_column(&result, "character").get(0), "character").get_str(),
        Some("A")
    );
}

#[test]
fn space_and_replicate_work() {
    let result = execute(
        "SELECT SPACE(3) AS spaces, REPLICATE('ab', 2) AS repeated FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "spaces").get(0), "spaces").get_str(),
        Some("   ")
    );
    assert_eq!(
        must_ok(named_column(&result, "repeated").get(0), "repeated").get_str(),
        Some("abab")
    );
}

#[test]
fn translate_replaces_and_removes_characters() {
    let result = execute(
        "SELECT TRANSLATE('abc', 'ab', 'xy') AS replaced, \
                TRANSLATE('abc', 'abc', 'x') AS truncated, \
                TRANSLATE('aéaa', 'aéaa', 'XØYZ') AS first_mapping, \
                TRANSLATE('é😊z', 'é😊', 'Ø') AS unicode_deletion \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "replaced").get(0), "replaced").get_str(),
        Some("xyc")
    );
    assert_eq!(
        must_ok(named_column(&result, "truncated").get(0), "truncated").get_str(),
        Some("x")
    );
    assert_eq!(
        must_ok(named_column(&result, "first_mapping").get(0), "first mapping").get_str(),
        Some("XØXX")
    );
    assert_eq!(
        must_ok(named_column(&result, "unicode_deletion").get(0), "Unicode deletion").get_str(),
        Some("Øz")
    );
}

#[test]
fn translate_preserves_null_sources_without_skipping_mapping_validation() {
    let frame = must_ok(DataFrame::new(3, vec![polars::prelude::Series::full_null("untyped".into(), 3, &DataType::Null).into()]), "nullable translation input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t", input);
        for source in ["NULL", "CAST(NULL AS STRING)", "untyped"] {
            for mappings in ["'aé', 'X'", "'', ''", "NULL, 'X'", "'a', NULL", "untyped, 'X'", "'a', UPPER('x')"] {
                let query = format!("SELECT TRANSLATE({source}, {mappings}) AS result FROM t");
                let result = execute(&query, &inputs);
                assert_eq!(result.height(), rows, "{query}");
                let column = named_column(&result, "result");
                assert_eq!(column.dtype(), &DataType::String, "{query}");
                assert_eq!(column.null_count(), rows, "{query}");
            }
        }
        for mappings in ["1, 'X'", "'a', TRUE", "missing, 'X'"] {
            let result = seaglass_sql::engine::statement_translator::execute(&format!("SELECT TRANSLATE(NULL, {mappings}) FROM t"), &inputs);
            assert!(result.is_err(), "{mappings}");
        }
    }
}

#[test]
fn initcap_titlecases_each_word() {
    let result = execute(
        "SELECT INITCAP('hello WORLD') AS value FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "value").get(0), "value").get_str(),
        Some("Hello World")
    );
}

#[test]
fn unary_text_helpers_preserve_null_inputs_row_counts_and_output_types() {
    let frame = must_ok(DataFrame::new(3, vec![polars::prelude::Series::full_null("untyped".into(), 3, &DataType::Null).into()]), "Null-typed text input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t", input);
        for function in ["UPPER", "LOWER", "REVERSE", "INITCAP", "ASCII", "UNICODE", "TRIM"] {
            let dtype = if matches!(function, "ASCII" | "UNICODE") { DataType::Int64 } else { DataType::String };
            for operand in ["NULL", "CAST(NULL AS STRING)", "untyped"] {
                let query = format!("SELECT {function}({operand}) AS result FROM t");
                let result = execute(&query, &inputs);
                assert_eq!(result.height(), rows, "{query}");
                let column = named_column(&result, "result");
                assert_eq!(column.dtype(), &dtype, "{query}");
                assert_eq!(column.null_count(), rows, "{query}");
            }
        }
    }
}

#[test]
fn text_lengths_preserve_null_inputs_row_counts_and_numeric_output_types() {
    let frame = must_ok(DataFrame::new(3, vec![polars::prelude::Series::full_null("untyped".into(), 3, &DataType::Null).into()]), "Null-typed length input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t", input);
        for function in ["LENGTH", "OCTET_LENGTH", "BIT_LENGTH"] {
            for operand in ["NULL", "CAST(NULL AS STRING)", "untyped"] {
                let query = format!("SELECT {function}({operand}) AS result FROM t");
                let result = execute(&query, &inputs);
                assert_eq!(result.height(), rows, "{query}");
                let column = named_column(&result, "result");
                assert_eq!(column.dtype(), &DataType::Int64, "{query}");
                assert_eq!(column.null_count(), rows, "{query}");
            }
        }
    }
}

#[test]
fn repeat_expands_a_string() {
    let result = execute(
        "SELECT REPEAT('ab', 3) AS repeated FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "repeated").get(0), "repeated").get_str(),
        Some("ababab")
    );
}

#[test]
fn repeat_null_sources_preserve_shapes_and_still_validate_counts() {
    let frame = must_ok(DataFrame::new(3, vec![polars::prelude::Series::full_null("untyped".into(), 3, &DataType::Null).into()]), "nullable repeat input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t", input);
        for source in ["NULL", "CAST(NULL AS STRING)", "untyped"] {
            for count in ["0", "2", "-1", "NULL", "untyped", "(2)"] {
                let query = format!("SELECT REPEAT({source}, {count}) AS result FROM t");
                let result = execute(&query, &inputs);
                assert_eq!(result.height(), rows, "{query}");
                let column = named_column(&result, "result");
                assert_eq!(column.dtype(), &DataType::String, "{query}");
                assert_eq!(column.null_count(), rows, "{query}");
            }
        }
        for count in ["TRUE", "1.5", "'2'"] {
            let result = seaglass_sql::engine::statement_translator::execute(&format!("SELECT REPEAT(NULL, {count}) FROM t"), &inputs);
            assert!(result.is_err(), "{count}");
        }
    }
}

#[test]
fn repeat_preserves_empty_and_null_sources_with_maximum_counts() {
    let empty = execute(
        "SELECT REPEAT('', 9223372036854775807) AS empty, \
         REPEAT(CAST(NULL AS VARCHAR), 9223372036854775807) AS missing FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_optional_string_values(&empty, "empty"), [Some("")]);
    assert_eq!(column_optional_string_values(&empty, "missing"), [None]);
}

#[test]
fn ascii_and_chr_roundtrip() {
    let result = execute(
        "SELECT ASCII('A') AS code, CHR(65) AS character, CHAR(66) AS char_alias FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "code").get(0), "code").try_extract::<i64>(),
            "extract ascii"
        ),
        65
    );
    assert_eq!(
        must_ok(named_column(&result, "character").get(0), "character").get_str(),
        Some("A")
    );
    assert_eq!(
        must_ok(named_column(&result, "char_alias").get(0), "char_alias").get_str(),
        Some("B")
    );
}

#[test]
fn charindex_reverses_the_instr_arguments() {
    let result = execute(
        "SELECT CHARINDEX('ab', 'zab') AS present, CHARINDEX('z', 'abc') AS absent FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "present").get(0), "present")
                .try_extract::<u32>(),
            "extract charindex"
        ),
        2
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "absent").get(0), "absent")
                .try_extract::<u32>(),
            "extract missing charindex"
        ),
        0
    );
}

#[test]
fn instr_finds_a_substring_position() {
    let result = execute(
        "SELECT INSTR('zab', 'ab') AS present, INSTR('abc', 'z') AS absent FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "present").get(0), "present")
                .try_extract::<u32>(),
            "extract instr"
        ),
        2
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "absent").get(0), "absent")
                .try_extract::<u32>(),
            "extract missing instr"
        ),
        0
    );
}

#[test]
fn string_contains_checks_a_substring() {
    let result = execute(
        "SELECT CONTAINS('seaglass', 'agl') AS present, \
                CONTAINS('seaglass', 'xyz') AS absent \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "present").get(0), "present").extract_bool(),
        Some(true)
    );
    assert_eq!(
        must_ok(named_column(&result, "absent").get(0), "absent").extract_bool(),
        Some(false)
    );
}

#[test]
fn position_accepts_an_expression_substring() {
    let result = execute(
        "SELECT POSITION(LEFT('abc', 2) IN 'zab') AS position, POSITION(LOWER('B') IN 'aBc') AS case_miss FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "position").get(0), "position")
                .try_extract::<u32>(),
            "extract position"
        ),
        2
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "case_miss").get(0), "case_miss")
                .try_extract::<u32>(),
            "extract missing position"
        ),
        0
    );
}

#[test]
fn dynamic_search_positions_count_unicode_characters() {
    let input = must_ok(polars::df! {
        "text" => [Some("åé😀z"), Some("a😀éz"), Some("no hit"), None, Some("abc"), Some(""), Some("anything")],
        "needle" => [Some("😀"), Some("é"), Some("z"), Some("a"), Some(""), Some(""), None]
    }, "search input");
    let inputs = std::collections::HashMap::from([("searches".to_string(), input)]);
    for expression in ["POSITION(needle IN text)", "INSTR(text, needle)", "STRPOS(text, needle)", "LOCATE(needle, text)", "CHARINDEX(needle, text)"] {
        let result = execute(&format!("SELECT {expression} AS position FROM searches"), &inputs);
        let actual: Vec<_> = must_ok(named_column(&result, "position").i64(), "positions").iter().collect();
        assert_eq!(actual, vec![Some(3), Some(3), Some(0), None, Some(1), Some(1), None], "{expression}");
    }
}

#[test]
fn dynamic_search_broadcasts_scalar_haystacks_and_preserves_empty_inputs() {
    let input = must_ok(polars::df! { "needle" => [Some("😀"), Some("é"), Some("x"), None, Some("")] }, "search needles");
    let empty = input.head(Some(0));
    for (input, expected) in [(input, vec![Some(3), Some(2), Some(0), None, Some(1)]), (empty, Vec::new())] {
        let inputs = std::collections::HashMap::from([("searches".to_string(), input)]);
        for expression in ["POSITION(needle IN 'åé😀z')", "INSTR('åé😀z', needle)", "LOCATE(needle, 'åé😀z')"] {
            let result = execute(&format!("SELECT {expression} AS position FROM searches"), &inputs);
            let actual: Vec<_> = must_ok(named_column(&result, "position").i64(), "positions").iter().collect();
            assert_eq!(actual, expected, "{expression}");
        }
    }
}

#[test]
fn string_prefix_and_suffix_checks() {
    let result = execute(
        "SELECT STARTS_WITH('seaglass', 'sea') AS prefix, \
                ENDS_WITH('seaglass', 'lass') AS suffix \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "prefix").get(0), "prefix").extract_bool(),
        Some(true)
    );
    assert_eq!(
        must_ok(named_column(&result, "suffix").get(0), "suffix").extract_bool(),
        Some(true)
    );
}

#[test]
fn string_predicates_accept_null_typed_sources_without_changing_row_counts() {
    let frame = must_ok(DataFrame::new(3, vec![
        polars::prelude::Column::full_null("untyped".into(), 3, &DataType::Null),
    ]), "Null-typed predicate input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t", input);
        for function in ["STARTS_WITH", "ENDS_WITH", "CONTAINS"] {
            for source in ["NULL", "untyped"] {
                for pattern in ["'x'", "NULL", "untyped"] {
                    let query = format!("SELECT {function}({source}, {pattern}) AS result FROM t");
                    let result = execute(&query, &inputs);
                    let values: Vec<_> = must_ok(named_column(&result, "result").bool(), &query).iter().collect();
                    assert_eq!(values, vec![None; rows], "{query}");
                }
            }
        }
    }
}

#[test]
fn contains_scalar_sources_respect_empty_pattern_column_cardinality() {
    let frame = must_ok(df!("pattern" => [Some("a"), Some("a.c"), None]), "contains pattern input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t", input);
        let result = execute("SELECT CONTAINS('abc', pattern) AS result FROM t", &inputs);
        let values: Vec<_> = must_ok(named_column(&result, "result").bool(), "contains result").iter().collect();
        assert_eq!(values, [Some(true), Some(false), None][..rows]);
    }
}

#[test]
fn nullable_string_predicates_keep_source_type_and_binding_errors() {
    let frame = must_ok(df!("integer" => [1_i64, 2, 3]), "invalid predicate source input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("t", input);
        for function in ["STARTS_WITH", "ENDS_WITH", "CONTAINS"] {
            for arguments in ["integer, '1'", "integer, NULL", "TRUE, 't'", "DATE '2026-01-02', NULL", "TIMESTAMP '2026-01-02 03:04:05', '2'"] {
                let query = format!("SELECT {function}({arguments}) FROM t");
                assert!(matches!(execute_err(&query, &inputs), seaglass_sql::ExpressionError::EvaluationError(_)), "{query}");
            }
            for arguments in ["NULL, missing", "missing, NULL"] {
                let query = format!("SELECT {function}({arguments}) FROM t");
                assert!(matches!(execute_err(&query, &inputs), seaglass_sql::ExpressionError::ColumnNotFound(_) | seaglass_sql::ExpressionError::EvaluationError(_)), "{query}");
            }
        }
    }
}

#[test]
fn string_padding_adds_characters() {
    let result = execute(
        "SELECT LPAD('7', 3, '0') AS left_pad, \
                RPAD('7', 3, '0') AS right_pad, \
                LPAD('7', 3) AS space_pad \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "left_pad").get(0), "left_pad").get_str(),
        Some("007")
    );
    assert_eq!(
        must_ok(named_column(&result, "right_pad").get(0), "right_pad").get_str(),
        Some("700")
    );
    assert_eq!(
        must_ok(named_column(&result, "space_pad").get(0), "space_pad").get_str(),
        Some("  7")
    );
}

#[test]
fn string_padding_honors_target_character_width() {
    let inputs = single_table(
        "texts",
        must_ok(
            df! {
                "text" => [Some("abcdef"), Some("é🙂xyz"), Some("a"), Some("é🙂"), None, Some("abc")],
                "width" => [Some(3_i64), Some(2), Some(0), Some(4), Some(3), None],
            },
            "padding inputs",
        ),
    );
    let result = execute(
        "SELECT LPAD(text, width, '0') AS left_pad, RPAD(text, width, '0') AS right_pad FROM texts",
        &inputs,
    );
    assert_eq!(column_optional_string_values(&result, "left_pad"),
        [Some("abc"), Some("é🙂"), Some(""), Some("00é🙂"), None, None]);
    assert_eq!(column_optional_string_values(&result, "right_pad"),
        [Some("abc"), Some("é🙂"), Some(""), Some("é🙂00"), None, None]);
}

#[test]
fn padding_preserves_null_sources_for_zero_nonzero_and_null_widths() {
    let frame = must_ok(DataFrame::new(3, vec![polars::prelude::Series::full_null("untyped".into(), 3, &DataType::Null).into()]), "nullable padding input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t", input);
        for function in ["LPAD", "RPAD"] {
            for source in ["NULL", "CAST(NULL AS STRING)", "untyped"] {
                for width in ["0", "4", "NULL"] {
                    let query = format!("SELECT {function}({source}, {width}) AS result FROM t");
                    let result = execute(&query, &inputs);
                    assert_eq!(result.height(), rows, "{query}");
                    let column = named_column(&result, "result");
                    assert_eq!(column.dtype(), &DataType::String, "{query}");
                    assert_eq!(column.null_count(), rows, "{query}");
                }
            }
        }
    }
}

#[test]
fn string_left_right_and_reverse_work() {
    let result = execute(
        "SELECT LEFT('abcdef', 3) AS left_part, \
                RIGHT('abcdef', 2) AS right_part, \
                REVERSE('abc') AS reversed \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "left_part").get(0), "left_part").get_str(),
        Some("abc")
    );
    assert_eq!(
        must_ok(named_column(&result, "right_part").get(0), "right_part").get_str(),
        Some("ef")
    );
    assert_eq!(
        must_ok(named_column(&result, "reversed").get(0), "reversed").get_str(),
        Some("cba")
    );
}

#[test]
fn date_format_and_to_char_alias_strftime() {
    let result = execute(
        "SELECT DATE_FORMAT(DATE '2024-05-15', '%Y-%m') AS formatted, \
                TO_CHAR(DATE '2024-05-15', '%Y-%m') AS to_char \
         FROM employees LIMIT 1",
        &tables(),
    );
    for column in ["formatted", "to_char"] {
        assert_eq!(
            must_ok(named_column(&result, column).get(0), column).get_str(),
            Some("2024-05"),
            "unexpected value for {column}"
        );
    }
}

#[test]
fn to_number_is_a_float_alias() {
    let result = execute(
        "SELECT TO_NUMBER(' 12.5 ') AS value FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "value").get(0), "value").try_extract::<f64>(),
            "extract number"
        ),
        12.5
    );
}

#[test]
fn make_timestamp_builds_a_datetime_from_parts() {
    let result = execute(
        "SELECT STRFTIME(MAKE_TIMESTAMP(2024, 5, 15, 10, 30, 0), '%Y-%m-%d %H:%M:%S') AS value \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "value").get(0), "value").get_str(),
        Some("2024-05-15 10:30:00")
    );
}

#[test]
fn make_date_builds_a_date_from_parts() {
    let result = execute(
        "SELECT DATE_DIFF(MAKE_DATE(2024, 5, 15), DATE '2024-05-15') AS days FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "days").get(0), "days").try_extract::<i64>(),
            "extract date difference"
        ),
        0
    );
}

#[test]
fn subsecond_date_arithmetic_works() {
    let result = execute(
        "SELECT DATEDIFF('microsecond', TIMESTAMP '2024-05-15 10:00:00.000001', TIMESTAMP '2024-05-15 10:00:00') AS micros, \
                DATEDIFF('microsecond', TIMESTAMP '2024-05-15 10:00:00', DATEADD('microsecond', 1, TIMESTAMP '2024-05-15 10:00:00')) AS offset \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "micros").get(0), "micros").try_extract::<i64>(),
            "extract microsecond difference"
        ),
        -1
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "offset").get(0), "offset").try_extract::<i64>(),
            "extract microsecond offset"
        ),
        1
    );
}

#[test]
fn subsecond_extractions_work() {
    let result = execute(
        "SELECT MILLISECOND(TIMESTAMP '2024-05-15 10:30:00.123456') AS millis, \
                MICROSECOND(TIMESTAMP '2024-05-15 10:30:00.123456') AS micros, \
                EXTRACT(MILLISECOND FROM TIMESTAMP '2024-05-15 10:30:00.123456') AS extracted \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("millis", 123), ("micros", 123456), ("extracted", 123)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract subsecond part"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn century_and_decade_extractions_work() {
    let result = execute(
        "SELECT CENTURY(DATE '2024-05-15') AS century, \
                DECADE(DATE '2024-05-15') AS decade, \
                EXTRACT(CENTURY FROM DATE '2024-05-15') AS extracted_century \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("century", 21),
        ("decade", 202),
        ("extracted_century", 21),
    ] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract calendar part"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn date_names_render_month_and_weekday() {
    let result = execute(
        "SELECT MONTHNAME(DATE '2024-05-15') AS month_name, \
                DAYNAME(DATE '2024-05-15') AS day_name \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "month_name").get(0), "month_name").get_str(),
        Some("May")
    );
    assert_eq!(
        must_ok(named_column(&result, "day_name").get(0), "day_name").get_str(),
        Some("Wednesday")
    );
}

#[test]
fn iso_year_and_week_handle_the_boundary() {
    let result = execute(
        "SELECT ISOYEAR(DATE '2021-01-01') AS iso_year, \
                ISOWEEK(DATE '2021-01-01') AS iso_week, \
                ISODOW(DATE '2021-01-01') AS iso_dow \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("iso_year", 2020), ("iso_week", 53), ("iso_dow", 5)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract ISO date part"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn sql_server_date_spellings_match() {
    let result = execute(
        "SELECT DATE_DIFF(DATETRUNC('quarter', DATE '2024-05-15'), DATE '2024-04-01') AS truncated, \
                DATEPART(year, DATE '2024-05-15') AS year \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "truncated").get(0), "truncated")
                .try_extract::<i64>(),
            "extract truncated difference"
        ),
        0
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "year").get(0), "year").try_extract::<i64>(),
            "extract year"
        ),
        2024
    );
}

#[test]
fn date_trunc_supports_quarter() {
    let result = execute(
        "SELECT DATE_DIFF(DATE_TRUNC('quarter', DATE '2024-05-15'), DATE '2024-04-01') AS quarter \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "quarter").get(0), "quarter")
                .try_extract::<i64>(),
            "extract quarter difference"
        ),
        0
    );
}

#[test]
fn epoch_seconds_roundtrip_through_datetime() {
    let result = execute(
        "SELECT UNIX_TIMESTAMP(FROM_UNIXTIME(86400)) AS from_unix, \
                UNIX_TIMESTAMP(TO_TIMESTAMP(86400)) AS to_timestamp \
         FROM employees LIMIT 1",
        &tables(),
    );
    for column in ["from_unix", "to_timestamp"] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract roundtrip epoch"
            ),
            86_400,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn time_extracts_the_clock_time() {
    let result = execute(
        "SELECT CAST(TIME(TIMESTAMP '2024-05-15 10:30:00') AS VARCHAR) AS time_text \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "time_text").get(0), "time_text").get_str(),
        Some("10:30:00")
    );
}

#[test]
fn date_extracts_the_calendar_date() {
    let result = execute(
        "SELECT DATE_DIFF(DATE(TIMESTAMP '2024-05-15 10:30:00'), DATE '2024-05-15') AS days \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "days").get(0), "days").try_extract::<i64>(),
            "extract date difference"
        ),
        0
    );
}

#[test]
fn unix_timestamp_returns_epoch_seconds() {
    let result = execute(
        "SELECT UNIX_TIMESTAMP(TIMESTAMP '1970-01-02 00:00:00') AS unix, \
                EPOCH(TIMESTAMP '1970-01-02 00:00:00') AS epoch \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "unix").get(0), "unix").try_extract::<i64>(),
            "extract unix seconds"
        ),
        86_400
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "epoch").get(0), "epoch").try_extract::<f64>(),
            "extract epoch seconds"
        ),
        86_400.0
    );
}

#[test]
fn quarter_boundary_helpers_return_first_and_last_days() {
    let result = execute(
        "SELECT DATE_DIFF(QUARTER_START(DATE '2024-05-15'), DATE '2024-04-01') AS quarter_start, \
                DATE_DIFF(QUARTER_END(DATE '2024-05-15'), DATE '2024-06-30') AS quarter_end \
         FROM employees LIMIT 1",
        &tables(),
    );
    for column in ["quarter_start", "quarter_end"] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract quarter boundary difference"
            ),
            0,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn year_boundary_helpers_return_first_and_last_days() {
    let result = execute(
        "SELECT DATE_DIFF(YEAR_START(DATE '2024-05-15'), DATE '2024-01-01') AS year_start, \
                DATE_DIFF(YEAR_END(DATE '2024-05-15'), DATE '2024-12-31') AS year_end \
         FROM employees LIMIT 1",
        &tables(),
    );
    for column in ["year_start", "year_end"] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract year boundary difference"
            ),
            0,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn week_boundary_helpers_return_monday_and_sunday() {
    let result = execute(
        "SELECT DATE_DIFF(WEEK_START(DATE '2024-05-15'), DATE '2024-05-13') AS week_start, \
                DATE_DIFF(WEEK_END(DATE '2024-05-15'), DATE '2024-05-19') AS week_end \
         FROM employees LIMIT 1",
        &tables(),
    );
    for column in ["week_start", "week_end"] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract week boundary difference"
            ),
            0,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn day_parts_use_their_own_week_bases() {
    let result = execute(
        "SELECT DAYOFMONTH(DATE '2024-05-15') AS day, \
                DAYOFWEEK(DATE '2024-05-15') AS dow_name, \
                DOW(DATE '2024-05-15') AS dow_short, \
                DOY(DATE '2024-05-15') AS doy \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("day", 15),
        ("dow_name", 3),
        ("dow_short", 3),
        ("doy", 136),
    ] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract day part"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn month_boundary_helpers_return_first_and_last_days() {
    let result = execute(
        "SELECT DATE_DIFF(LAST_DAY(DATE '2024-02-10'), DATE '2024-02-29') AS last_day, \
                DATE_DIFF(MONTH_START(DATE '2024-02-10'), DATE '2024-02-01') AS month_start, \
                DATE_DIFF(MONTH_END(DATE '2024-02-10'), DATE '2024-02-29') AS month_end \
         FROM employees LIMIT 1",
        &tables(),
    );
    for column in ["last_day", "month_start", "month_end"] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract day difference"
            ),
            0,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn date_sub_subtracts_whole_days() {
    let result = execute(
        "SELECT DATE_DIFF(DATE '2024-05-15', DATE_SUB(DATE '2024-05-15', 1)) AS days \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "days").get(0), "days").try_extract::<i64>(),
            "extract days"
        ),
        1
    );
}

#[test]
fn dateadd_reads_a_literal_unit() {
    let result = execute(
        "SELECT DATE_DIFF(DATEADD('day', 1, DATE '2024-05-15'), DATE '2024-05-16') AS days, \
                DATEDIFF('hour', TIMESTAMP '2024-05-15 10:00:00', DATEADD('hour', 2, TIMESTAMP '2024-05-15 10:00:00')) AS hours, \
                DATE_DIFF(DATEADD('month', 1, DATE '2024-01-31'), DATE '2024-02-29') AS month_end, \
                DATE_DIFF(DATEADD('quarter', 1, DATE '2024-01-15'), DATE '2024-04-15') AS quarter, \
                DATE_DIFF(DATEADD('year', 1, DATE '2024-01-15'), DATE '2025-01-15') AS year, \
                DATE_DIFF(DATEADD('month', 1 + 0, DATE '2024-01-31'), DATE '2024-02-29') AS dynamic_month \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "days").get(0), "days").try_extract::<i64>(),
            "extract day offset"
        ),
        0
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "hours").get(0), "hours").try_extract::<i64>(),
            "extract hour offset"
        ),
        2
    );
    for column in ["month_end", "quarter", "year", "dynamic_month"] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract calendar offset"
            ),
            0,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn dateadd_accepts_short_units() {
    let result = execute(
        "SELECT DATE_DIFF(DATEADD('d', 1, DATE '2024-05-15'), DATE '2024-05-16') AS d, \
                DATEDIFF('h', TIMESTAMP '2024-05-15 10:00:00', DATEADD('h', 2, TIMESTAMP '2024-05-15 10:00:00')) AS h, \
                DATEDIFF('s', TIMESTAMP '2024-05-15 10:00:00', DATEADD('s', 1, TIMESTAMP '2024-05-15 10:00:00')) AS s, \
                DATEDIFF('ms', TIMESTAMP '2024-05-15 10:00:00', DATEADD('ms', 1, TIMESTAMP '2024-05-15 10:00:00')) AS ms, \
                DATEDIFF('us', TIMESTAMP '2024-05-15 10:00:00', DATEADD('us', 1, TIMESTAMP '2024-05-15 10:00:00')) AS us, \
                DATE_DIFF(DATEADD('m', 1, DATE '2024-01-15'), DATE '2024-02-15') AS m, \
                DATE_DIFF(DATEADD('y', 1, DATE '2024-01-15'), DATE '2025-01-15') AS y, \
                DATE_DIFF(DATEADD('w', 1, DATE '2024-05-12'), DATE '2024-05-19') AS w \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("d", 0_i64), ("h", 2), ("s", 1), ("ms", 1), ("us", 1), ("m", 0), ("y", 0), ("w", 0)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column).try_extract::<i64>(),
                "extract short DATEADD unit"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn datediff_reads_a_literal_unit() {
    let result = execute(
        "SELECT DATEDIFF('day', DATE '2024-05-14', DATE '2024-05-15') AS days, \
                DATEDIFF('hour', TIMESTAMP '2024-05-15 10:00:00', TIMESTAMP '2024-05-15 12:30:00') AS hours, \
                DATEDIFF('month', DATE '2024-02-01', DATE '2024-05-01') AS months, \
                DATEDIFF('quarter', DATE '2024-02-01', DATE '2024-05-01') AS quarters, \
                DATEDIFF('year', DATE '2024-02-01', DATE '2025-02-01') AS years, \
                DATEDIFF('week', DATE '2024-05-12', DATE '2024-05-13') AS weeks \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "days").get(0), "days").try_extract::<i64>(),
            "extract day difference"
        ),
        1
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "hours").get(0), "hours").try_extract::<i64>(),
            "extract hour difference"
        ),
        2
    );
    for (column, expected) in [("months", 3), ("quarters", 1), ("years", 1), ("weeks", 1)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract calendar difference"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn date_part_reads_a_literal_part_name() {
    let result = execute(
        "SELECT DATE_PART('year', DATE '2024-05-15') AS year, \
                DATE_PART('dow', DATE '2024-05-15') AS dow, \
                DATE_PART('doy', DATE '2024-05-15') AS doy, \
                DATE_PART('isoyear', DATE '2021-01-01') AS iso_year, \
                DATE_PART('epoch', TIMESTAMP '1970-01-02 00:00:00') AS epoch \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("year", 2024),
        ("dow", 3),
        ("doy", 136),
        ("iso_year", 2020),
        ("epoch", 86_400),
    ] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract date part"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn regexp_extract_supports_a_capture_group() {
    let result = execute(
        "SELECT REGEXP_EXTRACT('a1b2', '([a-z])([0-9])', 2) AS second_group, \
                REGEXP_EXTRACT('a1b2', '([a-z])([0-9])') AS whole_match \
         FROM employees LIMIT 1",
        &tables(),
    );
    let second_group = column_string_values(&result, "second_group");
    let whole_match = column_string_values(&result, "whole_match");
    assert_eq!(second_group[0], "1");
    assert_eq!(whole_match[0], "a1");
}

#[test]
fn timestampadd_and_timestampdiff_aliases_work() {
    let result = execute(
        "SELECT DATE_DIFF(TIMESTAMPADD(day, 2, DATE '2024-01-01'), DATE '2024-01-03') AS added, \
                TIMESTAMPDIFF(day, DATE '2024-01-01', DATE '2024-01-04') AS difference \
         FROM employees LIMIT 1",
        &tables(),
    );
    for column in ["added", "difference"] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract timestamp arithmetic"
            ),
            if column == "added" { 0 } else { 3 },
            "unexpected value for {column}"
        );
    }
}

#[test]
fn sec_to_time_refuses_unrepresentable_clock_times() {
    for value in ["-1", "86400", "10000000000", "CAST('NaN' AS DOUBLE)"] {
        let error = execute_err(
            &format!("SELECT SEC_TO_TIME({value}) AS clock FROM employees LIMIT 1"),
            &tables(),
        );
        let message = error.to_string();
        assert!(message.contains("SEC_TO_TIME requires finite seconds"), "{message}");
    }
    let inputs = single_table(
        "seconds_input",
        must_ok(df! { "seconds" => [Some(1.0_f64), Some(86400.0)] }, "clock range inputs"),
    );
    let message = execute_err("SELECT SEC_TO_TIME(seconds) AS clock FROM seconds_input", &inputs)
        .to_string();
    assert!(message.contains("less than 86400 seconds"), "{message}");
}

#[test]
fn sec_to_time_preserves_fractional_seconds_and_nulls() {
    let inputs = single_table(
        "seconds_input",
        must_ok(
            df! { "seconds" => [Some(37_845.123456_f64), Some(0.000001), Some(86_399.999999), None] },
            "fractional seconds input",
        ),
    );
    let result = execute("SELECT SEC_TO_TIME(seconds) AS clock FROM seconds_input", &inputs);
    for (index, expected) in [
        Some(37_845_123_456_000_i64),
        Some(1_000),
        Some(86_399_999_999_000),
        None,
    ]
    .into_iter()
    .enumerate()
    {
        let actual = must_ok(named_column(&result, "clock").get(index), "converted clock");
        assert_eq!(actual, expected.map_or(AnyValue::Null, AnyValue::Time));
    }
}

#[test]
fn time_to_sec_preserves_fractional_seconds_and_nulls() {
    let inputs = single_table(
        "clocks",
        must_ok(
            df! { "clock" => [Some("10:30:45.123456"), Some("00:00:00.000001"), None] },
            "nullable fractional clocks",
        ),
    );
    let result = execute("SELECT TIME_TO_SEC(TO_TIME(clock)) AS seconds FROM clocks", &inputs);
    let seconds = must_ok(named_column(&result, "seconds").f64(), "floating-point seconds");
    let daytime = must_some(seconds.get(0), "fractional daytime");
    let microsecond = must_some(seconds.get(1), "one microsecond");
    assert!((daytime - 37_845.123456).abs() < 1e-9);
    assert!((microsecond - 0.000001).abs() < 1e-15);
    assert_eq!(seconds.get(2), None);
}

#[test]
fn time_to_sec_and_sec_to_time_round_trip() {
    let result = execute(
        "SELECT TIME_TO_SEC(TO_TIME('10:30:45')) AS seconds, \
                CAST(SEC_TO_TIME(37845) AS VARCHAR) AS restored \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "seconds").get(0), "seconds")
                .try_extract::<i64>(),
            "extract seconds"
        ),
        37_845
    );
    assert_eq!(column_string_values(&result, "restored")[0], "10:30:45");
}

#[test]
fn to_time_converts_text_to_time() {
    let result = execute(
        "SELECT CAST(TO_TIME('10:30:45') AS VARCHAR) AS converted FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "converted")[0], "10:30:45");
}

#[test]
fn time_typed_literals_and_time_format_work() {
    let result = execute(
        "SELECT CAST(TIME '10:30:45' AS VARCHAR) AS literal_time, \
                TIME_FORMAT(TIME '10:30:45', '%H:%i') AS formatted_time \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "literal_time")[0], "10:30:45");
    assert_eq!(column_string_values(&result, "formatted_time")[0], "10:30");
}

#[test]
fn time_format_and_weekofyear_aliases_work() {
    let result = execute(
        "SELECT TIME_FORMAT(TIMESTAMP '2024-05-15 10:30:45', '%H:%i:%s') AS formatted, \
                WEEKOFYEAR(DATE '2024-05-15') AS week_number \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        column_string_values(&result, "formatted")[0],
        "10:30:45"
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "week_number").get(0), "week_number")
                .try_extract::<i64>(),
            "extract week number"
        ),
        20
    );
}

#[test]
fn mysql_numeric_date_formats_use_requested_padding() {
    let result = execute(
        "SELECT DATE_FORMAT(TIMESTAMP '2024-05-05 03:04:05', '%c|%e|%k|%l') AS unpadded, \
                DATE_FORMAT(TIMESTAMP '2024-05-05 03:04:05', '%m|%d|%H|%h') AS padded, \
                TIME_FORMAT(TIME '00:04:05', '%k|%l') AS midnight \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "unpadded"), vec!["5|5|3|3"]);
    assert_eq!(column_string_values(&result, "padded"), vec!["05|05|03|03"]);
    assert_eq!(column_string_values(&result, "midnight"), vec!["0|12"]);
}

#[test]
fn str_to_date_ignores_escaped_fields_when_selecting_result_type() {
    let result = execute(
        "SELECT STR_TO_DATE('2024-05-15 %i', '%Y-%m-%d %%i') AS date_value, \
                STR_TO_DATE('10:30:45 %Y', '%H:%i:%s %%Y') AS time_value \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(named_column(&result, "date_value").dtype(), &DataType::Date);
    assert_eq!(named_column(&result, "time_value").dtype(), &DataType::Time);
    let formatted = execute(
        "SELECT CAST(STR_TO_DATE('2024-05-15 %i', '%Y-%m-%d %%i') AS VARCHAR) AS date_value, \
                CAST(STR_TO_DATE('10:30:45 %Y', '%H:%i:%s %%Y') AS VARCHAR) AS time_value \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_string_values(&formatted, "date_value"), vec!["2024-05-15"]);
    assert_eq!(column_string_values(&formatted, "time_value"), vec!["10:30:45"]);
}

#[test]
fn mysql_date_formats_preserve_escaped_percent_signs() {
    let result = execute(
        "SELECT DATE_FORMAT(TIMESTAMP '2024-05-15 10:30:00', '%%Y %%i %%') AS escaped, \
                TIME_FORMAT(TIME '10:30:00', '%%H %H:%%i') AS clock, \
                CAST(STR_TO_DATE('2024-05-15 %Y', '%Y-%m-%d %%Y') AS VARCHAR) AS parsed \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "escaped"), vec!["%Y %i %"]);
    assert_eq!(column_string_values(&result, "clock"), vec!["%H 10:%i"]);
    assert_eq!(column_string_values(&result, "parsed"), vec!["2024-05-15"]);
}

#[test]
fn date_format_accepts_mysql_minute_specifiers() {
    let result = execute(
        "SELECT DATE_FORMAT(TIMESTAMP '2024-05-15 10:30:00', '%Y-%m-%d %H:%i:%s') AS formatted, \
                DATE_FORMAT(TIMESTAMP '2024-05-15 10:30:00', '%M %d, %Y') AS month_name \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        column_string_values(&result, "formatted")[0],
        "2024-05-15 10:30:00"
    );
    assert_eq!(column_string_values(&result, "month_name")[0], "May 15, 2024");
}

#[test]
fn mysql_fractional_seconds_preserve_microsecond_precision() {
    let result = execute(
        "SELECT EXTRACT(MICROSECOND FROM STR_TO_DATE( \
                    '2024-05-15 10:30:45.123456', '%Y-%m-%d %H:%i:%s.%f')) AS datetime_micros, \
                EXTRACT(MICROSECOND FROM STR_TO_DATE('10:30:45.000001', '%H:%i:%s.%f')) AS time_micros, \
                DATE_FORMAT(TIMESTAMP '2024-05-15 10:30:45.123456', '%f') AS formatted \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("datetime_micros", 45_123_456), ("time_micros", 45_000_001)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column).try_extract::<i64>(),
                "microsecond value"
            ),
            expected
        );
    }
    assert_eq!(column_string_values(&result, "formatted"), vec!["123456"]);
}

#[test]
fn str_to_date_parses_with_a_format() {
    let result = execute(
        "SELECT CAST(STR_TO_DATE('2024-05-15', '%Y-%m-%d') AS VARCHAR) AS parsed, \
                CAST(STR_TO_DATE('May 15, 2024', '%M %d, %Y') AS VARCHAR) AS parsed_month, \
                CAST(STR_TO_DATE('10:30:45', '%H:%i:%s') AS VARCHAR) AS parsed_clock \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "parsed")[0], "2024-05-15");
    assert_eq!(
        column_string_values(&result, "parsed_month")[0],
        "2024-05-15"
    );
    assert_eq!(
        column_string_values(&result, "parsed_clock")[0],
        "10:30:45"
    );
}

#[test]
fn substring_index_handles_signed_minimum_and_null_sources_including_empty_inputs() {
    let mut frame = must_ok(df! { "value" => [Some("é,😊,z"), Some(""), None] }, "substring index input");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 3, &DataType::Null).into()), "Null-typed source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let output = execute(
            "SELECT SUBSTRING_INDEX(value, ',', -9223372036854775808) AS minimum, \
             SUBSTRING_INDEX(NULL, ',', 2) AS null_source, SUBSTRING_INDEX(untyped, ',', 2) AS untyped_source FROM texts",
            &single_table("texts", input),
        );
        assert_eq!(column_optional_string_values(&output, "minimum"), [Some("é,😊,z"), Some(""), None][..rows]);
        for name in ["null_source", "untyped_source"] {
            assert_eq!(named_column(&output, name).dtype(), &DataType::String);
            assert_eq!(column_optional_string_values(&output, name), vec![None; rows]);
        }
    }
}

#[test]
fn substring_index_validates_inputs_before_returning_empty_text() {
    let frame = must_ok(df! { "value" => [Some("a,b"), None], "n" => [1_i64, 2] }, "substring index validation input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for arguments in ["NULL, '', 1.5", "n, ',', 0", "n, '', 1", "missing, ',', 0"] {
            let query = format!("SELECT SUBSTRING_INDEX({arguments}) FROM texts");
            assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
        }
    }
}

#[test]
fn substring_index_preserves_null_on_empty_results() {
    let inputs = single_table(
        "texts",
        must_ok(df! { "value" => [Some("a,b"), None] }, "nullable text input"),
    );
    let result = execute(
        "SELECT SUBSTRING_INDEX(value, ',', 0) AS zero_count, \
                SUBSTRING_INDEX(value, '', 1) AS empty_delimiter FROM texts",
        &inputs,
    );
    for column in ["zero_count", "empty_delimiter"] {
        assert_eq!(
            column_optional_string_values(&result, column),
            vec![Some(""), None],
            "{column} must distinguish empty text from NULL"
        );
    }
}

#[test]
fn substring_index_counts_delimiters_from_either_end() {
    let result = execute(
        "SELECT SUBSTRING_INDEX('a,b,c', ',', 2) AS first_two, \
                SUBSTRING_INDEX('a,b,c', ',', -2) AS last_two, \
                SUBSTRING_INDEX('a,b,c', ',', 9) AS all_parts, \
                SUBSTRING_INDEX('a,b,c', ',', 0) AS no_parts, \
                SUBSTRING_INDEX('abc', ',', 1) AS no_delimiter \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("first_two", "a,b"),
        ("last_two", "b,c"),
        ("all_parts", "a,b,c"),
        ("no_parts", ""),
        ("no_delimiter", "abc"),
    ] {
        assert_eq!(
            column_string_values(&result, column)[0],
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn string_position_and_btrim_helpers_work() {
    let result = execute(
        "SELECT STRPOS('abc', 'b') AS strpos, \
                LOCATE('b', 'abc') AS locate, \
                BTRIM('xxabcxx', 'x') AS custom_trim, \
                BTRIM('  abc  ') AS whitespace_trim \
         FROM employees LIMIT 1",
        &tables(),
    );
    for column in ["strpos", "locate"] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract position"
            ),
            2,
            "unexpected value for {column}"
        );
    }
    assert_eq!(column_string_values(&result, "custom_trim")[0], "abc");
    assert_eq!(column_string_values(&result, "whitespace_trim")[0], "abc");
}

#[test]
fn ltrim_and_rtrim_accept_custom_characters() {
    let result = execute(
        "SELECT LTRIM('xxabcxx', 'x') AS left_trimmed, \
                RTRIM('xxabcxx', 'x') AS right_trimmed, \
                LTRIM('  abc') AS left_whitespace, \
                RTRIM('abc  ') AS right_whitespace \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("left_trimmed", "abcxx"),
        ("right_trimmed", "xxabc"),
        ("left_whitespace", "abc"),
        ("right_whitespace", "abc"),
    ] {
        assert_eq!(
            column_string_values(&result, column)[0],
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn trim_supports_custom_character_sets() {
    let result = execute(
        "SELECT TRIM(BOTH 'x' FROM 'xxabcxx') AS both, \
                TRIM(LEADING 'x' FROM 'xxabcxx') AS leading, \
                TRIM(TRAILING 'x' FROM 'xxabcxx') AS trailing, \
                TRIM('xxabcxx', 'x') AS shorthand \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("both", "abc"),
        ("leading", "abcxx"),
        ("trailing", "xxabc"),
        ("shorthand", "abc"),
    ] {
        assert_eq!(
            column_string_values(&result, column)[0],
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn trim_distinguishes_null_character_sets_from_omitted_and_empty_sets() {
    let frame = must_ok(df!("text" => [Some("xxé😊xx"), Some("  abc  "), Some(""), None], "chars" => [Some("x"), Some(" "), None, Some("x")]), "nullable trim input");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t", input);
        for (expression, expected) in [
            ("BTRIM(text, chars)", [Some("é😊"), Some("abc"), None, None]),
            ("LTRIM(text, chars)", [Some("é😊xx"), Some("abc  "), None, None]),
            ("RTRIM(text, chars)", [Some("xxé😊"), Some("  abc"), None, None]),
            ("TRIM(BOTH chars FROM text)", [Some("é😊"), Some("abc"), None, None]),
            ("TRIM(text, NULL)", [None; 4]),
            ("BTRIM(NULL, chars)", [None; 4]),
            ("TRIM(text)", [Some("xxé😊xx"), Some("abc"), Some(""), None]),
            ("TRIM(text, '')", [Some("xxé😊xx"), Some("  abc  "), Some(""), None]),
        ] {
            let query = format!("SELECT {expression} AS result FROM t");
            let result = execute(&query, &inputs);
            assert_eq!(result.height(), rows, "{query}");
            let values = must_ok(named_column(&result, "result").str(), "trim String output").iter().collect::<Vec<_>>();
            assert_eq!(values, expected[..rows], "{query}");
        }
    }
}

#[test]
fn trim_null_operands_do_not_hide_invalid_sources_or_missing_bindings() {
    let frame = must_ok(df!("n" => [1_i64, 2]), "trim error boundaries");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("t", input);
        for expression in ["TRIM(NULL FROM n)", "BTRIM(n, NULL)", "LTRIM(missing, NULL)", "RTRIM(NULL, missing)", "TRIM(NULL, missing)"] {
            let result = seaglass_sql::engine::statement_translator::execute(&format!("SELECT {expression} FROM t"), &inputs);
            assert!(result.is_err(), "{expression}");
        }
    }
}

#[test]
fn sample_statistic_aliases_and_big_count_work() {
    let tables = single_table(
        "numbers",
        must_ok(df! { "v" => [1.0_f64, 2.0, 3.0] }, "build sample dataframe"),
    );
    let result = execute(
        "SELECT COUNT_BIG(*) AS rows, APPROX_COUNT_DISTINCT(v) AS distinct_rows, \
                STDDEV_SAMP(v) AS sample_stddev, VAR_SAMP(v) AS sample_variance \
         FROM numbers",
        &tables,
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "rows").get(0), "rows").try_extract::<i64>(),
            "extract rows"
        ),
        3
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "distinct_rows").get(0), "distinct_rows")
                .try_extract::<i64>(),
            "extract distinct rows"
        ),
        3
    );
    for column in ["sample_stddev", "sample_variance"] {
        let value = must_some(
            must_ok(named_column(&result, column).f64(), column).get(0),
            "sample statistic value",
        );
        assert!((value - 1.0).abs() < 1e-9, "unexpected {column}: {value}");
    }
}

#[test]
fn date_trunc_supports_subsecond_units() {
    let result = execute(
        "SELECT EXTRACT(MICROSECOND FROM DATE_TRUNC('millisecond', \
                    TIMESTAMP '2024-05-15 10:30:00.123456')) AS millis, \
                NANOSECOND(DATE_TRUNC('microsecond', \
                    TIMESTAMP '2024-05-15 10:30:00.123456789')) AS micros \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "millis").get(0), "millis")
                .try_extract::<i64>(),
            "extract millis"
        ),
        123_000
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "micros").get(0), "micros")
                .try_extract::<i64>(),
            "extract micros"
        ),
        123_456_000
    );
}

#[test]
fn date_trunc_units_are_case_insensitive() {
    let result = execute(
        "SELECT DATE_DIFF(DATE_TRUNC('Month', DATE '2024-05-15'), DATE '2024-05-01') AS month_start, \
                DATE_DIFF(DATE_TRUNC('YEAR', DATE '2024-05-15'), DATE '2024-01-01') AS year_start \
         FROM employees LIMIT 1",
        &tables(),
    );
    for column in ["month_start", "year_start"] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract truncated difference"
            ),
            0,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn date_part_supports_weekday_names() {
    let result = execute(
        "SELECT DATE_PART('weekday', DATE '2024-01-07') AS sunday_weekday, \
                DATE_PART('isoweekday', DATE '2024-01-07') AS sunday_isoweekday \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("sunday_weekday", 0), ("sunday_isoweekday", 7)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract weekday"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn date_part_weekday_aliases_use_their_own_bases() {
    let result = execute(
        "SELECT DATE_PART('dow', DATE '2024-01-07') AS sunday_dow, \
                DATE_PART('isodow', DATE '2024-01-07') AS sunday_iso, \
                DATE_PART('dayofweek', DATE '2024-01-07') AS sunday_dayofweek \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("sunday_dow", 0),
        ("sunday_iso", 7),
        ("sunday_dayofweek", 0),
    ] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract date part"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn dow_is_sunday_based_and_isodow_is_monday_based() {
    let result = execute(
        "SELECT EXTRACT(DOW FROM DATE '2024-01-07') AS sunday_dow, \
                EXTRACT(ISODOW FROM DATE '2024-01-07') AS sunday_iso, \
                EXTRACT(DAYOFWEEK FROM DATE '2024-01-07') AS sunday_dayofweek, \
                EXTRACT(DOW FROM DATE '2024-01-01') AS monday_dow, \
                EXTRACT(ISODOW FROM DATE '2024-01-01') AS monday_iso, \
                EXTRACT(DAYOFWEEK FROM DATE '2024-01-01') AS monday_dayofweek \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("sunday_dow", 0),
        ("sunday_iso", 7),
        ("sunday_dayofweek", 0),
        ("monday_dow", 1),
        ("monday_iso", 1),
        ("monday_dayofweek", 1),
    ] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract weekday"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn extract_supports_common_date_parts() {
    let result = execute(
        "SELECT EXTRACT(YEAR FROM DATE '2024-05-15') AS year, \
                EXTRACT(QUARTER FROM DATE '2024-05-15') AS quarter, \
                EXTRACT(DOW FROM DATE '2024-05-15') AS dow, \
                EXTRACT(DOY FROM DATE '2024-05-15') AS doy, \
                EXTRACT(ISOYEAR FROM DATE '2021-01-01') AS iso_year, \
                EXTRACT(EPOCH FROM TIMESTAMP '1970-01-02 00:00:00') AS epoch \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("year", 2024),
        ("quarter", 2),
        ("dow", 3),
        ("doy", 136),
        ("iso_year", 2020),
        ("epoch", 86_400),
    ] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract date part"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn date_extractions_include_quarter_week_and_weekday() {
    let result = execute(
        "SELECT QUARTER(DATE '2024-05-15') AS quarter, \
                WEEK(DATE '2024-05-15') AS week, \
                DAYOFYEAR(DATE '2024-05-15') AS day_of_year, \
                WEEKDAY(DATE '2024-05-15') AS weekday \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [
        ("quarter", 2),
        ("week", 20),
        ("day_of_year", 136),
        ("weekday", 3),
    ] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column)
                    .try_extract::<i64>(),
                "extract date part"
            ),
            expected,
            "unexpected value for {column}"
        );
    }
}

#[test]
fn array_size_and_cardinality_alias_length() {
    let result = execute(
        "SELECT ARRAY_SIZE(ARRAY['a', 'b']) AS size, \
                CARDINALITY(ARRAY['a', 'b', 'c']) AS cardinality \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "size").get(0), "size").try_extract::<i64>(),
            "extract size"
        ),
        2
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "cardinality").get(0), "cardinality")
                .try_extract::<i64>(),
            "extract cardinality"
        ),
        3
    );
}

#[test]
fn array_remove_drops_matching_values() {
    let result = execute(
        "SELECT ARRAY_JOIN(ARRAY_REMOVE(ARRAY['a', 'b', 'a'], 'a'), '-') AS values, \
                ARRAY_LENGTH(ARRAY_REMOVE(ARRAY[NULL, 'a', 'b'], 'a')) AS kept_nulls, \
                ARRAY_LENGTH(ARRAY_REMOVE(ARRAY[NULL, 'a', 'b'], NULL)) AS kept_values \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("b")
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "kept_nulls").get(0), "kept_nulls")
                .try_extract::<i64>(),
            "extract kept nulls"
        ),
        2
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "kept_values").get(0), "kept_values")
                .try_extract::<i64>(),
            "extract kept values"
        ),
        2
    );
}

#[test]
fn array_remove_supports_row_values_broadcasting_and_null_element_selection() {
    let frame = must_ok(df! {
        "text" => [Some("a,b,a"), Some("é,😊,é"), Some(""), None, Some("a,b"), Some("a,b")],
        "needle" => [Some("a"), Some("é"), Some(""), Some("a"), Some("z"), None],
        "number" => [Some(1_i64), Some(2), None, Some(9), Some(1), Some(2)]
    }, "removal inputs");
    let mut chunked = frame.head(Some(3));
    must_ok(chunked.vstack_mut(&frame.slice(3, 3)), "chunked removal input");
    for input in [frame.clone(), frame.head(Some(1)), frame.head(Some(0)), frame.slice(3, 3), chunked] {
        let start = if input.height() == 3 { 3 } else { 0 };
        let rows = input.height();
        let inputs = single_table("input", input);
        let output = execute(
            "SELECT ARRAY_JOIN(ARRAY_REMOVE(SPLIT(text, ','), needle), ':') AS dynamic, \
             ARRAY_REMOVE(ARRAY[CAST(1 AS BIGINT),NULL,1,2], number) AS numeric, \
             ARRAY_REMOVE(ARRAY['a',NULL,'b','a'], needle) AS broadcast, \
             ARRAY_LENGTH(ARRAY_REMOVE(ARRAY[1,2,1], 1)) AS scalar_pair, \
             ARRAY_REMOVE(NULL, needle) AS null_list, \
             ARRAY_REMOVE(LIST_DROP_NULLS(ARRAY[NULL]), number) AS empty FROM input", &inputs);
        assert_eq!(output.height(), rows);
        assert_eq!(must_ok(named_column(&output, "dynamic").str(), "removed strings").iter().collect::<Vec<_>>(), [Some("b"), Some("😊"), Some(""), None, Some("a:b"), Some("a:b")][start..start + rows]);
        assert_eq!(column_i64_values(&output, "scalar_pair"), vec![1; rows]);
        let numeric = must_ok(named_column(&output, "numeric").list(), "removed numbers");
        assert_eq!(numeric.inner_dtype(), &DataType::Int64);
        let expected = [vec![None,Some(2)], vec![Some(1),None,Some(1)], vec![Some(1),Some(1),Some(2)], vec![Some(1),None,Some(1),Some(2)], vec![None,Some(2)], vec![Some(1),None,Some(1)]];
        let strings = must_ok(named_column(&output, "broadcast").list(), "broadcast removed strings");
        assert_eq!(strings.inner_dtype(), &DataType::String);
        let expected_strings = [vec![None,Some("b")], vec![Some("a"),None,Some("b"),Some("a")], vec![Some("a"),None,Some("b"),Some("a")], vec![None,Some("b")], vec![Some("a"),None,Some("b"),Some("a")], vec![Some("a"),Some("b"),Some("a")]];
        for row in 0..rows {
            let values = must_some(numeric.get_as_series(row), "removed numeric row");
            assert_eq!(must_ok(values.i64(), "numeric values").iter().collect::<Vec<_>>(), expected[start + row]);
            let values = must_some(strings.get_as_series(row), "removed string row");
            assert_eq!(must_ok(values.str(), "string values").iter().collect::<Vec<_>>(), expected_strings[start + row]);
        }
        let nulls = must_ok(named_column(&output, "null_list").list(), "NULL list output");
        assert_eq!(nulls.inner_dtype(), &DataType::Null);
        assert_eq!(nulls.null_count(), rows);
        let empty = must_ok(named_column(&output, "empty").list(), "empty removed lists");
        assert_eq!(empty.inner_dtype(), &DataType::Null);
        for list in empty.amortized_iter() { assert_eq!(must_some(list, "empty list row").as_ref().len(), 0); }
    }
}

#[test]
fn array_remove_preserves_source_dtypes_during_numeric_promotion_and_date_comparison() {
    let frame = must_ok(df! { "needle" => [1.5_f64,2.0], "day" => ["2026-11-06","2026-11-07"] }, "removal type inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input", input);
        let output = execute("SELECT ARRAY_REMOVE(ARRAY[CAST(1 AS BIGINT),2,1], needle) AS numeric, ARRAY_REMOVE(ARRAY[TRUE,NULL,FALSE,TRUE], 1) AS booleans, ARRAY_REMOVE(ARRAY[NULL,NULL], 1) AS retained_nulls, ARRAY_REMOVE(ARRAY[NULL,NULL], NULL) AS removed_nulls, ARRAY_REMOVE(ARRAY[DATE '2026-11-06', DATE '2026-11-07', DATE '2026-11-06'], CAST(day AS DATE)) AS dates FROM input", &inputs);
        for (name, dtype) in [("numeric", DataType::Int64), ("booleans", DataType::Boolean), ("retained_nulls", DataType::Null), ("removed_nulls", DataType::Null), ("dates", DataType::Date)] {
            assert_eq!(named_column(&output, name).dtype(), &DataType::List(Box::new(dtype)), "{name}");
        }
        let numeric = must_ok(named_column(&output, "numeric").list(), "promoted removal output");
        for (row, expected) in [vec![Some(1),Some(2),Some(1)], vec![Some(1),Some(1)]].iter().enumerate().take(rows) {
            let values = must_some(numeric.get_as_series(row), "promoted removal row");
            assert_eq!(&must_ok(values.i64(), "preserved integers").iter().collect::<Vec<_>>(), expected);
        }
        for list in must_ok(named_column(&output, "booleans").list(), "Boolean removal").amortized_iter() {
            assert_eq!(must_ok(must_some(list, "Boolean row").as_ref().bool(), "Boolean values").iter().collect::<Vec<_>>(), [None,Some(false)]);
        }
        let details = execute("SELECT ARRAY_LENGTH(ARRAY_REMOVE(ARRAY[NULL,NULL], 1)) AS kept, ARRAY_LENGTH(ARRAY_REMOVE(ARRAY[NULL,NULL], NULL)) AS removed, CAST(LIST_FIRST(ARRAY_REMOVE(ARRAY[DATE '2026-11-06', DATE '2026-11-07', DATE '2026-11-06'], CAST(day AS DATE))) AS VARCHAR) AS first_day, ARRAY_LENGTH(ARRAY_REMOVE(ARRAY[DATE '2026-11-06', DATE '2026-11-07', DATE '2026-11-06'], CAST(day AS DATE))) AS date_count FROM input", &inputs);
        assert_eq!(column_i64_values(&details, "kept"), vec![2; rows]);
        assert_eq!(column_i64_values(&details, "removed"), vec![0; rows]);
        assert_eq!(must_ok(named_column(&details, "first_day").str(), "remaining dates").iter().collect::<Vec<_>>(), [Some("2026-11-07"),Some("2026-11-06")][..rows]);
        assert_eq!(column_i64_values(&details, "date_count"), [1,2][..rows]);
    }
}

#[test]
fn array_remove_rejects_scalar_sources_and_incompatible_values_even_for_empty_input() {
    let frame = must_ok(df! { "text" => ["a"], "number" => [1_i64] }, "removal error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for arguments in ["text,text", "number,number", "ARRAY[1],text", "ARRAY['a'],number", "ARRAY[1],missing"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT ARRAY_REMOVE({arguments}) FROM input"), &inputs).is_err(), "{arguments}");
        }
    }
}

#[test]
fn array_null_count_alias_counts_nulls() {
    let result = execute(
        "SELECT ARRAY_NULL_COUNT(ARRAY[NULL, 'b', NULL]) AS nulls \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "nulls").get(0), "nulls").try_extract::<i64>(),
            "extract null count"
        ),
        2
    );
}

#[test]
fn array_fill_null_replace_and_count_aliases_work() {
    let result = execute(
        "SELECT ARRAY_JOIN(ARRAY_FILL_NULL(ARRAY[NULL, 'b'], 'x'), '-') AS filled, \
                ARRAY_JOIN(ARRAY_REPLACE(ARRAY['a', 'b', 'a'], 'a', 'x'), '-') AS replaced, \
                ARRAY_COUNT(ARRAY['a', 'b', 'a'], 'a') AS matches \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "filled").get(0), "filled").get_str(),
        Some("x-b")
    );
    assert_eq!(
        must_ok(named_column(&result, "replaced").get(0), "replaced").get_str(),
        Some("x-b-x")
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "matches").get(0), "matches")
                .try_extract::<u32>(),
            "extract count"
        ),
        2
    );
}

#[test]
fn list_fill_aliases_broadcast_row_values_and_preserve_null_lists() {
    let mut frame = must_ok(df! { "text" => [Some("a"),None,Some("b"),Some("")], "replacement" => [Some("x"),Some("y"),None,Some("😊")] }, "fill inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(), 4, &DataType::Null).into()), "NULL list input");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2, 2)), "chunked fill input");
    for (input, start) in [(frame.clone(),0), (frame.head(Some(1)),0), (frame.head(Some(0)),0), (frame.slice(1,2),1), (chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_FILL_NULL", "ARRAY_FILL_NULL"] {
            let output = execute(&format!(
                "SELECT {function}(ARRAY[text,NULL,text], replacement) AS dynamic, \
                 {function}(ARRAY['a',NULL,'a'], replacement) AS broadcast, \
                 {function}(ARRAY[text,NULL], 'fixed') AS scalar_fill, \
                 {function}(ARRAY[NULL,NULL], replacement) AS all_null, \
                 {function}(LIST_DROP_NULLS(ARRAY[NULL]), replacement) AS empty, \
                 {function}(NULL, replacement) AS null_list, {function}(untyped, replacement) AS null_column FROM input"
            ), &inputs);
            assert_eq!(output.height(), rows);
            for name in ["dynamic", "broadcast", "scalar_fill", "all_null", "empty", "null_list", "null_column"] {
                assert_eq!(named_column(&output, name).dtype(), &DataType::List(Box::new(DataType::String)), "{function}: {name}");
            }
            let expected = [vec![Some("a"),Some("x"),Some("a")], vec![Some("y");3], vec![Some("b"),None,Some("b")], vec![Some(""),Some("😊"),Some("")]];
            for row in 0..rows {
                let index = start + row;
                let strings = |name| must_some(must_ok(named_column(&output, name).list(), name).get_as_series(row), "filled list row");
                assert_eq!(must_ok(strings("dynamic").str(), "dynamic values").iter().collect::<Vec<_>>(), expected[index]);
                assert_eq!(must_ok(strings("broadcast").str(), "broadcast values").iter().collect::<Vec<_>>(), [Some("a"), [Some("x"),Some("y"),None,Some("😊")][index], Some("a")]);
                let text = [Some("a"),None,Some("b"),Some("")][index];
                assert_eq!(must_ok(strings("scalar_fill").str(), "scalar fill values").iter().collect::<Vec<_>>(), [text.or(Some("fixed")),Some("fixed")]);
                assert_eq!(must_ok(strings("all_null").str(), "all-NULL values").iter().collect::<Vec<_>>(), vec![[Some("x"),Some("y"),None,Some("😊")][index];2]);
                assert_eq!(strings("empty").len(), 0);
            }
            for name in ["null_list", "null_column"] { assert_eq!(named_column(&output, name).null_count(), rows); }
        }
    }
}

#[test]
fn list_fill_aliases_promote_numeric_types_even_without_null_elements_and_keep_logical_types() {
    let frame = must_ok(df! { "replacement" => [Some(1.5_f64),None], "flag" => [Some(false),None], "day" => ["2026-11-06","2026-11-07"] }, "fill type inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_FILL_NULL", "ARRAY_FILL_NULL"] {
            let output = execute(&format!("SELECT {function}(ARRAY[CAST(1 AS BIGINT),NULL,2], replacement) AS numeric, {function}(ARRAY[CAST(1 AS BIGINT),2], replacement) AS no_nulls, {function}(ARRAY[TRUE,NULL,FALSE], flag) AS booleans, {function}(ARRAY[DATE '2026-11-05',NULL], CAST(day AS DATE)) AS dates, {function}(ARRAY[CAST(1 AS BIGINT),NULL], NULL) AS unchanged, {function}(ARRAY[NULL,NULL], NULL) AS null_elements, {function}(ARRAY[NULL], CAST(7 AS BIGINT)) AS scalar_pair FROM input"), &inputs);
            for (name, dtype) in [("numeric",DataType::Float64), ("no_nulls",DataType::Float64), ("booleans",DataType::Boolean), ("dates",DataType::Date), ("unchanged",DataType::Int64), ("null_elements",DataType::Null)] {
                assert_eq!(named_column(&output, name).dtype(), &DataType::List(Box::new(dtype)), "{function}: {name}");
            }
            for row in 0..rows {
                let list = |name| must_some(must_ok(named_column(&output, name).list(), name).get_as_series(row), "typed fill row");
                assert_eq!(must_ok(list("numeric").f64(), "numeric fill").iter().collect::<Vec<_>>(), [Some(1.0), [Some(1.5),None][row],Some(2.0)]);
                assert_eq!(must_ok(list("no_nulls").f64(), "promoted non-NULL values").iter().collect::<Vec<_>>(), [Some(1.0),Some(2.0)]);
                assert_eq!(must_ok(list("booleans").bool(), "Boolean fill").iter().collect::<Vec<_>>(), [Some(true),[Some(false),None][row],Some(false)]);
                assert_eq!(must_ok(list("unchanged").i64(), "NULL replacement").iter().collect::<Vec<_>>(), [Some(1),None]);
                assert_eq!(must_ok(list("scalar_pair").i64(), "scalar fill value").iter().collect::<Vec<_>>(), [Some(7)]);
                assert_eq!(list("null_elements").null_count(), 2);
            }
            let dates = execute(&format!("SELECT CAST(LIST_LAST({function}(ARRAY[DATE '2026-11-05',NULL], CAST(day AS DATE))) AS VARCHAR) AS last_day FROM input"), &inputs);
            assert_eq!(must_ok(named_column(&dates, "last_day").str(), "filled date").iter().collect::<Vec<_>>(), [Some("2026-11-06"),Some("2026-11-07")][..rows]);
        }
    }
}

#[test]
fn list_fill_aliases_reject_scalar_sources_and_missing_columns_on_empty_input() {
    let frame = must_ok(df! { "text" => ["a"], "number" => [1_i64] }, "fill error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["LIST_FILL_NULL", "ARRAY_FILL_NULL"] {
            for arguments in ["text,text", "number,number", "TRUE,FALSE", "ARRAY[1],missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"), &inputs).is_err(), "{function}({arguments})");
            }
        }
    }
}

#[test]
fn list_slice_family_propagates_scalar_null_bounds_with_typed_cardinality() {
    let mut frame = must_ok(df! { "text" => [Some("a,b"), Some("c,d"), None], "position" => [Some(1_i64), None, Some(2)] }, "nullable slice bounds");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 3, &DataType::Null).into()), "Null-typed slice bound");
    for input in [frame.clone(), frame.head(Some(1)), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for expression in [
            "LIST_HEAD(ARRAY['a','b'], NULL)", "LIST_TAIL(ARRAY['a','b'], NULL)",
            "LIST_SLICE(ARRAY['a','b'], NULL, 1)", "ARRAY_SLICE(ARRAY['a','b'], 1, NULL)",
            "ARRAY_INSERT(ARRAY['a','b'], NULL, 'x')", "ARRAY_INSERT(ARRAY['a','b'], untyped, 'x')",
            "LIST_HEAD(SPLIT(text, ','), NULL)", "LIST_TAIL(SPLIT(text, ','), NULL)",
            "LIST_SLICE(SPLIT(text, ','), NULL, position)", "LIST_SLICE(SPLIT(text, ','), position, NULL)",
            "LIST_HEAD(ARRAY['a','b'], untyped)",
            "LIST_SLICE(SPLIT(text, ','), untyped, position)", "LIST_SLICE(SPLIT(text, ','), position, untyped)"
        ] {
            let output = execute(&format!("SELECT {expression} AS result FROM input"), &inputs);
            let lists = must_ok(named_column(&output, "result").list(), "nullable slice result");
            assert_eq!(lists.len(), rows, "{expression}");
            assert_eq!(lists.null_count(), rows, "{expression}");
            assert_eq!(lists.inner_dtype(), &DataType::String, "{expression}");
        }
        let numeric = execute("SELECT LIST_HEAD(ARRAY[CAST(1 AS BIGINT),2], untyped) AS result FROM input", &inputs);
        let lists = must_ok(named_column(&numeric, "result").list(), "nullable numeric slice");
        assert_eq!(lists.len(), rows);
        assert_eq!(lists.null_count(), rows);
        assert_eq!(lists.inner_dtype(), &DataType::Int64);
    }
}

#[test]
fn nullable_slice_columns_keep_nonnull_values_and_single_null_rows_consistent() {
    let frame = must_ok(df! { "text" => ["a,b", "c,d", "e,f"], "position" => [Some(1_i64), None, Some(2)] }, "mixed slice bounds");
    for (input, start, rows) in [(frame.clone(), 0, 3), (frame.slice(1, 1), 1, 1)] {
        let inputs = single_table("input", input);
        for (expression, expected) in [
            ("ARRAY_JOIN(LIST_HEAD(SPLIT(text, ','), position), ':')", [Some("a"), None, Some("e:f")]),
            ("ARRAY_JOIN(LIST_TAIL(SPLIT(text, ','), position), ':')", [Some("b"), None, Some("e:f")]),
            ("ARRAY_JOIN(LIST_SLICE(SPLIT(text, ','), position, 1), ':')", [Some("a"), None, Some("")]),
            ("ARRAY_JOIN(ARRAY_INSERT(SPLIT(text, ','), position, 'x'), ':')", [Some("x:a:b"), None, Some("e:x:f")])
        ] {
            let output = execute(&format!("SELECT {expression} AS result FROM input"), &inputs);
            assert_eq!(must_ok(named_column(&output, "result").str(), "mixed slice values").iter().collect::<Vec<_>>(), expected[start..start + rows], "{expression}");
        }
    }
}

#[test]
fn null_slice_bounds_do_not_mask_source_binding_or_literal_bound_errors() {
    let frame = must_ok(df! { "position" => [1_i64, 2] }, "invalid nullable slices");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for expression in ["LIST_HEAD(position, NULL)", "LIST_SLICE(missing, NULL, 1)", "LIST_SLICE(ARRAY[1], NULL, missing)", "ARRAY_INSERT(ARRAY[1], 0, NULL)"] {
            let query = format!("SELECT {expression} FROM input");
            assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
        }
    }
}

#[test]
fn array_insert_preserves_empty_cardinality_across_scalar_and_column_arguments() {
    let frame = must_ok(df! {
        "position" => [1_i64, 2], "value" => [Some("x"), None], "text" => [Some("a,b"), None]
    }, "empty insertion source");
    let inputs = single_table("input", frame.head(Some(0)));
    for expression in [
        "ARRAY_INSERT(ARRAY['a','b'], position, 'x')",
        "ARRAY_INSERT(ARRAY['a','b'], 2, value)",
        "ARRAY_INSERT(SPLIT(text, ','), 2, 'x')",
        "ARRAY_INSERT(SPLIT(text, ','), position, value)"
    ] {
        let output = execute(&format!("SELECT {expression} AS result FROM input"), &inputs);
        let lists = must_ok(named_column(&output, "result").list(), "empty inserted lists");
        assert_eq!(lists.len(), 0, "{expression}");
        assert_eq!(lists.inner_dtype(), &DataType::String, "{expression}");
    }
    let populated = single_table("input", frame);
    let filtered = execute(
        "SELECT ARRAY_INSERT(ARRAY['a','b'], position, 'x') AS result FROM input WHERE position > 100",
        &populated,
    );
    assert_eq!(must_ok(named_column(&filtered, "result").list(), "filtered empty inserts").len(), 0);
    assert!(seaglass_sql::engine::statement_translator::execute(
        "SELECT ARRAY_INSERT(ARRAY['a','b'], 0, 'x') FROM input", &inputs
    ).is_err());
}

#[test]
fn list_slice_family_preserves_empty_broadcast_cardinality_and_element_types() {
    let frame = must_ok(df! { "position" => [1_i64, 2] }, "empty list slice source");
    let inputs = single_table("input", frame.head(Some(0)));
    for expression in [
        "LIST_HEAD(ARRAY[CAST(1 AS BIGINT),2], position)",
        "LIST_TAIL(ARRAY[CAST(1 AS BIGINT),2], position)",
        "LIST_SLICE(ARRAY[CAST(1 AS BIGINT),2], position, 1)",
        "ARRAY_SLICE(ARRAY[CAST(1 AS BIGINT),2], 1, position)",
        "LIST_HEAD(ARRAY[CAST(1 AS BIGINT),2], 1)"
    ] {
        let output = execute(&format!("SELECT {expression} AS result FROM input"), &inputs);
        let lists = must_ok(named_column(&output, "result").list(), "empty slices");
        assert_eq!(lists.len(), 0, "{expression}");
        assert_eq!(lists.inner_dtype(), &DataType::Int64, "{expression}");
    }
    assert!(seaglass_sql::engine::statement_translator::execute(
        "SELECT LIST_HEAD(position, 1) FROM input", &inputs
    ).is_err());
}

#[test]
fn array_insert_rejects_nonpositive_computed_positions_before_subtraction() {
    for bad in [0_i64, -1, i64::MIN, i64::MIN.saturating_add(1)] {
        let inputs = single_table("input", must_ok(df! { "position" => [Some(1_i64), None, Some(bad)] }, "invalid insertion positions"));
        assert!(seaglass_sql::engine::statement_translator::execute(
            "SELECT ARRAY_INSERT(ARRAY['a','b'], position, 'x') FROM input", &inputs
        ).is_err(), "position {bad}");
    }
    let inputs = single_table("input", must_ok(df! { "position" => [1_i64] }, "computed insertion positions"));
    for position in ["position - 1", "1 - 1", "CAST('0' AS BIGINT)", "'0'", "'-1'"] {
        let query = format!("SELECT ARRAY_INSERT(ARRAY['a','b'], {position}, 'x') FROM input");
        assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
    }
}

#[test]
fn array_insert_preserves_positive_position_casts_nulls_and_append_behavior() {
    for frame in [
        must_ok(df! { "position" => [Some(1_i64), Some(2), Some(3), Some(9), None] }, "integer insertion positions"),
        must_ok(df! { "position" => [Some("1"), Some("2"), Some("3"), Some("9"), None] }, "text insertion positions"),
        must_ok(df! { "position" => [Some(1.9_f64), Some(2.9), Some(3.9), Some(9.9), None] }, "float insertion positions")
    ] {
        let output = execute(
            "SELECT ARRAY_JOIN(ARRAY_INSERT(ARRAY['a','b'], position, 'x'), ':') AS result FROM input",
            &single_table("input", frame),
        );
        assert_eq!(must_ok(named_column(&output, "result").str(), "inserted values").iter().collect::<Vec<_>>(),
            [Some("x:a:b"), Some("a:x:b"), Some("a:b:x"), Some("a:b:x"), None]);
    }
    let inputs = single_table("input", must_ok(df! { "position" => [-1_i64, 0, 1, 2] }, "filtered insertion positions"));
    let filtered = execute(
        "SELECT ARRAY_JOIN(ARRAY_INSERT(ARRAY['a','b'], position, 'x'), ':') AS result FROM input WHERE position > 0",
        &inputs,
    );
    assert_eq!(must_ok(named_column(&filtered, "result").str(), "filtered inserts").iter().collect::<Vec<_>>(), [Some("x:a:b"), Some("a:x:b")]);
}

#[test]
fn array_insert_adds_a_value_at_a_position() {
    let result = execute(
        "SELECT ARRAY_JOIN(ARRAY_INSERT(ARRAY['a', 'b'], 2, 'x'), '-') AS middle, \
                ARRAY_JOIN(ARRAY_INSERT(ARRAY['a', 'b'], 1, 'x'), '-') AS first, \
                ARRAY_JOIN(ARRAY_INSERT(ARRAY['a', 'b'], 3, 'x'), '-') AS last \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "middle").get(0), "middle").get_str(),
        Some("a-x-b")
    );
    assert_eq!(
        must_ok(named_column(&result, "first").get(0), "first").get_str(),
        Some("x-a-b")
    );
    assert_eq!(
        must_ok(named_column(&result, "last").get(0), "last").get_str(),
        Some("a-b-x")
    );
}

#[test]
fn array_append_and_prepend_add_one_value() {
    let result = execute(
        "SELECT ARRAY_JOIN(ARRAY_APPEND(ARRAY['a', 'b'], 'c'), '-') AS appended, \
                ARRAY_JOIN(ARRAY_PREPEND('c', ARRAY['a', 'b']), '-') AS prepended \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "appended").get(0), "appended").get_str(),
        Some("a-b-c")
    );
    assert_eq!(
        must_ok(named_column(&result, "prepended").get(0), "prepended").get_str(),
        Some("c-a-b")
    );
}

#[test]
fn array_concat_appends_two_lists() {
    let result = execute(
        "SELECT LIST_JOIN(ARRAY_CONCAT(ARRAY['a', 'b'], ARRAY['c', 'd']), '-') AS values, \
                LIST_JOIN(ARRAY_CONCAT(ARRAY['a'], ARRAY['b'], ARRAY['c']), '-') AS third \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-b-c-d")
    );
    assert_eq!(
        must_ok(named_column(&result, "third").get(0), "third").get_str(),
        Some("a-b-c")
    );
}

#[test]
fn array_set_aliases_match_list_helpers() {
    let result = execute(
        "SELECT ARRAY_JOIN(ARRAY_SORT(ARRAY_UNION(ARRAY['a', 'b'], ARRAY['b', 'c'])), '-') AS unioned, \
                ARRAY_JOIN(ARRAY_SORT(ARRAY_INTERSECT(ARRAY['a', 'b'], ARRAY['b', 'c'])), '-') AS common, \
                ARRAY_JOIN(ARRAY_SORT(ARRAY_EXCEPT(ARRAY['a', 'b'], ARRAY['b', 'c'])), '-') AS only_left \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "unioned").get(0), "unioned").get_str(),
        Some("a-b-c")
    );
    assert_eq!(
        must_ok(named_column(&result, "common").get(0), "common").get_str(),
        Some("b")
    );
    assert_eq!(
        must_ok(named_column(&result, "only_left").get(0), "only_left").get_str(),
        Some("a")
    );
}

#[test]
fn array_aliases_cover_join_sort_distinct_and_position() {
    let result = execute(
        "SELECT ARRAY_JOIN(ARRAY_SORT(ARRAY_DISTINCT(ARRAY['b', 'a', 'b'])), '-') AS values, \
                ARRAY_POSITION(ARRAY['a', 'b'], 'b') AS position \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-b")
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "position").get(0), "position")
                .try_extract::<i64>(),
            "extract position"
        ),
        2
    );
}

#[test]
fn array_aliases_match_list_helpers() {
    let result = execute(
        "SELECT ARRAY_LENGTH(ARRAY['a', 'b']) AS n, \
                ARRAY_GET(ARRAY['a', 'b'], 2) AS second, \
                ARRAY_CONTAINS(ARRAY['a', 'b'], 'b') AS present \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "n").get(0), "n").try_extract::<i64>(),
            "extract length"
        ),
        2
    );
    assert_eq!(
        must_ok(named_column(&result, "second").get(0), "second").get_str(),
        Some("b")
    );
    assert_eq!(
        must_ok(named_column(&result, "present").get(0), "present").extract_bool(),
        Some(true)
    );
}

#[test]
fn array_literals_build_lists_per_row() {
    let result = execute(
        "SELECT LIST_JOIN(ARRAY['a', 'b', 'c'], '-') AS values FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-b-c")
    );
}

#[test]
fn lateral_view_posexplode_returns_position_and_value() {
    let result = execute(
        "WITH grouped AS (SELECT dept, ARRAY_AGG(name) AS names FROM employees GROUP BY dept) \
         SELECT dept, pos, name FROM grouped LATERAL VIEW posexplode(names) e AS pos, name ORDER BY dept, pos",
        &tables(),
    );
    assert_eq!(
        column_string_values(&result, "name"),
        vec!["Alice", "Bob", "Eve", "Carol", "Dave"]
    );
    let positions = must_ok(named_column(&result, "pos").i64(), "positions");
    assert_eq!(
        positions.iter().collect::<Vec<_>>(),
        vec![Some(0), Some(1), Some(2), Some(0), Some(1)]
    );
}

#[test]
fn first_value_supports_one_order_by_expression() {
    let result = execute(
        "SELECT name, FIRST_VALUE(name) OVER (PARTITION BY dept ORDER BY salary DESC) AS top \
         FROM employees ORDER BY name",
        &tables(),
    );
    let names = column_string_values(&result, "name");
    let tops = column_string_values(&result, "top");
    assert_eq!(names, vec!["Alice", "Bob", "Carol", "Dave", "Eve"]);
    assert_eq!(tops, vec!["Eve", "Eve", "Dave", "Dave", "Eve"]);
}

#[test]
fn lateral_view_explode_expands_list_rows() {
    let result = execute(
        "WITH grouped AS (SELECT dept, ARRAY_AGG(name) AS names FROM employees GROUP BY dept) \
         SELECT dept, name FROM grouped LATERAL VIEW explode(names) e AS name ORDER BY dept, name",
        &tables(),
    );
    assert_eq!(
        column_string_values(&result, "dept"),
        vec!["Eng", "Eng", "Eng", "Sales", "Sales"]
    );
    assert_eq!(
        column_string_values(&result, "name"),
        vec!["Alice", "Bob", "Eve", "Carol", "Dave"]
    );
}

#[test]
fn native_integer_extraction_preserves_supported_forms_and_rejects_other_expressions() {
    use polars::prelude::{col, lit, NULL};
    for (expression, expected) in [
        (lit(7_i64), 7), (lit(-7_i64), -7), (lit(7_i64).cast(DataType::Int64), 7),
        (lit(8_i64) - lit(3_i64), 5), ((lit(8_i64) - lit(3_i64)) - lit(2_i64), 3)
    ] {
        assert_eq!(must_ok(expression.extract_i64(), "constant integer extraction"), expected);
    }
    for expression in [
        lit(1_i64) + lit(0_i64), lit(2_i64) * lit(1_i64), lit(2_i64) / lit(1_i64), lit(2_i64) % lit(1_i64),
        lit(1_i64).eq(lit(1_i64)), lit(3_i64) - (lit(1_i64) + lit(1_i64)),
        (lit(1_i64) + lit(1_i64)).cast(DataType::Int64), col("lag"), lit(NULL)
    ] {
        assert!(expression.extract_i64().is_err(), "unsupported constant expression {expression:?}");
    }
}

#[test]
fn native_integer_extraction_checks_signed_subtraction_boundaries() {
    use polars::prelude::lit;
    for (expression, expected) in [
        (lit(i64::MIN) - lit(0_i64), i64::MIN), (lit(i64::MAX) - lit(0_i64), i64::MAX),
        (lit(i64::MIN) - lit(i64::MIN), 0), (lit(i64::MAX) - lit(i64::MAX), 0)
    ] {
        assert_eq!(must_ok(expression.extract_i64(), "boundary integer extraction"), expected);
    }
    for expression in [
        lit(i64::MIN) - lit(1_i64), lit(i64::MAX) - lit(-1_i64),
        lit(1_i64) - (lit(i64::MAX) - lit(-1_i64)),
        (lit(i64::MIN) - lit(1_i64)).cast(DataType::Int64)
    ] {
        assert!(expression.extract_i64().is_err(), "overflowing constant expression {expression:?}");
    }
}

#[test]
fn list_difference_aliases_reject_noninteger_and_invalid_lags_without_panicking() {
    let frame = must_ok(df! { "n" => [1_i64, 2, 3] }, "difference lag inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["LIST_DIFF", "ARRAY_DIFF"] {
            for lag in ["1.5", "'1'", "TRUE", "ARRAY[1]", "missing"] {
                let query = format!("SELECT {function}(ARRAY[CAST(1 AS BIGINT),4,10], {lag}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
    for function in ["LIST_DIFF", "ARRAY_DIFF"] {
        let inputs = single_table("input",frame.clone());
        assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}(ARRAY[CAST(1 AS BIGINT),4,10],9223372036854775807 - -1) FROM input"),&inputs).is_err());
    }
}

#[test]
fn list_difference_aliases_preserve_literal_lags_values_and_empty_schemas() {
    let frame = must_ok(df! { "n" => [1_i64, 2, 3] }, "literal difference inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_DIFF", "ARRAY_DIFF"] {
            for (lag, expected) in [("1", [None, Some(3_i64), Some(6)]), ("CAST(1 AS BIGINT)", [None, Some(3), Some(6)]), ("-1", [Some(-3), Some(-6), None]), ("0", [Some(0); 3])] {
                let output = execute(&format!("SELECT {function}(ARRAY[CAST(1 AS BIGINT),4,10], {lag}) AS result FROM input"), &inputs);
                let lists = must_ok(named_column(&output, "result").list(), "difference lists");
                assert_eq!(lists.inner_dtype(), &DataType::Int64);
                assert_eq!(lists.len(), rows);
                for row in 0..rows {
                    let values = must_ok(lists.get_as_series(row).ok_or("missing difference row"), "difference row");
                    assert_eq!(must_ok(values.i64(), "difference integers").iter().collect::<Vec<_>>(), expected);
                }
            }
        }
    }
}

#[test]
fn list_diff_subtracts_adjacent_values() {
    let result = execute(
        "SELECT LIST_SUM(LIST_DIFF(ARRAY_AGG(age), 1)) AS total FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "total").get(0), "total").try_extract::<i64>(),
            "extract diff total"
        ),
        10
    );
}

#[test]
fn list_gather_uses_an_index_list() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_GATHER(SPLIT('a,b,c', ','), SPLIT('2,0', ',')), '-') AS values \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("c-a")
    );
}

#[test]
fn gather_aliases_preserve_nullable_sources_indices_and_broadcast_shapes() {
    let mut frame = must_ok(df! { "text" => [Some("a,b,c"),Some("é,😊"),None,Some("")], "selection" => [Some("2,0"),Some("-1,0"),None,Some("")] }, "gather inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(), 4, &DataType::Null).into()), "NULL gather input");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,2)), "chunked gather input");
    for (input, start) in [(frame.clone(),0), (frame.head(Some(1)),0), (frame.head(Some(0)),0), (frame.slice(1,2),1), (chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_GATHER", "ARRAY_GATHER"] {
            let indices = "CASE WHEN selection = '' THEN LIST_DROP_NULLS(ARRAY[NULL]) ELSE SPLIT(selection, ',') END";
            let output = execute(&format!("SELECT {function}(SPLIT(text, ','), {indices}) AS dynamic, {function}(ARRAY['x',NULL,'z'], {indices}) AS broadcast, {function}(SPLIT(text, ','), ARRAY[0,NULL,-1,99]) AS scalar_indices, {function}(SPLIT(text, ','), ARRAY[NULL,NULL]) AS null_elements, {function}(SPLIT(text, ','), NULL) AS null_indices, {function}(NULL, {indices}) AS null_source, {function}(untyped, {indices}) AS null_column FROM input"), &inputs);
            assert_eq!(output.height(), rows);
            for name in ["dynamic", "broadcast", "scalar_indices", "null_elements", "null_indices"] {
                assert_eq!(named_column(&output, name).dtype(), &DataType::List(Box::new(DataType::String)), "{function}: {name}");
            }
            let dynamic = [Some(vec![Some("c"),Some("a")]), Some(vec![Some("😊"),Some("é")]), None, Some(vec![])];
            let broadcast = [Some(vec![Some("z"),Some("x")]), Some(vec![Some("z"),Some("x")]), None, Some(vec![])];
            let scalar = [Some(vec![Some("a"),None,Some("c"),None]), Some(vec![Some("é"),None,Some("😊"),None]), None, Some(vec![Some(""),None,Some(""),None])];
            for (name, expected) in [("dynamic",dynamic), ("broadcast",broadcast), ("scalar_indices",scalar)] {
                let lists = must_ok(named_column(&output, name).list(), name);
                for row in 0..rows {
                    let actual = lists.get_as_series(row).map(|values| must_ok(values.str(), "gathered strings").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>());
                    let expected = expected[start + row].as_ref().map(|values| values.iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>());
                    assert_eq!(actual, expected, "{function}: {name}, row {row}");
                }
            }
            let null_elements = must_ok(named_column(&output, "null_elements").list(), "NULL index elements");
            for row in 0..rows {
                match null_elements.get_as_series(row) {
                    Some(values) => { assert_ne!(start + row, 2); assert_eq!(values.len(),2); assert_eq!(values.null_count(),2); }
                    None => assert_eq!(start + row, 2),
                }
            }
            assert_eq!(named_column(&output, "null_indices").null_count(), rows);
            for name in ["null_source", "null_column"] {
                assert_eq!(named_column(&output, name).dtype(), &DataType::List(Box::new(DataType::Null)));
                assert_eq!(named_column(&output, name).null_count(), rows);
            }
        }
    }
}

#[test]
fn gather_aliases_keep_empty_and_logical_element_types_and_bound_signed_extrema() {
    let frame = must_ok(df! { "low" => [i64::MIN,-1], "high" => [i64::MAX,0] }, "gather boundaries");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_GATHER", "ARRAY_GATHER"] {
            let output = execute(&format!("SELECT {function}(ARRAY[CAST(10 AS BIGINT),NULL,30], ARRAY[low,high,NULL]) AS numeric, {function}(ARRAY[TRUE,NULL,FALSE], ARRAY[-1,0,1,1]) AS booleans, {function}(ARRAY[DATE '2026-11-06',NULL,DATE '2026-11-07'], ARRAY[-1,0]) AS dates, {function}(ARRAY[CAST(1 AS BIGINT)], LIST_DROP_NULLS(ARRAY[NULL])) AS empty_indices, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)]), ARRAY[-1,0,NULL]) AS empty_source, {function}(ARRAY[NULL,NULL], ARRAY[0,-1]) AS null_values FROM input"), &inputs);
            for (name, dtype) in [("numeric",DataType::Int64), ("booleans",DataType::Boolean), ("dates",DataType::Date), ("empty_indices",DataType::Int64), ("empty_source",DataType::Int64), ("null_values",DataType::Null)] {
                assert_eq!(named_column(&output, name).dtype(), &DataType::List(Box::new(dtype)), "{function}: {name}");
            }
            for row in 0..rows {
                let list = |name| must_some(must_ok(named_column(&output, name).list(), name).get_as_series(row), "gathered row");
                assert_eq!(must_ok(list("numeric").i64(), "signed gather").iter().collect::<Vec<_>>(), [vec![None,None,None],vec![Some(30),Some(10),None]][row]);
                assert_eq!(must_ok(list("booleans").bool(), "Boolean gather").iter().collect::<Vec<_>>(), [Some(false),Some(true),None,None]);
                assert_eq!(list("empty_indices").len(), 0);
                assert_eq!(must_ok(list("empty_source").i64(), "empty source gather").iter().collect::<Vec<_>>(), [None;3]);
                assert_eq!(list("null_values").null_count(), 2);
            }
            let dates = execute(&format!("SELECT CAST(LIST_FIRST({function}(ARRAY[DATE '2026-11-06',DATE '2026-11-07'], ARRAY[-1,0])) AS VARCHAR) AS first_day FROM input"), &inputs);
            assert_eq!(must_ok(named_column(&dates, "first_day").str(), "gathered date").iter().collect::<Vec<_>>(), vec![Some("2026-11-07");rows]);
        }
    }
}

#[test]
fn gather_aliases_reject_nonlist_sources_indices_and_missing_bindings() {
    let frame = must_ok(df! { "text" => ["a,b"], "number" => [1_i64] }, "gather errors");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["LIST_GATHER", "ARRAY_GATHER"] {
            for arguments in ["text,ARRAY[0]", "number,ARRAY[0]", "TRUE,ARRAY[0]", "ARRAY[1],text", "ARRAY[1],number", "ARRAY[1],TRUE", "missing,ARRAY[0]", "ARRAY[1],missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"), &inputs).is_err(), "{function}({arguments})");
            }
        }
    }
    let inputs = single_table("input", frame);
    for function in ["LIST_GATHER", "ARRAY_GATHER"] {
        for (indices, expected) in [("ARRAY['1','bad','-1']",vec![Some(20),None,Some(30)]), ("ARRAY[1.9,-1.0]",vec![Some(20),Some(30)]), ("ARRAY[TRUE,FALSE]",vec![Some(20),Some(10)])] {
            let output = execute(&format!("SELECT {function}(ARRAY[CAST(10 AS BIGINT),20,30],{indices}) AS values FROM input"), &inputs);
            let values = must_some(must_ok(named_column(&output, "values").list(), "index cast output").get_as_series(0), "index cast row");
            assert_eq!(must_ok(values.i64(), "cast-index values").iter().collect::<Vec<_>>(), expected, "{function}: {indices}");
        }
    }
}

#[test]
fn list_position_returns_one_based_position() {
    let result = execute(
        "SELECT LIST_POSITION(SPLIT('a,b,c', ','), 'b') AS position \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "position").get(0), "position")
                .try_extract::<i64>(),
            "extract position"
        ),
        2
    );
    let missing = execute(
        "SELECT LIST_POSITION(SPLIT('a,b,c', ','), 'z') AS position \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert!(missing.column("position").is_ok());
    assert!(named_column(&missing, "position").is_null().all());
}

#[test]
fn list_position_aliases_search_per_row_and_broadcast_without_losing_nulls() {
    let mut frame = must_ok(df! {
        "text" => [Some("a,b,a"), Some("é,😊,é"), Some(""), None, Some("a,b"), Some("a,b")],
        "needle" => [Some("a"), Some("😊"), Some(""), Some("a"), Some("z"), None],
        "number" => [Some(2_i64), Some(9), None, Some(1), Some(2), Some(1)]
    }, "position inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(), 6, &DataType::Null).into()), "NULL position input");
    let mut chunked = frame.head(Some(3));
    must_ok(chunked.vstack_mut(&frame.slice(3, 3)), "chunked position input");
    for input in [frame.clone(), frame.head(Some(1)), frame.head(Some(0)), frame.slice(3, 3), chunked] {
        let start = if input.height() == 3 { 3 } else { 0 };
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_POSITION", "ARRAY_POSITION"] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ','), needle) AS dynamic, \
                 {function}(ARRAY['a','😊','a',''], needle) AS broadcast, \
                 {function}(ARRAY[1,NULL,2,1], number) AS numeric, \
                 {function}(ARRAY[1,NULL,2,1], 2) AS scalar_pair, \
                 {function}(SPLIT(text, ','), 'b') AS scalar_needle, \
                 {function}(ARRAY[1,NULL], NULL) AS null_needle, \
                 {function}(ARRAY[NULL,NULL], number) AS null_elements, \
                 {function}(LIST_DROP_NULLS(ARRAY[NULL]), number) AS empty, \
                 {function}(NULL, needle) AS null_list, {function}(untyped, needle) AS null_column FROM input"
            ), &inputs);
            assert_eq!(output.height(), rows);
            for (name, expected) in [
                ("dynamic", vec![Some(1), Some(2), Some(1), None, None, None]),
                ("broadcast", vec![Some(1), Some(2), Some(4), Some(1), None, None]),
                ("numeric", vec![Some(3), None, Some(2), Some(1), Some(3), Some(1)]),
                ("scalar_pair", vec![Some(3); 6]),
                ("scalar_needle", vec![Some(2), None, None, None, Some(2), Some(2)]),
                ("null_needle", vec![Some(2); 6]), ("null_elements", vec![None, None, Some(1), None, None, None]),
                ("empty", vec![None; 6]), ("null_list", vec![None; 6]), ("null_column", vec![None; 6]),
            ] {
                assert_eq!(named_column(&output, name).dtype(), &DataType::Int64, "{function}: {name}");
                assert_eq!(must_ok(named_column(&output, name).i64(), name).iter().collect::<Vec<_>>(), expected[start..start + rows], "{function}: {name}");
            }
        }
    }
}

#[test]
fn list_positions_compare_numeric_boolean_and_date_elements_and_reject_incompatible_types() {
    let inputs = single_table("input", must_ok(df! { "number" => [1_i64, 2], "text" => ["1", "2"], "day" => ["2026-11-06", "2026-11-07"], "unsigned" => [u64::MAX, 1] }, "position types"));
    for function in ["LIST_POSITION", "ARRAY_POSITION"] {
        for (arguments, expected) in [
            ("ARRAY[1.5,2.0], number", vec![None, Some(2)]),
            ("ARRAY[TRUE,NULL,FALSE,TRUE], FALSE", vec![Some(3); 2]),
            ("ARRAY[CAST('2026-11-06' AS DATE),CAST('2026-11-07' AS DATE)], CAST('2026-11-07' AS DATE)", vec![Some(2); 2]),
            ("ARRAY[CAST(day AS DATE),CAST('2026-11-08' AS DATE)], CAST(day AS DATE)", vec![Some(1); 2]),
            ("ARRAY[unsigned], CAST(1 AS BIGINT)", vec![None, Some(1)]),
        ] {
            let output = execute(&format!("SELECT {function}({arguments}) AS position FROM input"), &inputs);
            assert_eq!(must_ok(named_column(&output, "position").i64(), "position type").iter().collect::<Vec<_>>(), expected, "{function}({arguments})");
        }
        for frame in [inputs["input"].clone(), inputs["input"].head(Some(0))] {
            let inputs = single_table("input", frame);
            for arguments in ["number, number", "text, text", "ARRAY[1], text", "ARRAY['a'], number", "ARRAY[TRUE], number"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"), &inputs).is_err(), "{function}({arguments})");
            }
        }
    }
}

#[test]
fn null_element_counts_distinguish_null_lists_empty_lists_and_null_elements() {
    let mut frame = must_ok(df! { "text" => [Some("a,b"), Some(""), None, Some("😊")] }, "NULL count inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed count source");
    for input in [frame.clone(), frame.head(Some(1)), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_NULL_COUNT", "ARRAY_NULL_COUNT"] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ',')) AS dynamic, {function}(ARRAY[1,NULL,2,NULL]) AS numeric, \
                 {function}(ARRAY['',NULL,'😊','']) AS strings, {function}(ARRAY[TRUE,NULL,FALSE]) AS booleans, \
                 {function}(ARRAY[NULL,NULL]) AS all_null, {function}(LIST_DROP_NULLS(ARRAY[NULL])) AS empty, \
                 {function}(ARRAY[0,0]) AS zeros, {function}(NULL) AS null_literal, {function}(untyped) AS null_column FROM input"
            ), &inputs);
            for (name, expected) in [
                ("dynamic", vec![Some(0_i64), Some(0), None, Some(0)]),
                ("numeric", vec![Some(2); 4]), ("strings", vec![Some(1); 4]), ("booleans", vec![Some(1); 4]),
                ("all_null", vec![Some(2); 4]), ("empty", vec![Some(0); 4]), ("zeros", vec![Some(0); 4]),
                ("null_literal", vec![None; 4]), ("null_column", vec![None; 4])
            ] {
                assert_eq!(must_ok(named_column(&output, name).i64(), name).iter().collect::<Vec<_>>(), expected[..rows], "{function}: {name}");
            }
        }
    }
}

#[test]
fn null_element_counts_preserve_source_type_and_binding_errors_on_empty_input() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "NULL count error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["LIST_NULL_COUNT", "ARRAY_NULL_COUNT"] {
            for operand in ["text", "n", "TRUE", "DATE '1970-01-03'", "missing"] {
                let query = format!("SELECT {function}({operand}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_null_count_counts_null_elements() {
    let result = execute(
        "SELECT LIST_NULL_COUNT(ARRAY_AGG(NULLIF(name, 'Alice'))) AS nulls \
         FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "nulls").get(0), "nulls").try_extract::<i64>(),
            "extract null count"
        ),
        1
    );
}

#[test]
fn gather_every_broadcasts_scalar_lists_over_nullable_stride_and_offset_columns() {
    let frame = must_ok(df! { "n" => [Some(1_i64), Some(2), None, Some(3)], "offset" => [Some(0_i64), Some(1), Some(0), None] }, "gather parameters");
    for (input, start) in [(frame.clone(), 0), (frame.head(Some(1)), 0), (frame.head(Some(0)), 0), (frame.slice(2, 1), 2)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for (parameters, expected) in [
            ("n", [Some("a:b:c:d"), Some("a:c"), None, Some("a:d")]),
            ("n, offset", [Some("a:b:c:d"), Some("b:d"), None, None]),
            ("2, offset", [Some("a:c"), Some("b:d"), Some("a:c"), None]),
            ("2, 1", [Some("b:d"); 4]), ("NULL, offset", [None; 4]), ("n, NULL", [None; 4])
        ] {
            let output = execute(&format!(
                "SELECT LIST_GATHER_EVERY(ARRAY['a','b','c','d'], {parameters}) AS raw, \
                 LIST_JOIN(LIST_GATHER_EVERY(ARRAY['a','b','c','d'], {parameters}), ':') AS joined FROM input"
            ), &inputs);
            let lists = must_ok(named_column(&output, "raw").list(), "gathered lists");
            assert_eq!(lists.inner_dtype(), &DataType::String);
            assert_eq!(lists.len(), rows);
            assert_eq!(must_ok(named_column(&output, "joined").str(), "gathered text").iter().collect::<Vec<_>>(), expected[start..start + rows]);
        }
    }
}

#[test]
fn gather_every_retains_nullable_elements_and_null_list_schemas() {
    let mut frame = must_ok(df! { "n" => [Some(1_i64), Some(2), None, Some(3)], "offset" => [Some(0_i64), Some(1), Some(0), None] }, "typed gather parameters");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed gather source");
    for (input, start) in [(frame.clone(), 0), (frame.head(Some(1)), 0), (frame.head(Some(0)), 0), (frame.slice(2, 1), 2)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        let output = execute(
            "SELECT LIST_GATHER_EVERY(ARRAY[CAST(1 AS BIGINT),NULL,3,4], n, offset) AS numeric, \
             LIST_GATHER_EVERY(ARRAY[TRUE,NULL,FALSE,TRUE], n, offset) AS booleans, \
             LIST_GATHER_EVERY(NULL, n, offset) AS null_literal, LIST_GATHER_EVERY(untyped, n, offset) AS null_column, \
             LIST_GATHER_EVERY(SPLIT(CAST(NULL AS VARCHAR), ','), n, offset) AS null_text FROM input", &inputs);
        let numeric = must_ok(named_column(&output, "numeric").list(), "gathered numeric lists");
        let booleans = must_ok(named_column(&output, "booleans").list(), "gathered Boolean lists");
        assert_eq!(numeric.inner_dtype(), &DataType::Int64);
        assert_eq!(booleans.inner_dtype(), &DataType::Boolean);
        assert_eq!(numeric.len(), rows);
        assert_eq!(booleans.len(), rows);
        let expected_numeric = [Some(vec![Some(1_i64), None, Some(3), Some(4)]), Some(vec![None, Some(4)]), None, None];
        let expected_boolean = [Some(vec![Some(true), None, Some(false), Some(true)]), Some(vec![None, Some(true)]), None, None];
        for row in 0..rows {
            assert_eq!(numeric.get_as_series(row).map(|values| must_ok(values.i64(), "gathered integers").iter().collect::<Vec<_>>()), expected_numeric[start + row], "numeric row {row}");
            assert_eq!(booleans.get_as_series(row).map(|values| must_ok(values.bool(), "gathered booleans").iter().collect::<Vec<_>>()), expected_boolean[start + row], "Boolean row {row}");
        }
        for (name, dtype) in [("null_literal", DataType::Null), ("null_column", DataType::Null), ("null_text", DataType::String)] {
            let lists = must_ok(named_column(&output, name).list(), "NULL gathered lists");
            assert_eq!(lists.inner_dtype(), &dtype);
            assert_eq!(lists.len(), rows);
            assert_eq!(lists.null_count(), rows);
        }
    }
}

#[test]
fn native_gather_every_rejects_incompatible_lengths_before_null_shortcuts() {
    use polars::prelude::{IntoLazy, col, lit, NULL};
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;
    let inputs = single_table("input", must_ok(df! { "text" => ["a,b", "c,d", "e,f", "g,h"], "n" => [1_i64, 2, 1, 2], "offset" => [0_i64, 0, 1, 1] }, "gather shape inputs"));
    let frame = execute("SELECT SPLIT(text, ',') AS items, n, offset FROM input", &inputs);
    let short_n = col("n").slice(lit(0_i64), lit(2_i64));
    let short_offset = col("offset").slice(lit(0_i64), lit(3_i64));
    for expression in [
        col("items").list().gather_every(short_n.clone(), short_offset.clone()),
        col("items").list().gather_every(lit(NULL), short_offset.clone()),
        lit(NULL).cast(DataType::List(Box::new(DataType::String))).list().gather_every(short_n, short_offset),
        col("items").slice(lit(0_i64), lit(0_i64)).list().gather_every(col("n"), lit(0_i64))
    ] {
        assert!(frame.clone().lazy().select([expression]).collect_in_memory().is_err());
    }
}

#[test]
fn gather_every_preserves_invalid_type_binding_and_stride_errors() {
    let frame = must_ok(df! { "text" => ["a,b", "c,d"], "n" => [1_i64, 2] }, "gather error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for arguments in ["text, 1", "n, NULL", "NULL, missing", "missing, 1", "NULL, ARRAY[1]", "NULL, 1, ARRAY[1]", "NULL, -1", "NULL, 1, -1"] {
            let query = format!("SELECT LIST_GATHER_EVERY({arguments}) FROM input");
            assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
        }
    }
    let inputs = single_table("input", frame);
    assert!(seaglass_sql::engine::statement_translator::execute("SELECT LIST_GATHER_EVERY(SPLIT(text, ','), 0) FROM input", &inputs).is_err());
}

#[test]
fn list_gather_every_takes_every_nth_value() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_GATHER_EVERY(SPLIT('a,b,c,d', ','), 2), '-') AS values \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-c")
    );
}

#[test]
fn native_shift_handles_signed_extrema_without_losing_dtype_or_fill_values() {
    use polars::prelude::ChunkShiftFill;
    let frame = must_ok(df! {
        "n" => [Some(1_i64), None, Some(3)], "float" => [Some(1.5_f64), None, Some(-2.5)],
        "text" => [Some("x"), None, Some("😊")], "flag" => [Some(true), None, Some(false)]
    }, "native shift boundaries");
    for input in [frame.clone(), frame.head(Some(0))] {
        for column in input.columns() {
            for periods in [i64::MIN, i64::MAX] {
                let output = column.as_materialized_series().shift(periods);
                assert_eq!(output.dtype(), column.dtype());
                assert_eq!(output.len(), input.height());
                assert_eq!(output.null_count(), input.height());
            }
        }
        for periods in [i64::MIN, i64::MAX] {
            let output = must_ok(named_column(&input, "n").i64(), "shift fill source").shift_and_fill(periods, Some(7_i64));
            assert_eq!(output.iter().collect::<Vec<_>>(), vec![Some(7); input.height()]);
        }
    }
}

#[test]
fn list_shift_aliases_preserve_padding_null_periods_and_element_schemas() {
    let mut frame = must_ok(df! {
        "text" => [Some("a,b,c"), Some("é,😊"), Some(""), Some("unused"), None, Some("x,y,z"), Some("u"), Some("v")],
        "n" => [Some(1_i64), Some(-1), Some(0), None, Some(3), Some(-3), Some(i64::MIN), Some(i64::MAX)]
    }, "shift inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 8, &DataType::Null).into()), "Null-typed shift source");
    let numeric = [Some(vec![None, Some(1_i64), None]), Some(vec![None, Some(3), None]), Some(vec![Some(1), None, Some(3)]), None,
        Some(vec![None; 3]), Some(vec![None; 3]), Some(vec![None; 3]), Some(vec![None; 3])];
    let booleans = [Some(vec![None, Some(true), None]), Some(vec![None, Some(false), None]), Some(vec![Some(true), None, Some(false)]), None,
        Some(vec![None; 3]), Some(vec![None; 3]), Some(vec![None; 3]), Some(vec![None; 3])];
    for (input, start) in [(frame.clone(), 0), (frame.head(Some(1)), 0), (frame.head(Some(0)), 0), (frame.slice(3, 1), 3)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_SHIFT", "ARRAY_SHIFT"] {
            let output = execute(&format!(
                "SELECT LIST_JOIN({function}(SPLIT(text, ','), n), ':', 'x') AS dynamic, \
                 {function}(ARRAY[CAST(1 AS BIGINT),NULL,3], n) AS numeric, {function}(ARRAY[TRUE,NULL,FALSE], n) AS booleans, \
                 {function}(NULL, n) AS null_literal, {function}(untyped, n) AS null_column, \
                 {function}(SPLIT(CAST(NULL AS VARCHAR), ','), n) AS null_text, \
                 {function}(SPLIT(text, ','), NULL) AS null_period FROM input"
            ), &inputs);
            assert_eq!(must_ok(named_column(&output, "dynamic").str(), "shifted text").iter().collect::<Vec<_>>(), [Some("x:a:b"), Some("😊:x"), Some(""), None, None, Some("x:x:x"), Some("x"), Some("x")][start..start + rows]);
            let numbers = must_ok(named_column(&output, "numeric").list(), "shifted numeric lists");
            let flags = must_ok(named_column(&output, "booleans").list(), "shifted Boolean lists");
            assert_eq!(numbers.inner_dtype(), &DataType::Int64);
            assert_eq!(flags.inner_dtype(), &DataType::Boolean);
            assert_eq!(numbers.len(), rows);
            assert_eq!(flags.len(), rows);
            for row in 0..rows {
                assert_eq!(numbers.get_as_series(row).map(|values| must_ok(values.i64(), "shifted integers").iter().collect::<Vec<_>>()), numeric[start + row]);
                assert_eq!(flags.get_as_series(row).map(|values| must_ok(values.bool(), "shifted booleans").iter().collect::<Vec<_>>()), booleans[start + row]);
            }
            for (name, dtype) in [("null_literal", DataType::Null), ("null_column", DataType::Null), ("null_text", DataType::String), ("null_period", DataType::String)] {
                let lists = must_ok(named_column(&output, name).list(), "NULL shifted lists");
                assert_eq!(lists.inner_dtype(), &dtype);
                assert_eq!(lists.len(), rows);
                assert_eq!(lists.null_count(), rows);
            }
        }
    }
}

#[test]
fn list_shift_aliases_preserve_type_and_binding_errors_with_null_peers_and_no_rows() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "shift error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["LIST_SHIFT", "ARRAY_SHIFT"] {
            for arguments in ["text,1", "n,NULL", "TRUE,1", "DATE '1970-01-03',1", "NULL,missing", "missing,NULL", "NULL,ARRAY[1]", "ARRAY[1],ARRAY[1]"] {
                let query = format!("SELECT {function}({arguments}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_shift_moves_values_and_pads_with_null() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_DROP_NULLS(LIST_SHIFT(SPLIT('a,b,c', ','), 1)), '-') AS values \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-b")
    );
}

#[test]
fn list_symmetric_difference_keeps_values_in_only_one_list() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_SORT(LIST_SYMMETRIC_DIFFERENCE(SPLIT('a,b', ','), SPLIT('b,c', ','))), '-') AS values \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-c")
    );
}

#[test]
fn list_occurrence_counts_preserve_null_matching_and_native_count_schemas() {
    let mut frame = must_ok(df! { "text" => [Some("a,b,a"), Some(""), None, Some("😊,😊,é")] }, "occurrence count inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed count source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_COUNT", "ARRAY_COUNT"] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ','), 'a') AS dynamic, {function}(SPLIT(text, ','), '😊') AS unicode, \
                 {function}(ARRAY[1,NULL,1,2,NULL], 1) AS numeric, {function}(ARRAY[1,NULL,1,2,NULL], NULL) AS null_needle, \
                 {function}(ARRAY['',NULL,'','😊'], '') AS empty_text, {function}(ARRAY[TRUE,NULL,FALSE,TRUE], TRUE) AS booleans, \
                 {function}(LIST_DROP_NULLS(ARRAY[NULL]), NULL) AS empty, {function}(ARRAY[NULL,NULL], NULL) AS all_null_matches, \
                 {function}(ARRAY[NULL,NULL], 1) AS all_null_misses, {function}(ARRAY[1,NULL,1], 1.0) AS float_needle, \
                 {function}(NULL, 1) AS null_literal, {function}(untyped, 1) AS null_column, {function}(NULL, NULL) AS both_null FROM input"
            ), &inputs);
            for (name, expected) in [
                ("dynamic", vec![Some(2_u64), Some(0), None, Some(0)]), ("unicode", vec![Some(0), Some(0), None, Some(2)]),
                ("numeric", vec![Some(2); 4]), ("null_needle", vec![Some(2); 4]), ("empty_text", vec![Some(2); 4]),
                ("booleans", vec![Some(2); 4]), ("empty", vec![Some(0); 4]), ("all_null_matches", vec![Some(2); 4]),
                ("all_null_misses", vec![Some(0); 4]), ("float_needle", vec![Some(2); 4]),
                ("null_literal", vec![None; 4]), ("null_column", vec![None; 4]), ("both_null", vec![None; 4])
            ] {
                let counts = named_column(&output, name);
                assert_eq!(counts.dtype(), &polars::prelude::IDX_DTYPE, "{function}: {name}");
                let widened = must_ok(counts.cast(&DataType::UInt64), "unsigned count view");
                assert_eq!(must_ok(widened.u64(), name).iter().collect::<Vec<_>>(), expected[..rows], "{function}: {name}");
            }
        }
    }
}

#[test]
fn list_occurrence_counts_preserve_type_and_binding_errors() {
    let frame = must_ok(df! { "text" => [Some("a"), None], "n" => [1_i64, 2] }, "count error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["LIST_COUNT", "ARRAY_COUNT"] {
            for arguments in ["text, NULL", "n, 1", "TRUE, NULL", "ARRAY[1], '1'", "missing, NULL", "NULL, missing"] {
                let query = format!("SELECT {function}({arguments}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
    for function in ["LIST_COUNT", "ARRAY_COUNT"] {
        let output = execute(&format!("SELECT {function}(ARRAY[1,1,2], n) AS result FROM input"), &single_table("input", frame.head(Some(1))));
        assert_eq!(must_ok(must_ok(named_column(&output, "result").get(0), "single-row count").try_extract::<u64>(), "count value"), 2);
    }
}

#[test]
fn list_count_counts_matching_values() {
    let result = execute(
        "SELECT LIST_COUNT(SPLIT('a,b,a', ','), 'a') AS matches FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(
            must_ok(named_column(&result, "matches").get(0), "matches").try_extract::<u32>(),
            "extract count"
        ),
        2
    );
}

#[test]
fn list_replace_rewrites_matching_values() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_REPLACE(SPLIT('a,b,a', ','), 'a', 'x'), '-') AS values \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("x-b-x")
    );
}

#[test]
fn list_fill_null_replaces_null_elements() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_FILL_NULL(ARRAY_AGG(DISTINCT NULLIF(salary, salary)), 'x'), '-') AS values \
         FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("x")
    );
}

#[test]
fn reversal_aliases_preserve_order_null_elements_and_empty_or_all_null_schemas() {
    let mut frame = must_ok(df! { "text" => [Some("a,b"), Some(""), None, Some("é,😊")] }, "reversal inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed reversal source");
    for (input, start) in [(frame.clone(), 0), (frame.head(Some(1)), 0), (frame.head(Some(0)), 0), (frame.slice(2, 1), 2)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_REVERSE", "ARRAY_REVERSE"] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ',')) AS dynamic, LIST_JOIN({function}(SPLIT(text, ',')), ':') AS joined, \
                 {function}(ARRAY[CAST(3 AS BIGINT),NULL,0,8]) AS numeric, {function}(ARRAY[TRUE,NULL,FALSE]) AS booleans, \
                 LIST_LEN({function}(ARRAY[NULL,NULL])) AS all_null_length, LIST_NULL_COUNT({function}(ARRAY[NULL,NULL])) AS null_elements, \
                 LIST_LEN({function}(LIST_DROP_NULLS(ARRAY[NULL]))) AS empty_length, \
                 {function}(NULL) AS null_literal, {function}(untyped) AS null_column FROM input"
            ), &inputs);
            assert_eq!(must_ok(named_column(&output, "dynamic").list(), "reversed text lists").inner_dtype(), &DataType::String);
            assert_eq!(must_ok(named_column(&output, "joined").str(), "reversed text").iter().collect::<Vec<_>>(), [Some("b:a"), Some(""), None, Some("😊:é")][start..start + rows]);
            assert_eq!(column_i64_values(&output, "all_null_length"), vec![2; rows]);
            assert_eq!(column_i64_values(&output, "null_elements"), vec![2; rows]);
            assert_eq!(column_i64_values(&output, "empty_length"), vec![0; rows]);
            let numeric = must_ok(named_column(&output, "numeric").list(), "reversed numeric lists");
            let booleans = must_ok(named_column(&output, "booleans").list(), "reversed Boolean lists");
            assert_eq!(numeric.inner_dtype(), &DataType::Int64);
            assert_eq!(booleans.inner_dtype(), &DataType::Boolean);
            for row in 0..rows {
                let values = must_ok(numeric.get_as_series(row).ok_or("missing numeric row"), "numeric reversal row");
                assert_eq!(must_ok(values.i64(), "reversed integers").iter().collect::<Vec<_>>(), [Some(8), Some(0), None, Some(3)]);
                let values = must_ok(booleans.get_as_series(row).ok_or("missing Boolean row"), "Boolean reversal row");
                assert_eq!(must_ok(values.bool(), "reversed booleans").iter().collect::<Vec<_>>(), [Some(false), None, Some(true)]);
            }
            for name in ["null_literal", "null_column"] {
                let lists = must_ok(named_column(&output, name).list(), "NULL reversed lists");
                assert_eq!(lists.len(), rows);
                assert_eq!(lists.null_count(), rows);
            }
        }
    }
}

#[test]
fn reversal_aliases_preserve_source_and_binding_errors_on_empty_input() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "reversal error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["LIST_REVERSE", "ARRAY_REVERSE"] {
            for operand in ["text", "n", "TRUE", "DATE '1970-01-03'", "missing"] {
                let query = format!("SELECT {function}({operand}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_reverse_reverses_split_values() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_REVERSE(SPLIT('a,b,c', ',')), '-') AS reversed \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "reversed").get(0), "reversed").get_str(),
        Some("c-b-a")
    );
}

#[test]
fn list_set_operations_combine_split_values() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_SORT(LIST_UNION(SPLIT('a,b', ','), SPLIT('b,c', ','))), '-') AS unioned, \
         LIST_JOIN(LIST_SORT(LIST_INTERSECT(SPLIT('a,b,c', ','), SPLIT('b,c,d', ','))), '-') AS common, \
         LIST_JOIN(LIST_SORT(LIST_DIFFERENCE(SPLIT('a,b,c', ','), SPLIT('b,c,d', ','))), '-') AS only_left \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("unioned", "a-b-c"), ("common", "b-c"), ("only_left", "a")] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).get_str(),
            Some(expected),
            "{name}"
        );
    }
}

#[test]
fn list_endpoint_aliases_preserve_positions_nulls_and_element_schemas() {
    let mut frame = must_ok(df! { "text" => [Some("a,b"), Some(""), None, Some("é,😊")] }, "endpoint inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed endpoint source");
    for (input, start) in [(frame.clone(), 0), (frame.head(Some(1)), 0), (frame.head(Some(0)), 0), (frame.slice(2, 1), 2)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for (function, first) in [("LIST_FIRST", true), ("ARRAY_FIRST", true), ("LIST_LAST", false), ("ARRAY_LAST", false)] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ',')) AS dynamic, {function}(ARRAY[CAST(3 AS BIGINT),NULL,0]) AS numeric, \
                 {function}(ARRAY[CAST(NULL AS BIGINT),1,2]) AS null_first, {function}(ARRAY[CAST(1 AS BIGINT),2,NULL]) AS null_last, \
                 {function}(ARRAY[TRUE,NULL,FALSE]) AS booleans, \
                 {function}(ARRAY[DATE '2020-01-01',NULL,DATE '2020-01-03']) AS dates, \
                 CAST({function}(ARRAY[DATE '2020-01-01',NULL,DATE '2020-01-03']) AS VARCHAR) AS date_text, \
                 {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)])) AS empty_numeric, \
                 {function}(ARRAY[NULL,NULL]) AS all_null, {function}(NULL) AS null_literal, {function}(untyped) AS null_column FROM input"
            ), &inputs);
            let dynamic = if first { [Some("a"), Some(""), None, Some("é")] } else { [Some("b"), Some(""), None, Some("😊")] };
            assert_eq!(must_ok(named_column(&output, "dynamic").str(), "text endpoint").iter().collect::<Vec<_>>(), dynamic[start..start + rows]);
            assert_eq!(column_i64_values(&output, "numeric"), vec![if first { 3 } else { 0 }; rows]);
            for (name, expected) in [("null_first", if first { None } else { Some(2_i64) }), ("null_last", if first { Some(1) } else { None }), ("empty_numeric", None)] {
                assert_eq!(must_ok(named_column(&output, name).i64(), name).iter().collect::<Vec<_>>(), vec![expected; rows]);
            }
            assert_eq!(must_ok(named_column(&output, "booleans").bool(), "Boolean endpoint").iter().collect::<Vec<_>>(), vec![Some(first); rows]);
            assert_eq!(named_column(&output, "dates").dtype(), &DataType::Date);
            assert_eq!(must_ok(named_column(&output, "date_text").str(), "date endpoint").iter().collect::<Vec<_>>(), vec![Some(if first { "2020-01-01" } else { "2020-01-03" }); rows]);
            for name in ["all_null", "null_literal", "null_column"] {
                let column = named_column(&output, name);
                assert_eq!(column.dtype(), &DataType::Null);
                assert_eq!(column.len(), rows);
                assert_eq!(column.null_count(), rows);
            }
        }
    }
}

#[test]
fn list_endpoint_aliases_preserve_source_and_binding_errors_on_empty_input() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "endpoint error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["LIST_FIRST", "ARRAY_FIRST", "LIST_LAST", "ARRAY_LAST"] {
            for operand in ["text", "n", "TRUE", "DATE '1970-01-03'", "missing"] {
                let query = format!("SELECT {function}({operand}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn uniqueness_aliases_preserve_first_occurrences_nulls_and_typed_empty_outputs() {
    let mut frame = must_ok(df! { "text" => [Some("b,a,b,c,a"), Some(""), None, Some("😊,é,😊")] }, "uniqueness inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed uniqueness source");
    for (input, start) in [(frame.clone(), 0), (frame.head(Some(1)), 0), (frame.head(Some(0)), 0), (frame.slice(2, 1), 2)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["ARRAY_DISTINCT"] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ',')) AS dynamic, LIST_JOIN({function}(SPLIT(text, ',')), ':') AS joined, \
                 {function}(ARRAY[CAST(3 AS BIGINT),NULL,0,3,NULL,8]) AS numeric, {function}(ARRAY[TRUE,NULL,FALSE,TRUE,NULL]) AS booleans, \
                 {function}(ARRAY[CAST('NaN' AS DOUBLE),CAST('NaN' AS DOUBLE),-0.0,0.0,NULL,NULL]) AS floats, \
                 LIST_LEN({function}(ARRAY[NULL,NULL])) AS all_null_length, LIST_NULL_COUNT({function}(ARRAY[NULL,NULL])) AS null_elements, \
                 LIST_LEN({function}(LIST_DROP_NULLS(ARRAY[NULL]))) AS empty_length, \
                 {function}(NULL) AS null_literal, {function}(untyped) AS null_column FROM input"
            ), &inputs);
            assert_eq!(must_ok(named_column(&output, "dynamic").list(), "unique text lists").inner_dtype(), &DataType::String);
            assert_eq!(must_ok(named_column(&output, "joined").str(), "unique text").iter().collect::<Vec<_>>(), [Some("b:a:c"), Some(""), None, Some("😊:é")][start..start + rows]);
            assert_eq!(column_i64_values(&output, "all_null_length"), vec![1; rows]);
            assert_eq!(column_i64_values(&output, "null_elements"), vec![1; rows]);
            assert_eq!(column_i64_values(&output, "empty_length"), vec![0; rows]);
            let numeric = must_ok(named_column(&output, "numeric").list(), "unique numeric lists");
            let booleans = must_ok(named_column(&output, "booleans").list(), "unique Boolean lists");
            let floats = must_ok(named_column(&output, "floats").list(), "unique float lists");
            assert_eq!(numeric.inner_dtype(), &DataType::Int64);
            assert_eq!(booleans.inner_dtype(), &DataType::Boolean);
            assert_eq!(floats.inner_dtype(), &DataType::Float64);
            for row in 0..rows {
                let values = must_ok(numeric.get_as_series(row).ok_or("missing numeric row"), "numeric uniqueness row");
                assert_eq!(must_ok(values.i64(), "unique integers").iter().collect::<Vec<_>>(), [Some(3), None, Some(0), Some(8)]);
                let values = must_ok(booleans.get_as_series(row).ok_or("missing Boolean row"), "Boolean uniqueness row");
                assert_eq!(must_ok(values.bool(), "unique booleans").iter().collect::<Vec<_>>(), [Some(true), None, Some(false)]);
                let values = must_ok(floats.get_as_series(row).ok_or("missing float row"), "float uniqueness row");
                let values = must_ok(values.f64(), "unique floats").iter().collect::<Vec<_>>();
                assert_eq!(values.len(), 3);
                assert!(values[0].is_some_and(f64::is_nan));
                assert_eq!(values[1..], [Some(0.0), None]);
            }
            for name in ["null_literal", "null_column"] {
                let lists = must_ok(named_column(&output, name).list(), "NULL unique lists");
                assert_eq!(lists.len(), rows);
                assert_eq!(lists.null_count(), rows);
            }
        }
    }
}

#[test]
fn uniqueness_aliases_preserve_source_and_binding_errors_on_empty_input() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "uniqueness error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["ARRAY_DISTINCT"] {
            for operand in ["text", "n", "TRUE", "DATE '1970-01-03'", "missing"] {
                let query = format!("SELECT {function}({operand}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_unique_counts_distinct_values() {
    let result = execute(
        "SELECT LIST_UNIQUE(ARRAY[1,2,1,3,2]) AS numeric, \
                LIST_UNIQUE(ARRAY[NULL,1,NULL,2]) AS with_nulls, \
                LIST_UNIQUE(CAST([] AS INT[])) AS empty \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (column, expected) in [("numeric", 3_i64), ("with_nulls", 2), ("empty", 0)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, column).get(0), column).try_extract::<i64>(),
                "extract count"
            ),
            expected,
            "{column}"
        );
    }
}

#[test]
fn list_unique_deduplicates_split_values() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_SORT(ARRAY_DISTINCT(SPLIT('b,a,b,c,a', ','))), '-') AS values \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "values").get(0), "values").get_str(),
        Some("a-b-c")
    );
}

#[test]
fn list_extrema_positions_preserve_one_based_indexes_and_nullable_bigint_schemas() {
    let mut frame = must_ok(df! { "text" => [Some("c,a,b"), Some(""), None, Some("😊,é")] }, "extrema position inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed extrema source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["LIST_ARG_MIN", "LIST_ARG_MAX"] {
            let minimum = function == "LIST_ARG_MIN";
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ',')) AS dynamic, {function}(ARRAY[NULL,4,1,6,9,2]) AS numeric, \
                 {function}(ARRAY[NULL,TRUE,FALSE]) AS booleans, {function}(ARRAY[9]) AS singleton, \
                 {function}(ARRAY[NULL,NULL]) AS all_null, {function}(LIST_DROP_NULLS(ARRAY[NULL])) AS empty, \
                 {function}(NULL) AS null_literal, {function}(untyped) AS null_column FROM texts"
            ), &inputs);
            let dynamic = if minimum { [Some(2), Some(1), None, Some(2)] } else { [Some(1), Some(1), None, Some(1)] };
            assert_eq!(must_ok(named_column(&output, "dynamic").i64(), "dynamic positions").iter().collect::<Vec<_>>(), dynamic[..rows]);
            assert_eq!(column_i64_values(&output, "numeric"), vec![if minimum { 3 } else { 5 }; rows]);
            assert_eq!(column_i64_values(&output, "booleans"), vec![if minimum { 3 } else { 2 }; rows]);
            assert_eq!(column_i64_values(&output, "singleton"), vec![1; rows]);
            for name in ["all_null", "empty", "null_literal", "null_column"] {
                assert_eq!(must_ok(named_column(&output, name).i64(), name).iter().collect::<Vec<_>>(), vec![None; rows]);
            }
        }
    }
}

#[test]
fn list_extrema_positions_preserve_scalar_type_and_binding_errors_on_empty_input() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "extrema position error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["LIST_ARG_MIN", "LIST_ARG_MAX"] {
            for operand in ["text", "n", "TRUE", "DATE '1970-01-03'", "missing"] {
                let query = format!("SELECT {function}({operand}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_edge_values_and_argument_indexes_use_one_based_positions() {
    let edges = execute(
        "SELECT LIST_FIRST(SPLIT('a,b', ',')) AS first, \
         LIST_LAST(SPLIT('a,b', ',')) AS last FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&edges, "first").get(0), "first").get_str(),
        Some("a")
    );
    assert_eq!(
        must_ok(named_column(&edges, "last").get(0), "last").get_str(),
        Some("b")
    );
    let indexes = execute(
        "SELECT LIST_ARG_MIN(ARRAY_AGG(salary)) AS low, \
         LIST_ARG_MAX(ARRAY_AGG(salary)) AS high FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&indexes, "low"), vec![3]);
    assert_eq!(column_i64_values(&indexes, "high"), vec![5]);
}

#[test]
fn list_statistical_reductions_work_on_aggregated_lists() {
    let result = execute(
        "SELECT LIST_MEDIAN(ARRAY_AGG(salary)) AS median, \
         LIST_STD(ARRAY_AGG(salary)) AS sd, \
         LIST_VAR(ARRAY_AGG(salary)) AS var FROM employees",
        &tables(),
    );
    let median = must_ok(named_column(&result, "median").get(0), "median")
        .try_extract::<f64>()
        .unwrap_or_else(|error| panic!("median: {error}"));
    assert!((median - 80_000.0).abs() < 1e-9, "{median}");
    let sd = must_ok(named_column(&result, "sd").get(0), "sd")
        .try_extract::<f64>()
        .unwrap_or_else(|error| panic!("sd: {error}"));
    let var = must_ok(named_column(&result, "var").get(0), "var")
        .try_extract::<f64>()
        .unwrap_or_else(|error| panic!("var: {error}"));
    assert!((sd * sd - var).abs() < 1e-6, "{sd} {var}");
}

#[test]
fn list_numeric_reductions_work_on_aggregated_lists() {
    let result = execute(
        "SELECT LIST_SUM(ARRAY_AGG(salary)) AS total, \
         LIST_MEAN(ARRAY_AGG(salary)) AS mean, \
         LIST_MIN(ARRAY_AGG(salary)) AS low, \
         LIST_MAX(ARRAY_AGG(salary)) AS high FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "total"), vec![415_000]);
    assert_eq!(column_i64_values(&result, "low"), vec![60_000]);
    assert_eq!(column_i64_values(&result, "high"), vec![110_000]);
    let mean = must_ok(named_column(&result, "mean").get(0), "mean")
        .try_extract::<f64>()
        .unwrap_or_else(|error| panic!("mean: {error}"));
    assert!((mean - 83_000.0).abs() < 1e-9, "{mean}");
}

#[test]
fn list_slice_takes_a_one_based_window() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_SLICE(SPLIT('a,b,c,d', ','), 2, 2), '-') AS middle \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "middle").get(0), "middle").get_str(),
        Some("b")
    );
}

#[test]
fn compaction_aliases_remove_only_null_elements_and_preserve_null_lists() {
    let mut frame = must_ok(df! { "text" => [Some("a,b"), Some(""), None, Some("😊")] }, "compaction inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed compaction source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["LIST_DROP_NULLS", "ARRAY_COMPACT"] {
            let output = execute(&format!(
                "SELECT LIST_LEN({function}(SPLIT(text, ','))) AS dynamic_length, \
                 ARRAY_JOIN({function}(ARRAY['',NULL,'😊','','😊']), ':') AS strings, \
                 {function}(ARRAY[CAST(3 AS BIGINT),NULL,0,3]) AS numeric, \
                 LIST_LEN({function}(ARRAY[NULL,NULL])) AS empty_length, LIST_LEN({function}(NULL)) AS null_length, \
                 {function}(NULL) AS null_literal, {function}(untyped) AS null_column FROM texts"
            ), &inputs);
            assert_eq!(must_ok(named_column(&output, "dynamic_length").i64(), "dynamic lengths").iter().collect::<Vec<_>>(), [Some(2), Some(1), None, Some(1)][..rows]);
            assert_eq!(must_ok(named_column(&output, "strings").str(), "retained strings").iter().collect::<Vec<_>>(), vec![Some(":😊::😊"); rows]);
            assert_eq!(column_i64_values(&output, "empty_length"), vec![0; rows]);
            assert_eq!(must_ok(named_column(&output, "null_length").i64(), "NULL list lengths").iter().collect::<Vec<_>>(), vec![None; rows]);
            for name in ["null_literal", "null_column"] {
                let lists = must_ok(named_column(&output, name).list(), "NULL compacted lists");
                assert_eq!(lists.len(), rows);
                assert_eq!(lists.null_count(), rows);
            }
            let lists = must_ok(named_column(&output, "numeric").list(), "compacted numeric lists");
            assert_eq!(lists.inner_dtype(), &DataType::Int64);
            assert_eq!(lists.len(), rows);
            for row in 0..rows {
                let values = must_ok(lists.get_as_series(row).ok_or("missing compacted row"), "compacted numeric row");
                assert_eq!(must_ok(values.i64(), "retained integers").iter().collect::<Vec<_>>(), [Some(3), Some(0), Some(3)]);
            }
        }
    }
}

#[test]
fn compaction_aliases_preserve_type_and_binding_errors_on_empty_input() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "compaction error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["LIST_DROP_NULLS", "ARRAY_COMPACT"] {
            for operand in ["text", "n", "TRUE", "DATE '1970-01-03'", "missing"] {
                let query = format!("SELECT {function}({operand}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_drop_nulls_removes_null_elements() {
    let result = execute(
        "SELECT LIST_LEN(LIST_DROP_NULLS(ARRAY_AGG(DISTINCT NULLIF(salary, salary)))) AS n \
         FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "n"), vec![0]);
}

#[test]
fn array_agg_limit_takes_the_first_ordered_values() {
    let result = execute(
        "SELECT LIST_JOIN(ARRAY_AGG(name ORDER BY salary DESC LIMIT 2), ',') AS names \
         FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "names").get(0), "names").get_str(),
        Some("Eve,Bob")
    );
}

#[test]
fn array_agg_distinct_keeps_one_null_element() {
    let result = execute(
        "SELECT LIST_LEN(ARRAY_AGG(DISTINCT NULLIF(salary, salary))) AS n FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "n"), vec![1]);
}

#[test]
fn array_agg_collects_values_into_lists() {
    let result = execute(
        "SELECT LIST_JOIN(ARRAY_AGG(name), ',') AS names FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "names").get(0), "names").get_str(),
        Some("Alice,Bob,Carol,Dave,Eve")
    );
    let grouped = execute(
        "SELECT dept, LIST_JOIN(ARRAY_AGG(name), ',') AS names FROM employees GROUP BY dept \
         ORDER BY dept",
        &tables(),
    );
    assert_eq!(
        column_string_values(&grouped, "names"),
        vec!["Alice,Bob,Eve", "Carol,Dave"]
    );
    let ordered = execute(
        "SELECT LIST_JOIN(ARRAY_AGG(name ORDER BY salary DESC), ',') AS names \
         FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&ordered, "names").get(0), "names").get_str(),
        Some("Eve,Bob,Alice,Dave,Carol")
    );
    let empty = execute(
        "SELECT LIST_JOIN(ARRAY_AGG(name), ',') AS names FROM employees WHERE 1 = 0",
        &tables(),
    );
    assert!(must_ok(named_column(&empty, "names").get(0), "names").is_null());
}

#[test]
fn constant_array_agg_preserves_elements_nulls_and_limits() {
    let inputs = single_table("t", must_ok(df!("id" => [1_i64, 2, 3]), "input"));
    for (filter, empty) in [("", false), (" WHERE 1 = 0", true)] {
        let result = execute(&format!(
            "SELECT LIST_JOIN(ARRAY_AGG(UPPER('é')), '|') AS text, \
             ARRAY_SUM(ARRAY_AGG(2)) AS total, \
             ARRAY_LENGTH(ARRAY_AGG(NULL)) AS nulls, \
             ARRAY_NULL_COUNT(ARRAY_AGG(CAST(NULL AS BIGINT))) AS typed_nulls, \
             ARRAY_LENGTH(ARRAY_AGG(DISTINCT NULL)) AS distinct_nulls, \
             ARRAY_LENGTH(ARRAY_AGG(DISTINCT 2)) AS distinct_numbers, \
             ARRAY_LENGTH(ARRAY_AGG(2 LIMIT 0)) AS zero_limit, \
             ARRAY_LENGTH(ARRAY_AGG(2 LIMIT 2)) AS limited, \
             ARRAY_LENGTH(ARRAY_AGG(2 LIMIT 9223372036854775807)) AS large_limit, \
             ARRAY_AGG(DATE '2024-01-02') AS days, ARRAY_AGG(ARRAY[1, 2]) AS pairs FROM t{filter}"
        ), &inputs);
        assert_eq!(result.height(), 1);
        if empty {
            for column in result.columns() {
                assert!(must_ok(column.get(0), "empty aggregate").is_null(), "{}", column.name());
            }
            continue;
        }
        assert_eq!(column_string_values(&result, "text"), vec!["É|É|É"]);
        for (name, expected) in [
            ("total", 6_i64), ("nulls", 3), ("typed_nulls", 3),
            ("distinct_nulls", 1), ("distinct_numbers", 1),
            ("zero_limit", 0), ("limited", 2), ("large_limit", 3),
        ] {
            let value = must_ok(named_column(&result, name).get(0), name);
            assert_eq!(must_ok(value.try_extract::<i64>(), name), expected, "{name}");
        }
        let AnyValue::List(dates) = must_ok(named_column(&result, "days").get(0), "dates") else {
            panic!("expected an array of dates");
        };
        assert_eq!(dates.dtype(), &DataType::Date);
        let dates = must_ok(dates.cast(&DataType::String), "date strings");
        assert_eq!(must_ok(dates.str(), "dates").iter().collect::<Vec<_>>(),
            vec![Some("2024-01-02"); 3]);
        let AnyValue::List(pairs) = must_ok(named_column(&result, "pairs").get(0), "pairs") else {
            panic!("expected an array of arrays");
        };
        assert_eq!(pairs.len(), 3);
        for index in 0..pairs.len() {
            let AnyValue::List(pair) = must_ok(pairs.get(index), "pair") else {
                panic!("expected a pair");
            };
            let pair = must_ok(pair.cast(&DataType::Int64), "integer pair");
            assert_eq!(must_ok(pair.i64(), "pair values").iter().collect::<Vec<_>>(),
                vec![Some(1), Some(2)]);
        }
    }
}

#[test]
fn constant_array_agg_uses_group_cardinality_and_binds_ordering() {
    let inputs = single_table("t", must_ok(df! {
        "grp" => ["a", "b", "a"], "value" => [2_i64, 1, 3],
    }, "input"));
    let grouped = execute(
        "SELECT grp, LIST_JOIN(ARRAY_AGG('é' ORDER BY value DESC LIMIT 2), '|') AS joined, \
         ARRAY_LENGTH(ARRAY_AGG(NULL ORDER BY value)) AS nulls \
         FROM t GROUP BY grp ORDER BY grp",
        &inputs,
    );
    assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b"]);
    assert_eq!(column_string_values(&grouped, "joined"), vec!["é|é", "é"]);
    assert_eq!(column_i64_values(&grouped, "nulls"), vec![2, 1]);
    let error = execute_err("SELECT ARRAY_AGG(42 ORDER BY missing) FROM t", &inputs);
    assert!(error.to_string().contains("missing"), "{error}");
}

#[test]
fn string_agg_honors_order_by() {
    let result = execute(
        "SELECT STRING_AGG(name, ',' ORDER BY salary DESC) AS names FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "names").get(0), "names").get_str(),
        Some("Eve,Bob,Alice,Dave,Carol")
    );
}

#[test]
fn string_agg_window_broadcasts_per_partition() {
    let result = execute(
        "SELECT dept, STRING_AGG(name, ',') OVER (PARTITION BY dept) AS names \
         FROM employees",
        &tables(),
    );
    let depts = column_string_values(&result, "dept");
    let names = column_string_values(&result, "names");
    for index in 0..result.height() {
        let expected = if depts[index] == "Eng" {
            "Alice,Bob,Eve"
        } else {
            "Carol,Dave"
        };
        assert_eq!(names[index], expected, "row {index}");
    }
    let ordered = execute(
        "SELECT dept, STRING_AGG(name, ',' ORDER BY salary DESC) OVER (PARTITION BY dept) AS names \
         FROM employees",
        &tables(),
    );
    let ordered_depts = column_string_values(&ordered, "dept");
    let ordered_names = column_string_values(&ordered, "names");
    for index in 0..ordered.height() {
        let expected = if ordered_depts[index] == "Eng" {
            "Eve,Bob,Alice"
        } else {
            "Dave,Carol"
        };
        assert_eq!(ordered_names[index], expected, "ordered row {index}");
    }
    let nulls = execute(
        "SELECT STRING_AGG(CAST(NULL AS STRING), ',') OVER (PARTITION BY dept) AS names \
         FROM employees",
        &tables(),
    );
    for index in 0..nulls.height() {
        assert!(
            must_ok(named_column(&nulls, "names").get(index), "names").is_null(),
            "row {index}"
        );
    }
}

#[test]
fn string_agg_concatenates_values_and_handles_empty_input() {
    let result = execute(
        "SELECT STRING_AGG(name, ',') AS names FROM employees",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "names").get(0), "names").get_str(),
        Some("Alice,Bob,Carol,Dave,Eve")
    );
    let grouped = execute(
        "SELECT dept, STRING_AGG(name, ',') AS names FROM employees GROUP BY dept \
         ORDER BY dept",
        &tables(),
    );
    assert_eq!(column_string_values(&grouped, "dept"), vec!["Eng", "Sales"]);
    assert_eq!(
        column_string_values(&grouped, "names"),
        vec!["Alice,Bob,Eve", "Carol,Dave"]
    );
    let empty = execute(
        "SELECT STRING_AGG(name, ',') AS names FROM employees WHERE 1 = 0",
        &tables(),
    );
    assert!(must_ok(named_column(&empty, "names").get(0), "names").is_null());
}

#[test]
fn constant_string_aggregates_preserve_duplicates_and_empty_input() {
    let inputs = single_table("t", must_ok(df!("id" => [1_i64, 2, 3]), "input"));
    for (suffix, empty) in [("", false), (" WHERE 1 = 0", true)] {
        let result = execute(&format!(
            "SELECT STRING_AGG('é', '|') AS repeated, GROUP_CONCAT('x') AS default_sep, \
             GROUP_CONCAT('x', '|') AS custom_sep, \
             STRING_AGG(DISTINCT 'é', '|') AS distinct_value, \
             GROUP_CONCAT(DISTINCT 'x', '|') AS distinct_group, \
             STRING_AGG(UPPER('x'), ',') AS computed, \
             STRING_AGG('', '|') AS separators, STRING_AGG('', '') AS blank, \
             STRING_AGG(NULL, ',') AS nulls, \
             STRING_AGG(CAST(NULL AS STRING), ',') AS typed_nulls FROM t{suffix}"
        ), &inputs);
        assert_eq!(result.height(), 1);
        for (name, expected) in [
            ("repeated", Some("é|é|é")), ("default_sep", Some("x,x,x")),
            ("custom_sep", Some("x|x|x")), ("distinct_value", Some("é")),
            ("distinct_group", Some("x")), ("computed", Some("X,X,X")),
            ("separators", Some("||")), ("blank", Some("")),
            ("nulls", None), ("typed_nulls", None),
        ] {
            assert_eq!(
                column_optional_string_values(&result, name),
                vec![if empty { None } else { expected }],
                "{name}{suffix}"
            );
        }
    }
}

#[test]
fn constant_string_aggregates_use_group_and_window_cardinality() {
    let inputs = single_table("t", must_ok(df!(
        "grp" => ["a", "b", "a"], "rank" => [2_i64, 1, 3]
    ), "input"));
    for (aggregate, expected) in [
        ("STRING_AGG('x', ',' ORDER BY rank DESC)", vec!["x,x", "x"]),
        ("GROUP_CONCAT('x', '|' ORDER BY rank)", vec!["x|x", "x"]),
    ] {
        let grouped = execute(&format!(
            "SELECT grp, {aggregate} AS joined FROM t GROUP BY grp ORDER BY grp"
        ), &inputs);
        assert_eq!(column_string_values(&grouped, "grp"), vec!["a", "b"]);
        assert_eq!(column_string_values(&grouped, "joined"), expected);
    }
    let window = execute(
        "SELECT STRING_AGG('é', '|' ORDER BY rank DESC) OVER (PARTITION BY grp) AS joined FROM t",
        &inputs,
    );
    assert_eq!(column_string_values(&window, "joined"), vec!["é|é", "é", "é|é"]);
    let empty = execute(
        "SELECT STRING_AGG('x', ',') OVER (PARTITION BY grp) AS joined FROM t WHERE 1 = 0",
        &inputs,
    );
    assert_eq!(empty.height(), 0);
    for aggregate in ["STRING_AGG('x', ',' ORDER BY missing)", "GROUP_CONCAT('x', ',' ORDER BY missing)"] {
        let error = execute_err(&format!("SELECT {aggregate} FROM t"), &inputs);
        assert!(error.to_string().contains("missing"), "{error}");
    }
}

#[test]
fn top_limits_rows_after_order_by() {
    let result = execute(
        "SELECT TOP 2 name FROM employees ORDER BY salary DESC",
        &tables(),
    );
    assert_eq!(column_string_values(&result, "name"), vec!["Eve", "Bob"]);
    let none = execute("SELECT TOP 0 name FROM employees", &tables());
    assert_eq!(none.height(), 0);
}

#[test]
fn list_head_and_tail_slice_split_values() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_HEAD(SPLIT('a,b,c', ','), 2), '-') AS head, \
         LIST_JOIN(LIST_TAIL(SPLIT('a,b,c', ','), 2), '-') AS tail \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "head").get(0), "head").get_str(),
        Some("a-b")
    );
    assert_eq!(
        must_ok(named_column(&result, "tail").get(0), "tail").get_str(),
        Some("b-c")
    );
}

#[test]
fn list_sort_aliases_preserve_order_elements_and_nullable_list_schemas() {
    let mut frame = must_ok(df! { "text" => [Some("c,a,b"), Some(""), None, Some("😊,é")] }, "list sort inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed sort source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["LIST_SORT", "ARRAY_SORT"] {
            let output = execute(&format!(
                "SELECT ARRAY_JOIN({function}(SPLIT(text, ',')), ':') AS ascending, \
                 ARRAY_JOIN({function}(SPLIT(text, ','), TRUE), ':') AS descending, \
                 {function}(NULL) AS null_literal, {function}(untyped, TRUE) AS null_column, \
                 LIST_LEN({function}(LIST_DROP_NULLS(ARRAY[NULL]))) AS empty_length FROM texts"
            ), &inputs);
            for (name, expected) in [
                ("ascending", [Some("a:b:c"), Some(""), None, Some("é:😊")]),
                ("descending", [Some("c:b:a"), Some(""), None, Some("😊:é")])
            ] {
                assert_eq!(must_ok(named_column(&output, name).str(), name).iter().collect::<Vec<_>>(), expected[..rows]);
            }
            for name in ["null_literal", "null_column"] {
                let lists = must_ok(named_column(&output, name).list(), "nullable sorted lists");
                assert_eq!(lists.len(), rows);
                assert_eq!(lists.null_count(), rows);
            }
            assert_eq!(column_i64_values(&output, "empty_length"), vec![0; rows]);
            for (flag, expected) in [
                ("", [Some(1), Some(2), Some(3), None]),
                (", FALSE", [Some(1), Some(2), Some(3), None]),
                (", TRUE", [Some(3), Some(2), Some(1), None]),
            ] {
                let numeric = execute(&format!("SELECT {function}(ARRAY[CAST(3 AS BIGINT),NULL,1,2]{flag}) AS sorted FROM texts"), &inputs);
                let lists = must_ok(named_column(&numeric, "sorted").list(), "sorted numeric lists");
                assert_eq!(lists.inner_dtype(), &DataType::Int64);
                assert_eq!(lists.len(), rows);
                for row in 0..rows {
                    let values = must_ok(lists.get_as_series(row).ok_or("missing numeric list"), "numeric list row");
                    assert_eq!(must_ok(values.i64(), "sorted integers").iter().collect::<Vec<_>>(), expected);
                }
            }
        }
    }
}

#[test]
fn list_sort_aliases_preserve_type_binding_and_flag_errors_on_empty_input() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2], "flag" => [true, false] }, "list sort error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["LIST_SORT", "ARRAY_SORT"] {
            for arguments in ["text", "n", "TRUE", "DATE '1970-01-03'", "missing", "NULL, flag", "NULL, NULL", "ARRAY[1], (TRUE)", "ARRAY[1], NOT FALSE", "ARRAY[1], CAST(TRUE AS BOOLEAN)"] {
                let query = format!("SELECT {function}({arguments}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_sort_orders_split_values() {
    let result = execute(
        "SELECT LIST_JOIN(LIST_SORT(SPLIT('c,a,b', ',')), '-') AS sorted \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "sorted").get(0), "sorted").get_str(),
        Some("a-b-c")
    );
}

#[test]
fn list_membership_aliases_preserve_dynamic_null_and_empty_list_semantics() {
    let mut frame = must_ok(df! {
        "text" => [Some("a,b"), Some(""), None, Some("😊"), Some("z")],
        "needle" => [Some("b"), Some(""), Some("x"), Some("😊"), None],
        "n" => [1_i64, 2, 3, 4, 5]
    }, "list membership inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 5, &DataType::Null).into()), "Null-typed list source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["LIST_CONTAINS", "ARRAY_CONTAINS"] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ','), needle) AS dynamic, {function}(ARRAY[1,NULL,3], n) AS numeric, \
                 {function}(LIST_DROP_NULLS(ARRAY[NULL]), n) AS empty, {function}(ARRAY[NULL], n) AS null_element, \
                 {function}(ARRAY[1,NULL,3], NULL) AS null_needle, {function}(NULL, n) AS null_literal, \
                 {function}(untyped, n) AS null_column, {function}(NULL, NULL) AS both_null, \
                 {function}(ARRAY[1,NULL,3], 1.0) AS float_needle FROM texts"
            ), &inputs);
            for (name, expected) in [
                ("dynamic", vec![Some(true), Some(true), None, Some(true), None]),
                ("numeric", vec![Some(true), Some(false), Some(true), Some(false), Some(false)]),
                ("empty", vec![Some(false); 5]), ("null_element", vec![Some(false); 5]),
                ("null_needle", vec![None; 5]), ("null_literal", vec![None; 5]),
                ("null_column", vec![None; 5]), ("both_null", vec![None; 5]), ("float_needle", vec![Some(true); 5])
            ] {
                assert_eq!(must_ok(named_column(&output, name).bool(), name).iter().collect::<Vec<_>>(), expected[..rows], "{function}: {name}");
            }
        }
    }
}

#[test]
fn list_membership_aliases_preserve_type_and_binding_errors_even_with_null_peers() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "membership error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["LIST_CONTAINS", "ARRAY_CONTAINS"] {
            for arguments in ["text, NULL", "n, NULL", "TRUE, NULL", "DATE '1970-01-03', NULL", "NULL, missing", "missing, NULL", "ARRAY[1], '1'"] {
                let query = format!("SELECT {function}({arguments}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_contains_checks_split_values() {
    let result = execute(
        "SELECT LIST_CONTAINS(SPLIT('a,b,c', ','), 'b') AS yes, \
         LIST_CONTAINS(SPLIT('a,b,c', ','), 'z') AS no FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "yes").get(0), "yes").try_extract::<u8>().ok(),
        Some(1)
    );
    assert_eq!(
        must_ok(named_column(&result, "no").get(0), "no").try_extract::<u8>().ok(),
        Some(0)
    );
}

#[test]
fn split_part_and_list_get_accept_dynamic_positive_indexes() {
    let result = execute(
        "SELECT SPLIT_PART('a,b,c', ',', x) AS part, LIST_GET(SPLIT('a,b,c', ','), x) AS item \
         FROM input",
        &single_table(
            "input",
            must_ok(
                df! { "x" => &[2_i64, 0, -1, 5] },
                "build index dataframe",
            ),
        ),
    );
    assert_eq!(must_ok(named_column(&result, "part").get(0), "part").get_str(), Some("b"));
    assert_eq!(must_ok(named_column(&result, "part").get(2), "part").get_str(), Some("c"));
    for index in [1, 3] {
        assert!(
            must_ok(named_column(&result, "part").get(index), "part").is_null(),
            "part row {index}"
        );
        assert!(
            must_ok(named_column(&result, "item").get(index), "item").is_null(),
            "item row {index}"
        );
    }
    assert_eq!(
        must_ok(named_column(&result, "item").get(0), "item").get_str(),
        Some("b")
    );
}

#[test]
fn native_list_get_preserves_negative_indexes_null_rows_and_strict_bounds_errors() {
    use polars::prelude::{IntoLazy, col, lit};
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;
    let inputs = single_table("input", must_ok(df! {
        "text" => [Some("a,b"), Some("c,d"), None, Some("")],
        "n" => [-1_i64, -2, i64::MAX, 0]
    }, "native list bounds input"));
    let frame = execute("SELECT SPLIT(text, ',') AS items, n FROM input", &inputs);
    for null_on_oob in [true, false] {
        let output = must_ok(frame.clone().lazy().select([
            col("items").list().get(col("n"), null_on_oob).alias("result")
        ]).collect_in_memory(), "native negative indices");
        assert_eq!(must_ok(named_column(&output, "result").str(), "native indexed text").iter().collect::<Vec<_>>(), [Some("b"), Some("c"), None, Some("")]);
    }
    for index in [i64::MIN, i64::MAX] {
        for null_on_oob in [true, false] {
            let output = frame.clone().lazy().with_columns([lit(index).alias("n")]).select([
                col("items").list().get(col("n"), null_on_oob).alias("result")
            ]).collect_in_memory();
            if null_on_oob {
                let output = must_ok(output, "native out-of-bounds NULLs");
                assert_eq!(must_ok(named_column(&output, "result").str(), "native NULL text").iter().collect::<Vec<_>>(), vec![None; 4]);
            } else {
                assert!(output.is_err(), "strict native index {index}");
            }
        }
    }
}

#[test]
fn indexed_list_access_broadcasts_scalar_null_lists_to_the_index_length() {
    let frame = must_ok(df! { "n" => [Some(1_i64), Some(2), None, Some(0)] }, "NULL list broadcast indices");
    for input in [frame.clone(), frame.head(Some(1)), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_GET", "ARRAY_GET"] {
            for (source, dtype) in [
                ("NULL", DataType::Null),
                ("SPLIT(CAST(NULL AS VARCHAR), ',')", DataType::String),
                ("CASE WHEN TRUE THEN NULL ELSE ARRAY[CAST(1 AS BIGINT)] END", DataType::Int64)
            ] {
                let output = execute(&format!("SELECT {function}({source}, n) AS result FROM input"), &inputs);
                let column = named_column(&output, "result");
                assert_eq!(column.dtype(), &dtype);
                assert_eq!(column.len(), rows);
                assert_eq!(column.null_count(), rows);
            }
        }
    }
}

#[test]
fn indexed_list_access_preserves_one_based_positions_nulls_and_element_schemas() {
    let mut frame = must_ok(df! {
        "text" => [Some("a,b,c"), Some("a,b,c"), Some("é,😊,é"), Some(""), Some("bad"), None, Some("unused"), Some("unused")],
        "n" => [Some(1_i64), Some(2), Some(3), Some(0), Some(-1), None, Some(i64::MIN), Some(i64::MAX)]
    }, "indexed access inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 8, &DataType::Null).into()), "Null-typed indexed source");
    for (input, start) in [(frame.clone(), 0), (frame.head(Some(1)), 0), (frame.head(Some(0)), 0), (frame.slice(5, 1), 5)] {
        let rows = input.height();
        let inputs = single_table("input", input);
        for function in ["LIST_GET", "ARRAY_GET"] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ','), n) AS dynamic, {function}(ARRAY[CAST(10 AS BIGINT),NULL,30], n) AS numeric, \
                 {function}(ARRAY[TRUE,NULL,FALSE], n) AS booleans, \
                 {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)]), n) AS empty_numeric, \
                 {function}(ARRAY[CAST(10 AS BIGINT)], '1') AS text_index, {function}(ARRAY[CAST(10 AS BIGINT)], 1.9) AS float_index, \
                 {function}(ARRAY[CAST(10 AS BIGINT)], TRUE) AS boolean_index, {function}(ARRAY[CAST(10 AS BIGINT)], 'bad') AS invalid_text, \
                 {function}(ARRAY[CAST(10 AS BIGINT)], FALSE) AS zero_index, {function}(ARRAY[CAST(10 AS BIGINT)], NULL) AS null_index, \
                 {function}(ARRAY[NULL,NULL], n) AS all_null, {function}(NULL, n) AS null_literal, {function}(untyped, n) AS null_column FROM input"
            ), &inputs);
            assert_eq!(must_ok(named_column(&output, "dynamic").str(), "indexed text").iter().collect::<Vec<_>>(), [Some("a"), Some("b"), Some("é"), None, None, None, None, None][start..start + rows]);
            assert_eq!(must_ok(named_column(&output, "numeric").i64(), "indexed integers").iter().collect::<Vec<_>>(), [Some(10), None, Some(30), None, None, None, None, None][start..start + rows]);
            assert_eq!(must_ok(named_column(&output, "booleans").bool(), "indexed booleans").iter().collect::<Vec<_>>(), [Some(true), None, Some(false), None, None, None, None, None][start..start + rows]);
            for name in ["text_index", "float_index", "boolean_index"] {
                assert_eq!(column_i64_values(&output, name), vec![10; rows]);
            }
            for name in ["empty_numeric", "invalid_text", "zero_index", "null_index"] {
                assert_eq!(must_ok(named_column(&output, name).i64(), name).iter().collect::<Vec<_>>(), vec![None; rows]);
            }
            for name in ["all_null", "null_literal", "null_column"] {
                let column = named_column(&output, name);
                assert_eq!(column.dtype(), &DataType::Null);
                assert_eq!(column.len(), rows);
                assert_eq!(column.null_count(), rows);
            }
        }
    }
}

#[test]
fn indexed_list_access_preserves_type_and_binding_errors_with_null_peers_and_no_rows() {
    let frame = must_ok(df! { "text" => [Some("x"), None], "n" => [1_i64, 2] }, "indexed access error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("input", input);
        for function in ["LIST_GET", "ARRAY_GET"] {
            for arguments in ["text, 1", "n, NULL", "TRUE, 1", "DATE '1970-01-03', 1", "NULL, missing", "missing, NULL", "NULL, ARRAY[1]", "ARRAY[1], ARRAY[1]"] {
                let query = format!("SELECT {function}({arguments}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_get_returns_a_one_based_value_or_null() {
    let result = execute(
        "SELECT LIST_GET(SPLIT('a,b,c', ','), 2) AS second, \
         LIST_GET(SPLIT('a,b', ','), 5) AS missing FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "second").get(0), "second").get_str(),
        Some("b")
    );
    assert!(must_ok(named_column(&result, "missing").get(0), "missing").is_null());
}

#[test]
fn list_length_aliases_distinguish_empty_lists_null_lists_and_null_elements() {
    let mut frame = must_ok(df! { "text" => [Some("a,b"), Some(""), None, Some("😊")] }, "list length inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 4, &DataType::Null).into()), "Null-typed list source");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["LIST_LEN", "ARRAY_LENGTH", "ARRAY_SIZE", "CARDINALITY"] {
            let output = execute(&format!(
                "SELECT {function}(SPLIT(text, ',')) AS dynamic, {function}(ARRAY[1,NULL,3]) AS null_element, \
                 {function}(LIST_DROP_NULLS(ARRAY[NULL])) AS empty, {function}(NULL) AS null_literal, {function}(untyped) AS null_column FROM texts"
            ), &inputs);
            assert_eq!(must_ok(named_column(&output, "dynamic").i64(), "dynamic list length").iter().collect::<Vec<_>>(), [Some(2), Some(1), None, Some(1)][..rows]);
            assert_eq!(column_i64_values(&output, "null_element"), vec![3; rows]);
            assert_eq!(column_i64_values(&output, "empty"), vec![0; rows]);
            for name in ["null_literal", "null_column"] {
                assert_eq!(must_ok(named_column(&output, name).i64(), name).iter().collect::<Vec<_>>(), vec![None; rows]);
            }
        }
    }
}

#[test]
fn list_length_aliases_preserve_scalar_type_and_binding_errors_on_empty_input() {
    let frame = must_ok(df! { "text" => [Some("abc"), None], "n" => [1_i64, 2] }, "list length error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["LIST_LEN", "ARRAY_LENGTH", "ARRAY_SIZE", "CARDINALITY"] {
            for operand in ["text", "n", "TRUE", "DATE '1970-01-03'", "missing"] {
                let query = format!("SELECT {function}({operand}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn list_len_counts_split_values() {
    let result = execute(
        "SELECT LIST_LEN(SPLIT('a,b,c', ',')) AS literal, \
         LIST_LEN(REGEX_EXTRACT_ALL('a1b2c3', '[a-z]')) AS regex FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "literal"), vec![3]);
    assert_eq!(column_i64_values(&result, "regex"), vec![3]);
}

#[test]
fn regex_count_aliases_preserve_dynamic_nullable_rows_and_empty_schemas() {
    let mut frame = must_ok(df! {
        "text" => [Some("é😊é"), Some("a1b22"), Some(""), None, Some("aaa")],
        "pattern" => [Some("é"), Some("[0-9]+"), Some(""), Some("x"), None],
    }, "nullable regex count inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 5, &DataType::Null).into()), "Null-typed regex operand");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["REGEX_COUNT", "REGEXP_COUNT"] {
            let output = execute(&format!(
                "SELECT {function}(text, pattern) AS dynamic, {function}(text, '') AS empty_pattern, \
                 {function}(NULL, 'x') AS null_text, {function}(text, NULL) AS null_pattern, \
                 {function}(untyped, pattern) AS null_text_column, {function}(text, untyped) AS null_pattern_column, \
                 {function}(NULL, NULL) AS null_both FROM texts"
            ), &inputs);
            assert_eq!(must_ok(named_column(&output, "dynamic").i64(), "dynamic regex counts").iter().collect::<Vec<_>>(), [Some(2), Some(2), Some(1), None, None][..rows]);
            assert_eq!(must_ok(named_column(&output, "empty_pattern").i64(), "empty regex counts").iter().collect::<Vec<_>>(), [Some(4), Some(6), Some(1), None, Some(4)][..rows]);
            for name in ["null_text", "null_pattern", "null_text_column", "null_pattern_column", "null_both"] {
                assert_eq!(must_ok(named_column(&output, name).i64(), name).iter().collect::<Vec<_>>(), vec![None; rows], "{function}: {name}");
            }
        }
    }
}

#[test]
fn regex_count_aliases_do_not_hide_invalid_types_patterns_or_bindings_with_nulls() {
    let frame = must_ok(df! { "text" => [Some("abc"), None], "n" => [1_i64, 2] }, "regex error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["REGEX_COUNT", "REGEXP_COUNT"] {
            for arguments in ["n, NULL", "NULL, n", "missing, NULL", "NULL, missing", "text, '['", "CAST(NULL AS STRING), '['", "NULL, '['"] {
                let query = format!("SELECT {function}({arguments}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
    }
}

#[test]
fn regex_count_counts_non_overlapping_matches() {
    let result = execute(
        "SELECT REGEX_COUNT('a1b2c3', '[a-z]') AS letters FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "letters"), vec![3]);
}

#[test]
fn regex_extract_all_returns_a_joinable_list() {
    let result = execute(
        "SELECT LIST_JOIN(REGEX_EXTRACT_ALL('a1b2c3', '[a-z]'), '-') AS letters \
         FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "letters").get(0), "letters").get_str(),
        Some("a-b-c")
    );
}

#[test]
fn split_lists_join_back_to_text() {
    let result = execute(
        "SELECT LIST_JOIN(SPLIT('a,b,c', ','), '|') AS literal, \
         LIST_JOIN(REGEX_SPLIT('a  b  c', '\\s+'), '/') AS regex FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "literal").get(0), "literal").get_str(),
        Some("a|b|c")
    );
    assert_eq!(
        must_ok(named_column(&result, "regex").get(0), "regex").get_str(),
        Some("a/b/c")
    );
}

#[test]
fn greatest_and_least_skip_nulls() {
    let result = execute(
        "SELECT GREATEST(1, 2, CAST(NULL AS INT)) AS g, \
         LEAST(1, 2, CAST(NULL AS INT)) AS l FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "g"), vec![2]);
    assert_eq!(column_i64_values(&result, "l"), vec![1]);
}

#[test]
fn count_distinct_window_counts_unique_values() {
    let result = execute(
        "SELECT COUNT(DISTINCT dept) OVER () AS depts FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "depts"), vec![2; 5]);
}

#[test]
fn correlation_and_covariance_windows_guard_each_partition() {
    let result = execute(
        "SELECT dept, CORR(salary, salary) OVER (PARTITION BY dept) AS corr, \
         COVAR(salary, salary) OVER (PARTITION BY dept) AS cov FROM employees",
        &tables(),
    );
    let depts = column_string_values(&result, "dept");
    for (index, dept) in depts.iter().enumerate() {
        let corr = must_ok(named_column(&result, "corr").get(index), "corr")
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("corr row {index}: {error}"));
        assert!((corr - 1.0).abs() < 1e-9, "row {index}: {corr}");
        let covariance = must_ok(named_column(&result, "cov").get(index), "cov")
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("cov row {index}: {error}"));
        let expected = if *dept == "Eng" { 225_000_000.0 } else { 50_000_000.0 };
        assert!((covariance - expected).abs() < 1e-9, "row {index}: {covariance}");
    }
}

#[test]
fn mode_window_broadcasts_the_most_frequent_value() {
    let result = execute(
        "SELECT MODE(dept) OVER () AS mode FROM employees",
        &tables(),
    );
    for index in 0..result.height() {
        assert_eq!(
            must_ok(named_column(&result, "mode").get(index), "mode").get_str(),
            Some("Eng")
        );
    }
}

#[test]
fn percentile_and_quartile_windows_broadcast_per_partition() {
    let result = execute(
        "SELECT dept, PERCENTILE(salary, 0.5) OVER (PARTITION BY dept) AS med, \
         QUARTILE(salary, 2) OVER (PARTITION BY dept) AS q2 FROM employees",
        &tables(),
    );
    let depts = column_string_values(&result, "dept");
    for (index, dept) in depts.iter().enumerate() {
        let expected = if *dept == "Eng" { 95_000.0 } else { 65_000.0 };
        for name in ["med", "q2"] {
            let value = must_ok(named_column(&result, name).get(index), name)
                .try_extract::<f64>()
                .unwrap_or_else(|error| panic!("{name} row {index}: {error}"));
            assert!((value - expected).abs() < 1e-9, "{name} row {index}: {value}");
        }
    }
}

#[test]
fn window_statistics_broadcast_per_partition() {
    let result = execute(
        "SELECT dept, MEDIAN(salary) OVER (PARTITION BY dept) AS med, \
         COUNT_NULL(salary) OVER (PARTITION BY dept) AS nulls, \
         NULL_RATE(CAST(NULL AS INT)) OVER (PARTITION BY dept) AS rate FROM employees",
        &tables(),
    );
    let depts = column_string_values(&result, "dept");
    for (index, dept) in depts.iter().enumerate() {
        let expected = if *dept == "Eng" { 95_000.0 } else { 65_000.0 };
        let median = must_ok(named_column(&result, "med").get(index), "med")
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("median row {index}: {error}"));
        assert!((median - expected).abs() < 1e-9, "row {index}: {median}");
        assert_eq!(column_i64_values(&result, "nulls")[index], 0);
        let rate = must_ok(named_column(&result, "rate").get(index), "rate")
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("rate row {index}: {error}"));
        assert!((rate - 1.0).abs() < 1e-9, "row {index}: {rate}");
    }
}

#[test]
fn aggregate_windows_broadcast_per_partition() {
    let result = execute(
        "SELECT dept, SUM(salary) OVER (PARTITION BY dept) AS total, \
         AVG(salary) OVER (PARTITION BY dept) AS mean, \
         MIN(salary) OVER (PARTITION BY dept) AS low, \
         MAX(salary) OVER (PARTITION BY dept) AS high, \
         COUNT(*) OVER (PARTITION BY dept) AS n, \
         COUNT_DISTINCT(dept) OVER () AS depts FROM employees",
        &tables(),
    );
    let depts = column_string_values(&result, "dept");
    for (index, dept) in depts.iter().enumerate() {
        let expected = if *dept == "Eng" {
            (285_000, 95_000.0, 80_000, 110_000, 3)
        } else {
            (130_000, 65_000.0, 60_000, 70_000, 2)
        };
        let mean = must_ok(named_column(&result, "mean").get(index), "mean")
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("mean row {index}: {error}"));
        assert_eq!(
            (
                column_i64_values(&result, "total")[index],
                mean,
                column_i64_values(&result, "low")[index],
                column_i64_values(&result, "high")[index],
                column_i64_values(&result, "n")[index],
            ),
            expected,
            "row {index}"
        );
        assert_eq!(column_i64_values(&result, "depts")[index], 2);
    }
    let empty = execute(
        "SELECT SUM(CAST(NULL AS INT)) OVER () AS total FROM employees",
        &tables(),
    );
    for index in 0..empty.height() {
        assert!(must_ok(named_column(&empty, "total").get(index), "total").is_null());
    }
}

#[test]
fn rank_and_dense_rank_handle_ties_and_gaps() {
    let result = execute(
        "SELECT RANK() OVER (ORDER BY age / 10) AS ranked, \
         DENSE_RANK() OVER (ORDER BY age / 10) AS dense FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "ranked"), vec![3, 1, 3, 1, 5]);
    assert_eq!(column_i64_values(&result, "dense"), vec![2, 1, 2, 1, 3]);
    let reversed = execute(
        "SELECT RANK() OVER (PARTITION BY dept ORDER BY salary DESC) AS ranked \
         FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&reversed, "ranked"), vec![3, 2, 2, 1, 1]);
}

#[test]
fn nth_value_returns_the_requested_partition_row() {
    let result = execute(
        "SELECT dept, NTH_VALUE(salary, 2) OVER (PARTITION BY dept) AS second, \
         NTH_VALUE(salary, 5) OVER (PARTITION BY dept) AS missing FROM employees",
        &tables(),
    );
    let depts = column_string_values(&result, "dept");
    let second = column_i64_values(&result, "second");
    for index in 0..result.height() {
        let expected = match depts[index] {
            "Eng" => 95_000,
            "Sales" => 70_000,
            other => panic!("unexpected dept {other}"),
        };
        assert_eq!(second[index], expected, "row {index}");
    }
    for index in 0..result.height() {
        assert!(
            must_ok(named_column(&result, "missing").get(index), "missing").is_null(),
            "row {index}"
        );
    }
}

#[test]
fn first_and_last_value_broadcast_per_partition() {
    let result = execute(
        "SELECT dept, FIRST_VALUE(salary) OVER (PARTITION BY dept) AS first, \
         LAST_VALUE(salary) OVER (PARTITION BY dept) AS last FROM employees",
        &tables(),
    );
    let depts = column_string_values(&result, "dept");
    let first = column_i64_values(&result, "first");
    let last = column_i64_values(&result, "last");
    for index in 0..result.height() {
        let expected = match depts[index] {
            "Eng" => (80_000, 110_000),
            "Sales" => (60_000, 70_000),
            other => panic!("unexpected dept {other}"),
        };
        assert_eq!((first[index], last[index]), expected, "row {index}");
    }
    let all = execute(
        "SELECT FIRST_VALUE(salary) OVER () AS first, \
         LAST_VALUE(salary) OVER () AS last FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&all, "first"), vec![80_000; 5]);
    assert_eq!(column_i64_values(&all, "last"), vec![110_000; 5]);
}

#[test]
fn lag_and_lead_use_input_order_and_reset_per_partition() {
    let result = execute(
        "SELECT LAG(salary) OVER (PARTITION BY dept) AS prev, \
         LEAD(salary) OVER (PARTITION BY dept) AS next, \
         LAG(salary, 2, 0) OVER (PARTITION BY dept) AS filled \
         FROM employees",
        &tables(),
    );
    let values = |name: &str| {
        (0..result.height())
            .map(|row| {
                must_ok(named_column(&result, name).get(row), name)
                    .try_extract::<i64>()
                    .ok()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        values("prev"),
        vec![None, Some(80_000), None, Some(60_000), Some(95_000)]
    );
    assert_eq!(
        values("next"),
        vec![Some(95_000), Some(110_000), Some(70_000), None, None]
    );
    assert_eq!(
        values("filled"),
        vec![Some(0), Some(0), Some(0), Some(0), Some(80_000)]
    );
}

#[test]
fn cumulative_windows_run_without_reordering() {
    let result = execute(
        "SELECT CUM_SUM(salary) OVER (PARTITION BY dept) AS sum, \
         CUM_MIN(salary) OVER (PARTITION BY dept) AS min, \
         CUM_MAX(salary) OVER (PARTITION BY dept) AS max, \
         CUM_COUNT(salary) OVER (PARTITION BY dept) AS count \
         FROM employees",
        &tables(),
    );
    assert_eq!(
        column_i64_values(&result, "sum"),
        vec![80_000, 175_000, 60_000, 130_000, 285_000]
    );
    assert_eq!(
        column_i64_values(&result, "min"),
        vec![80_000, 80_000, 60_000, 60_000, 80_000]
    );
    assert_eq!(
        column_i64_values(&result, "max"),
        vec![80_000, 95_000, 60_000, 70_000, 110_000]
    );
    assert_eq!(column_i64_values(&result, "count"), vec![1, 2, 1, 2, 3]);
}

#[test]
fn row_number_honors_one_order_by_expression() {
    let result = execute(
        "SELECT ROW_NUMBER() OVER (ORDER BY salary DESC) AS rn FROM employees",
        &tables(),
    );
    assert_eq!(column_i64_values(&result, "rn"), vec![3, 2, 5, 4, 1]);
}

#[test]
fn row_number_numbers_rows_and_restarts_per_partition() {
    let result = execute("SELECT ROW_NUMBER() OVER () AS rn FROM employees", &tables());
    assert_eq!(
        column_i64_values(&result, "rn"),
        (1..=result.height() as i64).collect::<Vec<_>>()
    );
    let grouped = execute(
        "SELECT dept, ROW_NUMBER() OVER (PARTITION BY dept) AS rn FROM employees",
        &tables(),
    );
    let mut per_dept = std::collections::HashMap::new();
    for (dept, rn) in column_string_values(&grouped, "dept")
        .into_iter()
        .zip(column_i64_values(&grouped, "rn"))
    {
        let numbers = per_dept.entry(dept.to_string()).or_insert_with(Vec::new);
        numbers.push(rn);
    }
    for (dept, numbers) in per_dept {
        assert_eq!(
            numbers,
            (1..=numbers.len() as i64).collect::<Vec<_>>(),
            "{dept}"
        );
    }
}

#[test]
fn split_part_helpers_preserve_dynamic_unicode_indices_and_nullable_operands() {
    let mut frame = must_ok(df! {
        "text" => [Some("é,😊,z"), Some("a,b"), Some(""), None, Some("x,y")],
        "delimiter" => [Some(","), Some(","), Some(","), Some(","), None],
        "n" => [2_i64, 1, 0, 1, 9],
    }, "dynamic split part inputs");
    must_ok(frame.with_column(polars::prelude::Series::full_null("untyped".into(), 5, &DataType::Null).into()), "Null-typed split operand");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("texts", input);
        for function in ["SPLIT_PART", "REGEXP_SPLIT_PART"] {
            let output = execute(&format!(
                "SELECT {function}(text, ',', n) AS dynamic, {function}(text, delimiter, 1) AS dynamic_delimiter, \
                 {function}(text, ',', 2.9) AS fractional, {function}(text, ',', DATE '1970-01-03') AS date_index, \
                 {function}(text, ',', TIMESTAMP '1970-01-01 00:00:00.000002') AS timestamp_index, \
                 {function}(text, ',', TIME '00:00:00.000000002') AS time_index, \
                 {function}(text, ',', TRUE) AS boolean_index, {function}(text, ',', -9223372036854775808) AS minimum, \
                 {function}(NULL, ',', 1) AS null_text, {function}(untyped, ',', 1) AS null_text_column, \
                 {function}(text, NULL, 1) AS null_delimiter, {function}(text, untyped, 1) AS null_delimiter_column FROM texts"
            ), &inputs);
            assert_eq!(column_optional_string_values(&output, "dynamic"), [Some("😊"), Some("a"), None, None, None][..rows]);
            assert_eq!(column_optional_string_values(&output, "dynamic_delimiter"), [Some("é"), Some("a"), Some(""), None, None][..rows]);
            for name in ["fractional", "date_index", "timestamp_index", "time_index"] {
                assert_eq!(column_optional_string_values(&output, name), [Some("😊"), Some("b"), None, None, Some("y")][..rows]);
            }
            assert_eq!(column_optional_string_values(&output, "boolean_index"), [Some("é"), Some("a"), Some(""), None, Some("x")][..rows]);
            for name in ["minimum", "null_text", "null_text_column", "null_delimiter", "null_delimiter_column"] {
                assert_eq!(named_column(&output, name).dtype(), &DataType::String);
                assert_eq!(column_optional_string_values(&output, name), vec![None; rows]);
            }
        }
    }
}

#[test]
fn regex_split_part_negative_indices_do_not_wrap_twice() {
    let frame = must_ok(df! {
        "text" => ["é,😊,z"; 8],
        "n" => [Some(-1_i64), Some(-3), Some(-4), Some(-6), Some(-7), Some(0), Some(4), None],
    }, "regex split negative bounds");
    let inputs = single_table("texts", frame);
    for function in ["REGEXP_SPLIT_PART", "REGEX_SPLIT_PART"] {
        let output = execute(&format!("SELECT {function}(text, ',', n) AS v FROM texts"), &inputs);
        assert_eq!(column_optional_string_values(&output, "v"), [Some("z"), Some("é"), None, None, None, None, None, None]);
    }
}

#[test]
fn split_part_helpers_preserve_type_and_binding_errors_with_null_positions() {
    let frame = must_ok(df! { "text" => [Some("a,b"), None], "n" => [1_i64, 2] }, "split part error inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let inputs = single_table("texts", input);
        for function in ["SPLIT_PART", "REGEXP_SPLIT_PART"] {
            for arguments in ["n, NULL, 0", "NULL, n, 0", "missing, NULL, 0", "NULL, missing, 0", "text, ',', missing"] {
                let query = format!("SELECT {function}({arguments}) FROM texts");
                assert!(seaglass_sql::engine::statement_translator::execute(&query, &inputs).is_err(), "{query}");
            }
        }
        let output = execute("SELECT SPLIT_PART(NULL, '', 0) AS v FROM texts", &inputs);
        assert!(column_optional_string_values(&output, "v").iter().all(Option::is_none));
    }
}

#[test]
fn split_part_returns_one_based_parts_and_null_when_out_of_range() {
    let result = execute(
        "SELECT SPLIT_PART('a,b,c', ',', 2) AS mid, SPLIT_PART('a,b', ',', 5) AS oob, \
         REGEXP_SPLIT_PART('a  b  c', '\\s+', 2) AS re, \
         REGEXP_SPLIT_PART('a  b  c', '\\s+', -1) AS re_last, \
         REGEXP_SPLIT_PART('abc', '', 2) AS re_empty, \
         SPLIT_PART(CAST(NULL AS STRING), ',', 1) AS missing FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("mid", "b"), ("re", "b"), ("re_last", "c"), ("re_empty", "b")] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).get_str(),
            Some(expected),
            "{name}"
        );
    }
    for name in ["oob", "missing"] {
        assert!(
            must_ok(named_column(&result, name).get(0), name).is_null(),
            "{name} must be null"
        );
    }
}

#[test]
fn levenshtein_is_symmetric_across_empty_unicode_and_edit_boundaries() {
    let inputs = single_table("pairs", must_ok(df! {
        "a" => ["", "saturday", "ab", "😊é", "aaaaab", "é😊", "ab😊", "café"],
        "b" => ["é😊a", "sunday", "ba", "é😊", "baaaaa", "é😊", "abX", "cafe\u{301}"],
    }, "edit distance boundary inputs"));
    let output = execute("SELECT LEVENSHTEIN(a,b) AS forward, LEVENSHTEIN(b,a) AS backward FROM pairs", &inputs);
    for name in ["forward", "backward"] {
        assert_eq!(column_i64_values(&output, name), vec![3, 3, 2, 2, 2, 0, 1, 2], "{name}");
    }
}

#[test]
fn fuzzy_helpers_preserve_unicode_threshold_null_rows_and_empty_schemas() {
    let frame = must_ok(df! {
        "a" => [Some("abcde"), Some("abcd"), Some("é😊"), None, Some("")],
        "b" => ["abcdf", "abce", "éX", "x", ""],
        "n" => [1_i64, 2, 3, 4, 5],
    }, "fuzzy boundary inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let output = execute(
            "SELECT LEVENSHTEIN(a,b) AS distance, SIMILARITY_SCORE(a,b) AS score, FUZZY_MATCH(a,b) AS matched, \
             LEVENSHTEIN(n,b) AS numeric_distance, SIMILARITY_SCORE(a,n) AS numeric_score, FUZZY_MATCH(n,b) AS numeric_match FROM pairs",
            &single_table("pairs", input),
        );
        assert_eq!(must_ok(named_column(&output, "distance").i64(), "Unicode distances").iter().collect::<Vec<_>>(), [Some(1), Some(1), Some(1), None, Some(0)][..rows]);
        assert_eq!(must_ok(named_column(&output, "score").f64(), "normalized scores").iter().collect::<Vec<_>>(), [Some(0.8), Some(0.75), Some(0.5), None, Some(1.0)][..rows]);
        assert_eq!(must_ok(named_column(&output, "matched").bool(), "threshold verdicts").iter().collect::<Vec<_>>(), [Some(true), Some(false), Some(false), Some(false), Some(true)][..rows]);
        assert_eq!(must_ok(named_column(&output, "numeric_distance").i64(), "non-text distances").iter().collect::<Vec<_>>(), vec![None; rows]);
        assert_eq!(must_ok(named_column(&output, "numeric_score").f64(), "non-text scores").iter().collect::<Vec<_>>(), vec![None; rows]);
        assert_eq!(must_ok(named_column(&output, "numeric_match").bool(), "non-text verdicts").iter().collect::<Vec<_>>(), vec![Some(false); rows]);
    }
}

#[test]
fn fuzzy_match_uses_eighty_percent_similarity_and_false_for_non_text() {
    let result = execute(
        "SELECT FUZZY_MATCH('color', 'colour') AS near, FUZZY_MATCH('kitten', 'sitting') AS far, \
         FUZZY_MATCH('', '') AS empty, FUZZY_MATCH('abc', CAST(NULL AS STRING)) AS missing, \
         FUZZY_MATCH(1, 2) AS num FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("near", 1_u8),
        ("far", 0),
        ("empty", 1),
        ("missing", 0),
        ("num", 0),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name)
                .try_extract::<u8>()
                .ok(),
            Some(expected),
            "{name}"
        );
    }
}

#[test]
fn similarity_score_normalizes_levenshtein_distance() {
    let result = execute(
        "SELECT SIMILARITY_SCORE('kitten', 'sitting') AS near, \
         SIMILARITY_SCORE('abc', 'abc') AS same, \
         SIMILARITY_SCORE('', '') AS empty, SIMILARITY_SCORE('abc', '') AS far, \
         SIMILARITY_SCORE('abc', CAST(NULL AS STRING)) AS missing, \
         SIMILARITY_SCORE(1, 2) AS num FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("near", 4.0 / 7.0), ("same", 1.0), ("empty", 1.0), ("far", 0.0)] {
        let actual = must_ok(named_column(&result, name).get(0), name)
            .try_extract::<f64>()
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!((actual - expected).abs() < 1e-9, "{name}: {actual}");
    }
    for name in ["missing", "num"] {
        assert!(
            must_ok(named_column(&result, name).get(0), name).is_null(),
            "{name} must be null"
        );
    }
}

#[test]
fn levenshtein_returns_edit_distance_and_null_for_non_text() {
    let result = execute(
        "SELECT LEVENSHTEIN('kitten', 'sitting') AS d, LEVENSHTEIN('abc', 'abc') AS z, \
         LEVENSHTEIN('abc', CAST(NULL AS STRING)) AS n, LEVENSHTEIN(1, 2) AS num \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("d", 3_i64), ("z", 0)] {
        assert_eq!(
            must_ok(
                must_ok(named_column(&result, name).get(0), name).try_extract::<i64>(),
                name,
            ),
            expected,
            "{name}"
        );
    }
    for name in ["n", "num"] {
        assert!(
            must_ok(named_column(&result, name).get(0), name).is_null(),
            "{name} must be null"
        );
    }
}

#[test]
fn soundex_encodes_names_and_returns_null_without_letters() {
    let result = execute(
        "SELECT SOUNDEX('Robert') AS r, SOUNDEX('Rupert') AS ru, \
         SOUNDEX('Ashcraft') AS a, SOUNDEX('Tymczak') AS t, SOUNDEX('123') AS bad \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [
        ("r", "R163"),
        ("ru", "R163"),
        ("a", "A261"),
        ("t", "T522"),
    ] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), name).get_str(),
            Some(expected),
            "{name}"
        );
    }
    assert!(must_ok(named_column(&result, "bad").get(0), "bad").is_null());
}

#[test]
fn soundex_preserves_nullable_rows_and_string_schema_for_nonstring_inputs() {
    let frame = must_ok(df! {
        "text" => [Some("Robert"), None, Some("123")],
        "number" => [1_i64, 2, 3],
        "flag" => [true, false, true],
    }, "nullable Soundex inputs");
    for input in [frame.clone(), frame.head(Some(0))] {
        let rows = input.height();
        let result = execute(
            "SELECT SOUNDEX(text) AS code, SOUNDEX(number) AS numeric_code, \
             SOUNDEX(flag) AS boolean_code, SOUNDEX(NULL) AS null_code FROM names",
            &single_table("names", input),
        );
        assert_eq!(column_optional_string_values(&result, "code"), [Some("R163"), None, None][..rows]);
        for name in ["numeric_code", "boolean_code", "null_code"] {
            assert_eq!(named_column(&result, name).dtype(), &DataType::String);
            assert_eq!(column_optional_string_values(&result, name), [None, None, None][..rows]);
        }
    }
}

#[test]
fn casts_of_computed_text_trim_surrounding_whitespace() {
    let result = execute(
        "SELECT CAST(COALESCE(' 5 ', '0') AS INT) AS i, \
         CAST(CONCAT('1.5', ' ') AS DOUBLE) AS f, \
         CAST(COALESCE(' 2024-01-15 ', '') AS DATE) AS d \
         FROM employees LIMIT 1",
        &tables(),
    );
    let i: Vec<i64> = must_ok(named_column(&result, "i").i64(), "view i as i64")
        .into_no_null_iter()
        .collect();
    let f: Vec<f64> = must_ok(named_column(&result, "f").f64(), "view f as f64")
        .into_no_null_iter()
        .collect();
    assert_eq!(i, vec![5]);
    assert_eq!(f, vec![1.5]);
    assert_eq!(
        must_ok(named_column(&result, "d").get(0), "read d").to_string(),
        "2024-01-15"
    );
}

#[test]
fn type_checks_trim_surrounding_whitespace() {
    let result = execute(
        "SELECT IS_DATE(' 2024-01-15 ') AS d, \
         IS_DATETIME(' 2024-01-15 10:30:00 ') AS dt FROM employees LIMIT 1",
        &tables(),
    );
    assert_eq!(
        must_ok(named_column(&result, "d").get(0), "read d").to_string(),
        "true"
    );
    assert_eq!(
        must_ok(named_column(&result, "dt").get(0), "read dt").to_string(),
        "true"
    );
}


#[test]
fn is_boolean_accepts_numeric_zero_and_one() {
    let result = execute(
        "SELECT IS_BOOLEAN(1.0) AS one, IS_BOOLEAN(0.0) AS zero, \
         IS_BOOLEAN(2.0) AS two, IS_BOOLEAN('false') AS false_spelling, \
         CAST('false' AS BOOLEAN) AS parsed_false, CAST(2 AS BOOLEAN) AS cast_two \
         FROM employees LIMIT 1",
        &tables(),
    );
    for (name, expected) in [("one", true), ("zero", true), ("two", false), ("false_spelling", true), ("parsed_false", false), ("cast_two", true)] {
        assert_eq!(
            must_ok(named_column(&result, name).get(0), "read boolean").to_string(),
            expected.to_string(),
            "{name}"
        );
    }
}

#[test]
fn list_set_operations_preserve_null_operands_empty_sets_and_null_elements() {
    let mut frame = must_ok(df! { "left" => [Some("a,b,a"),None,Some("b,c"),Some("é,😊")], "right" => [Some("b,c,b"),Some("a"),None,Some("😊,x")] }, "set inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),4,&DataType::Null).into()),"NULL set input");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,2)),"chunked set input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for (function,first,last,empty_left,empty_right,null_count) in [
            ("LIST_UNION","a:b:c","x:é:😊",2,2,1), ("ARRAY_UNION","a:b:c","x:é:😊",2,2,1),
            ("LIST_INTERSECT","b","😊",0,0,0), ("ARRAY_INTERSECT","b","😊",0,0,0),
            ("LIST_DIFFERENCE","a","é",0,2,0), ("ARRAY_EXCEPT","a","é",0,2,0),
            ("LIST_SYMMETRIC_DIFFERENCE","a:c","x:é",2,2,0),
        ] {
            let output = execute(&format!("SELECT ARRAY_JOIN(LIST_SORT({function}(SPLIT(left, ','),SPLIT(right, ','))), ':') AS dynamic, {function}(NULL,SPLIT(right, ',')) AS null_left, {function}(SPLIT(left, ','),NULL) AS null_right, {function}(untyped,SPLIT(right, ',')) AS null_column, {function}(NULL,NULL) AS both_null, ARRAY_LENGTH({function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)]),ARRAY[CAST(1 AS BIGINT),2,2])) AS empty_left, ARRAY_LENGTH({function}(ARRAY[CAST(1 AS BIGINT),2,2],LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)]))) AS empty_right, {function}(ARRAY[NULL,NULL],ARRAY[NULL]) AS null_elements FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            assert_eq!(must_ok(named_column(&output,"dynamic").str(),"set values").iter().collect::<Vec<_>>(),[Some(first),None,None,Some(last)][start..start+rows],"{function}");
            for name in ["null_left","null_right","null_column"] {
                assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::String)),"{function}: {name}");
                assert_eq!(named_column(&output,name).null_count(),rows,"{function}: {name}");
            }
            assert_eq!(named_column(&output,"both_null").dtype(),&DataType::List(Box::new(DataType::Null)));
            assert_eq!(named_column(&output,"both_null").null_count(),rows);
            assert_eq!(column_i64_values(&output,"empty_left"),vec![empty_left;rows],"{function}");
            assert_eq!(column_i64_values(&output,"empty_right"),vec![empty_right;rows],"{function}");
            let lists = must_ok(named_column(&output,"null_elements").list(),"NULL-element sets");
            assert_eq!(lists.inner_dtype(),&DataType::Null);
            for list in lists.amortized_iter() { let list = must_some(list,"non-NULL set"); assert_eq!(list.as_ref().len(),null_count); assert_eq!(list.as_ref().null_count(),null_count); }
        }
    }
}

#[test]
fn list_set_operations_validate_both_operands_even_on_empty_input() {
    let frame = must_ok(df! { "text" => ["a"], "number" => [1_i64] },"set errors");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for function in ["LIST_UNION","ARRAY_UNION","LIST_INTERSECT","ARRAY_INTERSECT","LIST_DIFFERENCE","ARRAY_EXCEPT","LIST_SYMMETRIC_DIFFERENCE"] {
            for arguments in ["text,ARRAY[1]","ARRAY[1],text","number,NULL","NULL,number","TRUE,NULL","NULL,TRUE","missing,ARRAY[1]","ARRAY[1],missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"),&inputs).is_err(),"{function}({arguments})");
            }
        }
    }
}

#[test]
fn list_sets_broadcast_nullable_lists_and_preserve_numeric_boolean_and_date_types() {
    let frame = must_ok(df! { "text" => [Some("a,b"),None], "value" => [1.5_f64,2.0] },"typed set inputs");
    for input in [frame.clone(),frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for (function,expected,bool_len,date_len) in [
            ("LIST_UNION",vec![1.0,1.5,2.0],2,2), ("ARRAY_UNION",vec![1.0,1.5,2.0],2,2),
            ("LIST_INTERSECT",vec![],1,1), ("ARRAY_INTERSECT",vec![],1,1),
            ("LIST_DIFFERENCE",vec![1.0,2.0],1,1), ("ARRAY_EXCEPT",vec![1.0,2.0],1,1),
            ("LIST_SYMMETRIC_DIFFERENCE",vec![1.0,1.5,2.0],1,1),
        ] {
            let output = execute(&format!("SELECT LIST_SORT({function}(ARRAY[1,2,2],ARRAY[value])) AS numeric, {function}(ARRAY[TRUE,FALSE,TRUE],ARRAY[TRUE]) AS flags, {function}(ARRAY[DATE '2026-11-06',DATE '2026-11-07'],ARRAY[DATE '2026-11-07']) AS days, {function}(ARRAY['b','c'],SPLIT(text, ',')) AS scalar_left, {function}(SPLIT(text, ','),ARRAY['b','c']) AS scalar_right FROM input"),&inputs);
            for (name,dtype) in [("numeric",DataType::Float64),("flags",DataType::Boolean),("days",DataType::Date),("scalar_left",DataType::String),("scalar_right",DataType::String)] {
                assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(dtype)),"{function}: {name}");
            }
            if rows != 0 {
                let numbers = must_some(must_ok(named_column(&output,"numeric").list(),"numeric sets").get_as_series(0),"numeric row");
                assert_eq!(must_ok(numbers.f64(),"promoted set values").iter().collect::<Vec<_>>(),expected.iter().copied().map(Some).collect::<Vec<_>>(),"{function}");
                for (name,len) in [("flags",bool_len),("days",date_len)] {
                    assert_eq!(must_some(must_ok(named_column(&output,name).list(),name).get_as_series(0),"typed set row").len(),len,"{function}: {name}");
                }
                for name in ["scalar_left","scalar_right"] {
                    let lists = must_ok(named_column(&output,name).list(),name);
                    assert!(lists.get_as_series(0).is_some());
                    assert!(lists.get_as_series(1).is_none());
                }
            }
        }
    }
}

#[test]
fn array_to_list_accepts_null_sources_without_accepting_variable_lists() {
    let mut frame = must_ok(df! { "id" => [1_i64,2,3] },"array conversion inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),3,&DataType::Null).into()),"NULL array input");
    let values = Series::new("".into(),[Some(1_i64),None]);
    let lists = Series::new("fixed".into(),vec![Some(values.clone()),None,Some(values)]);
    let fixed = must_ok(lists.cast(&DataType::Array(Box::new(DataType::Int64),2)),"fixed input");
    must_ok(frame.with_column(fixed.into()),"fixed array column");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,2)),"chunked array input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        let output = execute("SELECT ARRAY_TO_LIST(NULL) AS null_literal, ARRAY_TO_LIST(untyped) AS null_column, ARRAY_TO_LIST(fixed) AS numbers, ARRAY_TO_LIST(LIST_TO_ARRAY(ARRAY[TRUE,NULL],2)) AS booleans, ARRAY_TO_LIST(LIST_TO_ARRAY(ARRAY['é',NULL,'😊'],3)) AS strings, ARRAY_TO_LIST(LIST_TO_ARRAY(ARRAY[DATE '2026-11-06',NULL],2)) AS dates FROM input",&inputs);
        assert_eq!(output.height(),rows);
        for (name,dtype) in [("null_literal",DataType::Null),("null_column",DataType::Null),("numbers",DataType::Int64),("booleans",DataType::Boolean),("strings",DataType::String),("dates",DataType::Date)] {
            assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(dtype)),"{name}");
        }
        for name in ["null_literal","null_column"] { assert_eq!(named_column(&output,name).null_count(),rows); }
        let numbers = must_ok(named_column(&output,"numbers").list(),"converted numbers");
        for row in 0..rows {
            if start + row == 1 { assert!(numbers.get_as_series(row).is_none()); }
            else { let values = must_some(numbers.get_as_series(row),"numeric row"); assert_eq!(must_ok(values.i64(),"numeric values").iter().collect::<Vec<_>>(),[Some(1),None]); }
            let list = |name| must_some(must_ok(named_column(&output,name).list(),name).get_as_series(row),"converted row");
            assert_eq!(must_ok(list("booleans").bool(),"Boolean values").iter().collect::<Vec<_>>(),[Some(true),None]);
            assert_eq!(must_ok(list("strings").str(),"string values").iter().collect::<Vec<_>>(),[Some("é"),None,Some("😊")]);
        }
        let dates = execute("SELECT CAST(LIST_FIRST(ARRAY_TO_LIST(LIST_TO_ARRAY(ARRAY[DATE '2026-11-06',NULL],2))) AS VARCHAR) AS day FROM input",&inputs);
        assert_eq!(must_ok(named_column(&dates,"day").str(),"converted dates").iter().collect::<Vec<_>>(),vec![Some("2026-11-06");rows]);
        for source in ["id","TRUE","'text'","ARRAY[1,2]","SPLIT('a,b', ',')","missing"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT ARRAY_TO_LIST({source}) FROM input"),&inputs).is_err(),"{source}");
        }
    }
}

#[test]
fn list_head_and_tail_keep_null_sources_and_typed_nullable_elements() {
    let mut frame = must_ok(df! { "count" => [Some(1_i64),None,Some(0),Some(9),Some(2)] },"list edge inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),5,&DataType::Null).into()),"NULL edge source");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,3)),"chunked edge input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["LIST_HEAD","LIST_TAIL"] {
            let output = execute(&format!("SELECT {function}(NULL,count) AS null_literal, {function}(untyped,count) AS null_column, {function}(ARRAY[CAST(1 AS BIGINT),NULL,3],count) AS numeric, {function}(ARRAY[TRUE,NULL,FALSE],count) AS booleans, {function}(ARRAY['é',NULL,'😊'],count) AS strings, {function}(ARRAY[NULL,NULL],count) AS null_elements, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)]),count) AS empty FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for (name,dtype) in [("null_literal",DataType::Null),("null_column",DataType::Null),("numeric",DataType::Int64),("booleans",DataType::Boolean),("strings",DataType::String),("null_elements",DataType::Null),("empty",DataType::Int64)] {
                assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(dtype)),"{function}: {name}");
            }
            for name in ["null_literal","null_column"] { assert_eq!(named_column(&output,name).null_count(),rows); }
            let numeric = if function == "LIST_HEAD" { [Some(vec![Some(1)]),None,Some(vec![]),Some(vec![Some(1),None,Some(3)]),Some(vec![Some(1),None])] }
                else { [Some(vec![Some(3)]),None,Some(vec![]),Some(vec![Some(1),None,Some(3)]),Some(vec![None,Some(3)])] };
            for row in 0..rows {
                let index = start + row;
                let list = |name| must_ok(named_column(&output,name).list(),name).get_as_series(row);
                let actual = list("numeric").map(|values| must_ok(values.i64(),"numeric edges").iter().collect::<Vec<_>>());
                assert_eq!(actual,numeric[index],"{function}: {index}");
                if index == 1 {
                    for name in ["booleans","strings","null_elements","empty"] { assert!(list(name).is_none(),"{function}: {name}"); }
                } else {
                    assert_eq!(must_some(list("empty"),"empty edge list").len(),0);
                    let nulls = must_some(list("null_elements"),"NULL-element edge list");
                    let length = [1,0,0,2,2][index];
                    assert_eq!(nulls.len(),length);
                    assert_eq!(nulls.null_count(),length);
                    let values = must_some(list("strings"),"string edge list");
                    let expected = numeric[index].as_ref().expect("non-NULL count").iter().map(|value| match value { Some(1) => Some("é"),Some(3) => Some("😊"),_ => None }).collect::<Vec<_>>();
                    assert_eq!(must_ok(values.str(),"string edges").iter().collect::<Vec<_>>(),expected);
                }
            }
            for source in ["count","TRUE","'text'","missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({source},1) FROM input"),&inputs).is_err(),"{function}: {source}");
            }
        }
    }
}

#[test]
fn list_slice_aliases_preserve_null_sources_and_nullable_bound_cardinality() {
    let mut frame = must_ok(df! { "start" => [Some(1_i64),Some(2),None,Some(2),Some(9),Some(1)], "length" => [Some(2_i64),Some(2),Some(1),None,Some(2),Some(0)] },"slice inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),6,&DataType::Null).into()),"NULL slice source");
    let mut chunked = frame.head(Some(3));
    must_ok(chunked.vstack_mut(&frame.slice(3,3)),"chunked slice input");
    for (input,offset) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(2,2),2),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["LIST_SLICE","ARRAY_SLICE"] {
            let output = execute(&format!("SELECT {function}(NULL,start,length) AS null_literal, {function}(untyped,start,length) AS null_column, {function}(ARRAY[CAST(1 AS BIGINT),NULL,3],start,length) AS numeric, {function}(ARRAY['é',NULL,'😊'],start,length) AS strings, {function}(ARRAY[NULL,NULL],start,length) AS null_elements, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)]),start,length) AS empty FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for (name,dtype) in [("null_literal",DataType::Null),("null_column",DataType::Null),("numeric",DataType::Int64),("strings",DataType::String),("null_elements",DataType::Null),("empty",DataType::Int64)] {
                assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(dtype)),"{function}: {name}");
            }
            for name in ["null_literal","null_column"] { assert_eq!(named_column(&output,name).null_count(),rows); }
            let expected = [Some(vec![Some(1),None]),Some(vec![None]),None,None,Some(vec![]),Some(vec![])];
            for row in 0..rows {
                let index = offset+row;
                let list = |name| must_ok(named_column(&output,name).list(),name).get_as_series(row);
                assert_eq!(list("numeric").map(|values| must_ok(values.i64(),"slice numbers").iter().collect::<Vec<_>>()),expected[index]);
                let strings = expected[index].as_ref().map(|values| values.iter().map(|value| match value { Some(1) => Some("é".to_owned()),Some(3) => Some("😊".to_owned()),_ => None }).collect::<Vec<_>>());
                assert_eq!(list("strings").map(|values| must_ok(values.str(),"slice strings").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>()),strings);
                if index == 2 || index == 3 { assert!(list("empty").is_none()); assert!(list("null_elements").is_none()); }
                else {
                    assert_eq!(must_some(list("empty"),"empty sliced list").len(),0);
                    let nulls = must_some(list("null_elements"),"NULL-element slice");
                    let length = [2,1,0,0,0,0][index];
                    assert_eq!(nulls.len(),length);
                    assert_eq!(nulls.null_count(),length);
                }
            }
            for arguments in ["TRUE,1,1","missing,1,1","NULL,missing,1","NULL,1,missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"),&inputs).is_err(),"{function}({arguments})");
            }
        }
    }
}

#[test]
fn list_extrema_aliases_accept_null_sources_and_preserve_element_result_types() {
    let mut frame = must_ok(df! { "id" => [1_i64,2,3,4] },"extrema inputs");
    let numbers = Series::new("numbers".into(),vec![Some(Series::new("".into(),[Some(3_i64),None,Some(-2),Some(3)])),None,Some(Series::new_empty("".into(),&DataType::Int64)),Some(Series::full_null("".into(),2,&DataType::Int64))]);
    must_ok(frame.with_column(numbers.into()),"extrema lists");
    must_ok(frame.with_column(Series::full_null("untyped".into(),4,&DataType::Null).into()),"NULL extrema column");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,2)),"chunked extrema inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for (function,number,flag,text,day) in [("LIST_MIN",-2,false,"a","2026-11-06"),("ARRAY_MIN",-2,false,"a","2026-11-06"),("LIST_MAX",3,true,"😊","2026-11-07"),("ARRAY_MAX",3,true,"😊","2026-11-07")] {
            let output = execute(&format!("SELECT {function}(NULL) AS null_literal, {function}(untyped) AS null_column, {function}(ARRAY[NULL,NULL]) AS null_elements, {function}(numbers) AS numeric, {function}(ARRAY[TRUE,NULL,FALSE]) AS flags, {function}(ARRAY['é',NULL,'a','😊']) AS strings, {function}(ARRAY[DATE '2026-11-06',NULL,DATE '2026-11-07']) AS dates, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)])) AS empty, {function}(ARRAY[1.5,NULL,-2.5]) AS floats FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for (name,dtype) in [("null_literal",DataType::Null),("null_column",DataType::Null),("null_elements",DataType::Null),("numeric",DataType::Int64),("flags",DataType::Boolean),("strings",DataType::String),("dates",DataType::Date),("empty",DataType::Int64),("floats",DataType::Float64)] {
                assert_eq!(named_column(&output,name).dtype(),&dtype,"{function}: {name}");
            }
            for name in ["null_literal","null_column","null_elements","empty"] { assert_eq!(named_column(&output,name).null_count(),rows,"{function}: {name}"); }
            assert_eq!(must_ok(named_column(&output,"numeric").i64(),"numeric extrema").iter().collect::<Vec<_>>(),[Some(number),None,None,None][start..start+rows]);
            assert_eq!(must_ok(named_column(&output,"flags").bool(),"Boolean extrema").iter().collect::<Vec<_>>(),vec![Some(flag);rows]);
            assert_eq!(must_ok(named_column(&output,"strings").str(),"text extrema").iter().collect::<Vec<_>>(),vec![Some(text);rows]);
            assert_eq!(must_ok(named_column(&output,"floats").f64(),"float extrema").iter().collect::<Vec<_>>(),vec![Some(if flag { 1.5 } else { -2.5 });rows]);
            let dates = execute(&format!("SELECT CAST({function}(ARRAY[DATE '2026-11-06',NULL,DATE '2026-11-07']) AS VARCHAR) AS day FROM input"),&inputs);
            assert_eq!(must_ok(named_column(&dates,"day").str(),"date extrema").iter().collect::<Vec<_>>(),vec![Some(day);rows]);
            for source in ["id","TRUE","'text'","DATE '2026-11-06'","missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({source}) FROM input"),&inputs).is_err(),"{function}: {source}");
            }
        }
    }
}

#[test]
fn list_averages_preserve_null_empty_and_typed_nullable_results() {
    let mut frame = must_ok(df! { "id" => [1_i64,2,3,4] },"average inputs");
    let values = Series::new("numbers".into(),vec![Some(Series::new("".into(),[Some(1_i64),None,Some(2),Some(9)])),None,Some(Series::new_empty("".into(),&DataType::Int64)),Some(Series::full_null("".into(),2,&DataType::Int64))]);
    must_ok(frame.with_column(values.into()),"average lists");
    must_ok(frame.with_column(Series::full_null("untyped".into(),4,&DataType::Null).into()),"NULL average input");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,2)),"chunked average input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for (function,expected) in [("LIST_MEAN",4.0),("ARRAY_AVG",4.0),("LIST_MEDIAN",2.0),("ARRAY_MEDIAN",2.0)] {
            let output = execute(&format!("SELECT {function}(NULL) AS null_literal, {function}(untyped) AS null_column, {function}(ARRAY[NULL,NULL]) AS null_elements, {function}(numbers) AS numeric, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)])) AS empty, {function}(ARRAY[CAST(1 AS REAL),NULL,CAST(3 AS REAL)]) AS float32, {function}(ARRAY[1,2]) AS fractional, {function}(ARRAY[DATE '2026-11-06',NULL,DATE '2026-11-08']) AS dates FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for name in ["null_literal","null_column","null_elements","numeric","empty","fractional"] { assert_eq!(named_column(&output,name).dtype(),&DataType::Float64,"{function}: {name}"); }
            assert_eq!(named_column(&output,"float32").dtype(),&DataType::Float32);
            assert_eq!(named_column(&output,"dates").dtype(),&DataType::Datetime(polars::prelude::TimeUnit::Microseconds,None));
            for name in ["null_literal","null_column","null_elements","empty"] { assert_eq!(named_column(&output,name).null_count(),rows,"{function}: {name}"); }
            assert_eq!(must_ok(named_column(&output,"numeric").f64(),"average values").iter().collect::<Vec<_>>(),[Some(expected),None,None,None][start..start+rows]);
            assert_eq!(must_ok(named_column(&output,"float32").f32(),"Float32 average").iter().collect::<Vec<_>>(),vec![Some(2.0);rows]);
            assert_eq!(must_ok(named_column(&output,"fractional").f64(),"fractional average").iter().collect::<Vec<_>>(),vec![Some(1.5);rows]);
            let dates = execute(&format!("SELECT CAST(CAST({function}(ARRAY[DATE '2026-11-06',NULL,DATE '2026-11-08']) AS DATE) AS VARCHAR) AS day FROM input"),&inputs);
            assert_eq!(must_ok(named_column(&dates,"day").str(),"temporal average").iter().collect::<Vec<_>>(),vec![Some("2026-11-07");rows]);
            for source in ["id","TRUE","'text'","DATE '2026-11-06'","missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({source}) FROM input"),&inputs).is_err(),"{function}: {source}");
            }
        }
    }
}

#[test]
fn list_dispersion_aliases_preserve_sample_statistics_and_nullable_result_types() {
    let mut frame = must_ok(df! { "id" => [1_i64,2,3,4,5,6] },"dispersion inputs");
    let values = Series::new("numbers".into(),vec![Some(Series::new("".into(),[Some(1_i64),None,Some(3),Some(5)])),None,Some(Series::new_empty("".into(),&DataType::Int64)),Some(Series::full_null("".into(),2,&DataType::Int64)),Some(Series::new("".into(),[Some(7_i64),None])),Some(Series::new("".into(),[7_i64,7]))]);
    must_ok(frame.with_column(values.into()),"dispersion lists");
    must_ok(frame.with_column(Series::full_null("untyped".into(),6,&DataType::Null).into()),"NULL dispersion source");
    let mut chunked = frame.head(Some(3));
    must_ok(chunked.vstack_mut(&frame.slice(3,3)),"chunked dispersion inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(3,3),3),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for (function,expected) in [("LIST_STD",2.0),("ARRAY_STD",2.0),("LIST_VAR",4.0),("ARRAY_VAR",4.0)] {
            let output = execute(&format!("SELECT {function}(NULL) AS null_literal, {function}(untyped) AS null_column, {function}(ARRAY[NULL,NULL]) AS null_elements, {function}(numbers) AS numeric, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)])) AS empty, {function}(ARRAY[CAST(1 AS REAL),NULL,CAST(3 AS REAL),CAST(5 AS REAL)]) AS float32, {function}(ARRAY[1,NULL]) AS singleton, {function}(ARRAY[1,2]) AS pair FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for name in ["null_literal","null_column","null_elements","numeric","empty","singleton","pair"] { assert_eq!(named_column(&output,name).dtype(),&DataType::Float64,"{function}: {name}"); }
            assert_eq!(named_column(&output,"float32").dtype(),&DataType::Float32);
            for name in ["null_literal","null_column","null_elements","empty","singleton"] { assert_eq!(named_column(&output,name).null_count(),rows,"{function}: {name}"); }
            assert_eq!(must_ok(named_column(&output,"numeric").f64(),"sample dispersion").iter().collect::<Vec<_>>(),[Some(expected),None,None,None,None,Some(0.0)][start..start+rows]);
            assert_eq!(must_ok(named_column(&output,"float32").f32(),"Float32 dispersion").iter().collect::<Vec<_>>(),vec![Some(expected as f32);rows]);
            let pair = if function.ends_with("STD") { 0.5_f64.sqrt() } else { 0.5 };
            for value in must_ok(named_column(&output,"pair").f64(),"two-value dispersion").iter() {
                assert!((must_some(value,"defined sample dispersion")-pair).abs()<1e-12,"{function}");
            }
            for source in ["id","TRUE","'text'","DATE '2026-11-06'","missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({source}) FROM input"),&inputs).is_err(),"{function}: {source}");
            }
        }
    }
}

#[test]
fn list_sum_aliases_preserve_null_sources_zero_empty_sums_and_native_types() {
    let mut frame = must_ok(df! { "id" => [1_i64,2,3,4] },"sum inputs");
    let values = Series::new("numbers".into(),vec![Some(Series::new("".into(),[Some(1_i64),None,Some(-2),Some(4)])),None,Some(Series::new_empty("".into(),&DataType::Int64)),Some(Series::full_null("".into(),2,&DataType::Int64))]);
    must_ok(frame.with_column(values.into()),"sum lists");
    must_ok(frame.with_column(Series::full_null("untyped".into(),4,&DataType::Null).into()),"NULL sum source");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,2)),"chunked sum input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["LIST_SUM","ARRAY_SUM"] {
            let output = execute(&format!("SELECT {function}(NULL) AS null_literal, {function}(untyped) AS null_column, {function}(numbers) AS numeric, {function}(ARRAY[TRUE,NULL,FALSE,TRUE]) AS flags, {function}(ARRAY[TRUE,FALSE,TRUE]) AS no_null_flags, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)])) AS empty, {function}(ARRAY[CAST(NULL AS BIGINT),NULL]) AS null_elements, {function}(ARRAY[CAST(1.5 AS REAL),NULL,CAST(2 AS REAL)]) AS float32, {function}(ARRAY[1.5,NULL,2.0]) AS float64 FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for (name,dtype) in [("null_literal",DataType::Null),("null_column",DataType::Null),("numeric",DataType::Int64),("empty",DataType::Int64),("null_elements",DataType::Int64),("flags",DataType::UInt32),("no_null_flags",DataType::UInt32),("float32",DataType::Float32),("float64",DataType::Float64)] {
                assert_eq!(named_column(&output,name).dtype(),&dtype,"{function}: {name}");
            }
            for name in ["null_literal","null_column"] { assert_eq!(named_column(&output,name).null_count(),rows); }
            assert_eq!(must_ok(named_column(&output,"numeric").i64(),"nullable sums").iter().collect::<Vec<_>>(),[Some(3),None,Some(0),Some(0)][start..start+rows]);
            for name in ["empty","null_elements"] { assert_eq!(column_i64_values(&output,name),vec![0;rows]); }
            for name in ["flags","no_null_flags"] { assert_eq!(must_ok(named_column(&output,name).u32(),"Boolean sums").iter().collect::<Vec<_>>(),vec![Some(2);rows]); }
            assert_eq!(must_ok(named_column(&output,"float32").f32(),"Float32 sums").iter().collect::<Vec<_>>(),vec![Some(3.5);rows]);
            assert_eq!(must_ok(named_column(&output,"float64").f64(),"Float64 sums").iter().collect::<Vec<_>>(),vec![Some(3.5);rows]);
            for source in ["id","TRUE","'text'","DATE '2026-11-06'","missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({source}) FROM input"),&inputs).is_err(),"{function}: {source}");
            }
        }
    }
}

#[test]
fn list_replace_aliases_support_per_row_values_null_matching_and_scalar_lists() {
    let mut frame = must_ok(df! { "old" => [Some("a"),None,Some("b"),Some("z")], "new" => [Some("x"),Some("😊"),None,Some("q")] },"replacement inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),4,&DataType::Null).into()),"NULL replacement source");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,2)),"chunked replacement input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["LIST_REPLACE","ARRAY_REPLACE"] {
            let output = execute(&format!("SELECT {function}(ARRAY['a',NULL,'b','a'],old,new) AS dynamic, {function}(ARRAY[old,NULL,old],old,new) AS vector_source, {function}(NULL,old,new) AS null_literal, {function}(untyped,old,new) AS null_column, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS VARCHAR)]),old,new) AS empty FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for name in ["dynamic","vector_source","empty"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::String))); }
            let expected = [vec![Some("x"),None,Some("b"),Some("x")],vec![Some("a"),Some("😊"),Some("b"),Some("a")],vec![Some("a"),None,None,Some("a")],vec![Some("a"),None,Some("b"),Some("a")]];
            for row in 0..rows {
                let index = start+row;
                let list = |name| must_some(must_ok(named_column(&output,name).list(),name).get_as_series(row),"replacement row");
                assert_eq!(must_ok(list("dynamic").str(),"replaced strings").iter().collect::<Vec<_>>(),expected[index]);
                let replacement = [Some("x"),Some("😊"),None,Some("q")][index];
                let expected = if index == 1 { vec![replacement;3] } else { vec![replacement,None,replacement] };
                assert_eq!(must_ok(list("vector_source").str(),"per-row source").iter().collect::<Vec<_>>(),expected);
                assert_eq!(list("empty").len(),0);
            }
            for name in ["null_literal","null_column"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::Null))); assert_eq!(named_column(&output,name).null_count(),rows); }
        }
    }
}

#[test]
fn list_replace_aliases_preserve_native_mapping_casts_types_and_errors() {
    let frame = must_ok(df! { "id" => [1_i64,2] },"mapping inputs");
    for input in [frame.clone(),frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["LIST_REPLACE","ARRAY_REPLACE"] {
            for (arguments,expected) in [("ARRAY[CAST(1 AS BIGINT),2,NULL,1], ARRAY[1,2], ARRAY[9,8]",vec![Some(9),Some(8),None,Some(9)]),("ARRAY[CAST(1 AS BIGINT),2,NULL], ARRAY[1,2], 7",vec![Some(7),Some(7),None]),("ARRAY[CAST(1 AS BIGINT),2,NULL], '1', '9'",vec![Some(9),Some(2),None])] {
                let output = execute(&format!("SELECT {function}({arguments}) AS result FROM input"),&inputs);
                let lists = must_ok(named_column(&output,"result").list(),"mapped numeric lists");
                assert_eq!(lists.inner_dtype(),&DataType::Int64);
                for row in 0..rows { let values = must_some(lists.get_as_series(row),"mapped numbers"); assert_eq!(must_ok(values.i64(),"numeric mapping").iter().collect::<Vec<_>>(),expected); }
            }
            let flags = execute(&format!("SELECT {function}(ARRAY[TRUE,NULL,FALSE], TRUE, FALSE) AS flags FROM input"),&inputs);
            assert_eq!(named_column(&flags,"flags").dtype(),&DataType::List(Box::new(DataType::Boolean)));
            for row in 0..rows { let values = must_some(must_ok(named_column(&flags,"flags").list(),"Boolean mapping").get_as_series(row),"Boolean row"); assert_eq!(must_ok(values.bool(),"Boolean values").iter().collect::<Vec<_>>(),[Some(false),None,Some(false)]); }
            for arguments in ["id,1,2","TRUE,TRUE,FALSE","missing,1,2","ARRAY[1],missing,2","ARRAY[1],1,missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"),&inputs).is_err(),"{function}({arguments})");
            }
        }
    }
    let inputs = single_table("input",frame);
    for function in ["LIST_REPLACE","ARRAY_REPLACE"] {
        for arguments in ["ARRAY[1],ARRAY[1,1],ARRAY[2,3]","ARRAY[1],ARRAY[1,2],ARRAY[2,3,4]","ARRAY[1],1,'bad'"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"),&inputs).is_err(),"{function}({arguments})");
        }
    }
}

#[test]
fn array_insert_preserves_null_sources_and_broadcasts_positions_and_values() {
    let mut frame = must_ok(df! { "position" => [Some(1_i64),Some(2),Some(9),None,Some(i64::MAX)], "value" => [Some("x"),None,Some("😊"),Some("q"),Some("z")] },"insertion inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),5,&DataType::Null).into()),"NULL insertion source");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,3)),"chunked insertion inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        let output = execute("SELECT ARRAY_INSERT(NULL,position,value) AS null_literal, ARRAY_INSERT(untyped,position,value) AS null_column, ARRAY_INSERT(ARRAY['a',NULL,'b'],position,value) AS dynamic, ARRAY_INSERT(LIST_DROP_NULLS(ARRAY[CAST(NULL AS VARCHAR)]),position,value) AS empty, ARRAY_INSERT(ARRAY[CAST(1 AS BIGINT),2],position,NULL) AS numeric FROM input",&inputs);
        assert_eq!(output.height(),rows);
        for name in ["null_literal","null_column","dynamic","empty"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::String)),"{name}"); }
        assert_eq!(named_column(&output,"numeric").dtype(),&DataType::List(Box::new(DataType::Int64)));
        for name in ["null_literal","null_column"] { assert_eq!(named_column(&output,name).null_count(),rows); }
        let expected = [Some(vec![Some("x"),Some("a"),None,Some("b")]),Some(vec![Some("a"),None,None,Some("b")]),Some(vec![Some("a"),None,Some("b"),Some("😊")]),None,Some(vec![Some("a"),None,Some("b"),Some("z")])];
        for row in 0..rows {
            let index = start+row;
            let list = |name| must_ok(named_column(&output,name).list(),name).get_as_series(row);
            assert_eq!(list("dynamic").map(|values| must_ok(values.str(),"inserted strings").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>()),expected[index].as_ref().map(|values| values.iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>()));
            if index == 3 { assert!(list("empty").is_none()); assert!(list("numeric").is_none()); }
            else {
                let empty = must_some(list("empty"),"inserted empty row");
                assert_eq!(must_ok(empty.str(),"empty insertion values").iter().collect::<Vec<_>>(),vec![[Some("x"),None,Some("😊"),Some("q"),Some("z")][index]]);
                let numeric = must_some(list("numeric"),"numeric insertion row");
                assert_eq!(must_ok(numeric.i64(),"inserted NULL element").iter().collect::<Vec<_>>(),[vec![None,Some(1),Some(2)],vec![Some(1),None,Some(2)],vec![Some(1),Some(2),None],vec![],vec![Some(1),Some(2),None]][index]);
            }
        }
        for arguments in ["position,1,'x'","TRUE,1,'x'","NULL,0,'x'","NULL,-1,'x'","NULL,missing,'x'","NULL,1,missing"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT ARRAY_INSERT({arguments}) FROM input"),&inputs).is_err(),"{arguments}");
        }
    }
    for position in [0_i64,-1,i64::MIN] {
        let inputs = single_table("input",must_ok(df! { "position" => [position] },"invalid insertion position"));
        assert!(seaglass_sql::engine::statement_translator::execute("SELECT ARRAY_INSERT(NULL,position,'x') FROM input",&inputs).is_err(),"{position}");
    }
}

#[test]
fn array_append_prepend_distinguish_null_sources_empty_lists_and_null_values() {
    let mut frame = must_ok(df! { "text" => [Some("a,b"),None,Some("é,😊")],"value" => [Some("x"),Some("y"),None] },"append inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),3,&DataType::Null).into()),"NULL append source");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,2)),"chunked append input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["ARRAY_APPEND","ARRAY_PREPEND"] {
            let prepend = function == "ARRAY_PREPEND";
            let call = |list: &str, element: &str| if prepend {
                format!("{function}({element},{list})")
            } else {
                format!("{function}({list},{element})")
            };
            let output = execute(&format!("SELECT {} AS null_literal, {} AS null_column, {} AS dynamic, {} AS broadcast, {} AS empty, {} AS numeric FROM input", call("NULL", "value"), call("untyped", "value"), call("SPLIT(text, ',')", "value"), call("ARRAY['a',NULL]", "value"), call("LIST_DROP_NULLS(ARRAY[CAST(NULL AS VARCHAR)])", "value"), call("ARRAY[CAST(1 AS BIGINT),2]", "NULL")),&inputs);
            assert_eq!(output.height(),rows);
            for name in ["null_literal","null_column","dynamic","broadcast","empty"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::String)),"{function}: {name}"); }
            assert_eq!(named_column(&output,"numeric").dtype(),&DataType::List(Box::new(DataType::Int64)));
            for name in ["null_literal","null_column"] {
                for row in 0..rows {
                    let index = start + row;
                    let value = [Some("x"),Some("y"),None][index];
                    let values = must_some(must_ok(named_column(&output,name).list(),name).get_as_series(row), name);
                    assert_eq!(must_ok(values.str(),"null source values").iter().collect::<Vec<_>>(),vec![value],"{function}: {name}: {row}");
                }
            }
            for row in 0..rows {
                let index = start+row;
                let list = |name| must_ok(named_column(&output,name).list(),name).get_as_series(row);
                let value = [Some("x"),Some("y"),None][index];
                let mut expected = [Some(vec![Some("a"),Some("b")]),Some(vec![]),Some(vec![Some("é"),Some("😊")])][index].clone();
                if let Some(values) = &mut expected { if prepend { values.insert(0,value); } else { values.push(value); } }
                let expected = expected.map(|values| values.into_iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>());
                assert_eq!(list("dynamic").map(|values| must_ok(values.str(),"appended strings").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>()),expected);
                let values = must_some(list("broadcast"),"broadcast appended list");
                assert_eq!(must_ok(values.str(),"broadcast values").iter().collect::<Vec<_>>(),if prepend { vec![value,Some("a"),None] } else { vec![Some("a"),None,value] });
                let values = must_some(list("empty"),"empty appended list");
                assert_eq!(must_ok(values.str(),"singleton appended value").iter().collect::<Vec<_>>(),vec![value]);
                let values = must_some(list("numeric"),"numeric appended list");
                assert_eq!(must_ok(values.i64(),"NULL appended value").iter().collect::<Vec<_>>(),if prepend { vec![None,Some(1),Some(2)] } else { vec![Some(1),Some(2),None] });
            }
            for source in ["text","TRUE","1","DATE '2026-11-06'","missing"] {
                let invalid = if prepend { format!("{function}(value,{source})") } else { format!("{function}({source},value)") };
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {invalid} FROM input"),&inputs).is_err(),"{function}: {source}");
            }
        }
    }
}

#[test]
fn array_concat_requires_lists_and_preserves_null_empty_and_order_semantics() {
    let mut frame = must_ok(df! { "text" => [Some("a,b"),None,Some("é,😊")] },"concat inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),3,&DataType::Null).into()),"NULL concat source");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,2)),"chunked concat input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        let output = execute("SELECT ARRAY_CONCAT(NULL,SPLIT(text, ',')) AS null_first, ARRAY_CONCAT(SPLIT(text, ','),NULL) AS null_last, ARRAY_CONCAT(ARRAY['x'],untyped,SPLIT(text, ',')) AS null_middle, ARRAY_CONCAT(NULL,NULL) AS both_null, ARRAY_CONCAT(ARRAY['x',NULL],SPLIT(text, ','),ARRAY['z','x']) AS dynamic, ARRAY_CONCAT(ARRAY[1,NULL],ARRAY[2.5,1.0],ARRAY[3]) AS numbers, ARRAY_CONCAT(ARRAY[TRUE,NULL],ARRAY[FALSE,TRUE]) AS flags, ARRAY_CONCAT(ARRAY[NULL],ARRAY[NULL,NULL]) AS null_elements FROM input",&inputs);
        assert_eq!(output.height(),rows);
        for name in ["null_first","null_last","null_middle","dynamic"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::String))); }
        assert_eq!(named_column(&output,"both_null").null_count(),rows);
        for (name,dtype) in [("both_null",DataType::Null),("numbers",DataType::Float64),("flags",DataType::Boolean),("null_elements",DataType::Null)] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(dtype))); }
        let expected_first = [Some(vec![Some("a"),Some("b")]),None,Some(vec![Some("é"),Some("😊")])];
        let expected_middle = [Some(vec![Some("x"),Some("a"),Some("b")]),Some(vec![Some("x")]),Some(vec![Some("x"),Some("é"),Some("😊")])];
        for (name,expected) in [("null_first",&expected_first),("null_last",&expected_first),("null_middle",&expected_middle)] {
            for row in 0..rows {
                let values = must_ok(named_column(&output,name).list(),name).get_as_series(row);
                let actual = values.map(|values| must_ok(values.str(),"concatenated strings").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>());
                let expected = expected[start+row].as_ref().map(|values| values.iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>());
                assert_eq!(actual,expected,"{name} row {row}");
            }
        }
        let expected = [Some(vec![Some("x"),None,Some("a"),Some("b"),Some("z"),Some("x")]),Some(vec![Some("x"),None,Some("z"),Some("x")]),Some(vec![Some("x"),None,Some("é"),Some("😊"),Some("z"),Some("x")])];
        for row in 0..rows {
            let dynamic = must_ok(named_column(&output,"dynamic").list(),"dynamic concat").get_as_series(row);
            let actual = dynamic.map(|values| must_ok(values.str(),"concatenated strings").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>());
            assert_eq!(actual,expected[start+row].as_ref().map(|values| values.iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>()));
            let list = |name| must_some(must_ok(named_column(&output,name).list(),name).get_as_series(row),"typed concat row");
            assert_eq!(must_ok(list("numbers").f64(),"promoted values").iter().collect::<Vec<_>>(),[Some(1.0),None,Some(2.5),Some(1.0),Some(3.0)]);
            assert_eq!(must_ok(list("flags").bool(),"Boolean values").iter().collect::<Vec<_>>(),[Some(true),None,Some(false),Some(true)]);
            assert_eq!(list("null_elements").len(),3);
            assert_eq!(list("null_elements").null_count(),3);
        }
        let empty = execute("SELECT ARRAY_JOIN(ARRAY_CONCAT(LIST_DROP_NULLS(ARRAY[CAST(NULL AS VARCHAR)]),SPLIT(text, ','),LIST_DROP_NULLS(ARRAY[CAST(NULL AS VARCHAR)])), ':') AS values FROM input",&inputs);
        assert_eq!(must_ok(named_column(&empty,"values").str(),"empty concat identity").iter().collect::<Vec<_>>(),[Some("a:b"),Some(""),Some("é:😊")][start..start+rows]);
        for arguments in ["1,ARRAY[2]","ARRAY[1],1","ARRAY[1],ARRAY[2],TRUE","'text',NULL","NULL,'text'","missing,ARRAY[1]","ARRAY[1],missing"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT ARRAY_CONCAT({arguments}) FROM input"),&inputs).is_err(),"{arguments}");
        }
    }
}

#[test]
fn list_join_replacement_columns_broadcast_per_row_with_null_and_empty_lists() {
    let mut frame = must_ok(df! { "replacement" => [Some("é"),Some("😊"),None,Some("x")], "separator" => [Some("-"),Some(":"),Some("/"),None], "text" => [Some("a,b"),None,Some("c,d"),Some("e,f")], "number" => [1_i64,2,3,4] },"join replacement inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),4,&DataType::Null).into()),"NULL replacement input");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,2)),"chunked join replacement inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["LIST_JOIN","ARRAY_JOIN"] {
            let output = execute(&format!("SELECT {function}(ARRAY['a',NULL,'b'],separator,replacement) AS broadcast, {function}(ARRAY[number,NULL],':',replacement) AS dynamic, {function}(SPLIT(text, ','),separator,replacement) AS plain, {function}(ARRAY['a',NULL,'b'],separator,number) AS numeric, {function}(NULL,separator,replacement) AS null_list, {function}(untyped,separator,replacement) AS null_column, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS VARCHAR)]),separator,replacement) AS empty, {function}(ARRAY[NULL,NULL],separator,replacement) AS only_null, {function}(ARRAY['a',NULL,'b'],separator,untyped) AS null_replacement FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for (name,expected) in [
                ("broadcast",[Some("a-é-b"),Some("a:😊:b"),Some("a/b"),None]),
                ("dynamic",[Some("1:é"),Some("2:😊"),Some("3"),Some("4:x")]),
                ("plain",[Some("a-b"),None,Some("c/d"),None]),
                ("numeric",[Some("a-1-b"),Some("a:2:b"),Some("a/3/b"),None]),
                ("empty",[Some(""),Some(""),Some(""),None]),
                ("only_null",[Some("é-é"),Some("😊:😊"),Some(""),None]),
                ("null_replacement",[Some("a-b"),Some("a:b"),Some("a/b"),None]),
                ("null_list",[None,None,None,None]),
                ("null_column",[None,None,None,None]),
            ] {
                assert_eq!(named_column(&output,name).dtype(),&DataType::String,"{function}: {name}");
                assert_eq!(column_optional_string_values(&output,name),expected[start..start+rows],"{function}: {name}");
            }
            for replacement in ["missing","ARRAY[1,2]"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}(ARRAY['a',NULL],separator,{replacement}) FROM input"),&inputs).is_err(),"{function}: {replacement}");
            }
        }
    }
}

#[test]
fn list_occurrence_counts_pair_column_needles_with_lists_and_broadcast_scalars() {
    let mut frame = must_ok(df! { "text" => [Some("a,a,b"),Some("😊,é,😊"),None,Some("")], "needle" => [Some("a"),Some("😊"),None,Some("")], "number" => [Some(1_i64),Some(2),None,Some(9)], "flag" => [Some(true),Some(false),None,Some(true)] },"row-wise count inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),4,&DataType::Null).into()),"NULL count input");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,2)),"chunked count input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["LIST_COUNT","ARRAY_COUNT"] {
            let output = execute(&format!("SELECT {function}(SPLIT(text, ','),needle) AS dynamic, {function}(ARRAY[1,NULL,1,2,NULL],number) AS broadcast, {function}(ARRAY[TRUE,NULL,FALSE,TRUE],flag) AS booleans, {function}(ARRAY[1,NULL,1],CAST(number AS DOUBLE)) AS promoted, {function}(NULL,number) AS null_literal, {function}(untyped,needle) AS null_column, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)]),number) AS empty, {function}(ARRAY[NULL,NULL],number) AS all_null FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for (name,expected) in [
                ("dynamic",[Some(2_u64),Some(2),None,Some(1)]),
                ("broadcast",[Some(2),Some(1),Some(2),Some(0)]),
                ("booleans",[Some(2),Some(1),Some(1),Some(2)]),
                ("promoted",[Some(2),Some(0),Some(1),Some(0)]),
                ("null_literal",[None,None,None,None]),("null_column",[None,None,None,None]),
                ("empty",[Some(0),Some(0),Some(0),Some(0)]),
                ("all_null",[Some(0),Some(0),Some(2),Some(0)]),
            ] {
                assert_eq!(named_column(&output,name).dtype(),&polars::prelude::IDX_DTYPE,"{function}: {name}");
                let counts = must_ok(named_column(&output,name).cast(&DataType::UInt64),"count view");
                assert_eq!(must_ok(counts.u64(),"row counts").iter().collect::<Vec<_>>(),expected[start..start+rows],"{function}: {name}");
            }
        }
    }
}

#[test]
fn list_difference_aliases_pair_integer_lags_with_rows_and_preserve_native_types() {
    let frame = must_ok(df! { "lag" => [Some(1_i64),Some(-1),Some(0),None,Some(i64::MIN),Some(i64::MAX)] },"row-wise difference inputs");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,4)),"chunked difference inputs");
    let expected = [Some(vec![None,Some(3_i64),None,None]),Some(vec![Some(-3),None,None,None]),Some(vec![Some(0),Some(0),None,Some(0)]),None,Some(vec![None;4]),Some(vec![None;4])];
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,3),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["LIST_DIFF","ARRAY_DIFF"] {
            let output = execute(&format!("SELECT {function}(ARRAY[CAST(1 AS BIGINT),4,NULL,10],lag) AS dynamic, {function}(NULL,lag) AS null_list, {function}(ARRAY[CAST(1 AS BIGINT),4],NULL) AS null_lag, {function}(LIST_DROP_NULLS(ARRAY[CAST(NULL AS BIGINT)]),lag) AS empty, {function}(ARRAY[CAST(1 AS BIGINT),4,NULL,10],lag + 0) AS computed FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for name in ["dynamic","computed","empty","null_lag"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::Int64))); }
            for row in 0..rows {
                for name in ["dynamic","computed"] {
                    let list = must_ok(named_column(&output,name).list(),name).get_as_series(row);
                    assert_eq!(list.map(|values| must_ok(values.i64(),"difference values").iter().collect::<Vec<_>>()),expected[start+row],"{function}: {name}");
                }
                let empty = must_ok(named_column(&output,"empty").list(),"empty differences").get_as_series(row);
                if start+row == 3 { assert!(empty.is_none()); } else { assert!(must_some(empty,"empty list").is_empty()); }
            }
            for name in ["null_list","null_lag"] { assert_eq!(named_column(&output,name).null_count(),rows); }
            for lag in ["1 + 0","2 * 1","3 - 2","3 - (1 + 1)","CAST(2 / 1 AS BIGINT)"] {
                let scalar = execute(&format!("SELECT {function}(ARRAY[CAST(1 AS BIGINT),4,10],{lag}) AS value FROM input"),&inputs);
                for row in 0..rows {
                    let values = must_some(must_ok(named_column(&scalar,"value").list(),"computed differences").get_as_series(row),"computed row");
                    assert_eq!(must_ok(values.i64(),"computed values").iter().collect::<Vec<_>>(),if lag == "2 * 1" || lag == "CAST(2 / 1 AS BIGINT)" { vec![None,None,Some(9)] } else { vec![None,Some(3),Some(6)] });
                }
            }
        }
    }
}

#[test]
fn repeat_aliases_broadcast_nullable_integer_count_expressions_per_row() {
    let mut frame = must_ok(df! { "text" => [Some("é😊"),Some("ab"),Some(""),None,Some("x")], "count" => [Some(2_i64),Some(0),Some(3),Some(2),None] },"row-wise repeat input");
    must_ok(frame.with_column(Series::full_null("untyped".into(),5,&DataType::Null).into()),"NULL repeat argument");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,3)),"chunked repeat inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,3),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["REPEAT","REPLICATE"] {
            let output = execute(&format!("SELECT {function}(text,count) AS dynamic, {function}('😊',count) AS broadcast, {function}(text,count + 0) AS computed, {function}(text,(2)) AS scalar_count, {function}(text,NULL) AS null_count, {function}(text,untyped) AS null_column, {function}(NULL,count) AS null_source FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for (name,expected) in [
                ("dynamic",[Some("é😊é😊"),Some(""),Some(""),None,None]),
                ("computed",[Some("é😊é😊"),Some(""),Some(""),None,None]),
                ("broadcast",[Some("😊😊"),Some(""),Some("😊😊😊"),Some("😊😊"),None]),
                ("scalar_count",[Some("é😊é😊"),Some("abab"),Some(""),None,Some("xx")]),
                ("null_count",[None,None,None,None,None]),("null_column",[None,None,None,None,None]),("null_source",[None,None,None,None,None]),
            ] {
                assert_eq!(named_column(&output,name).dtype(),&DataType::String,"{function}: {name}");
                assert_eq!(column_optional_string_values(&output,name),expected[start..start+rows],"{function}: {name}");
            }
            for arguments in ["1,count","text,TRUE","text,1.5","text,'2'","text,ARRAY[1]","missing,count","text,missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"),&inputs).is_err(),"{function}: {arguments}");
            }
        }
    }
}

#[test]
fn repeat_aliases_repeat_negative_column_counts_zero_times() {
    for function in ["REPEAT","REPLICATE"] {
        let inputs = single_table("input",must_ok(df! { "count" => [-1_i64] },"negative repeat count"));
        for (source,expected) in [("'x'",vec![Some("")]),("NULL",vec![None]),("''",vec![Some("")])] {
            let output = execute(&format!("SELECT {function}({source},count) AS value FROM input"),&inputs);
            assert_eq!(column_optional_string_values(&output,"value"),expected,"{function}: {source}");
        }
        let inputs = single_table("input",must_ok(df! { "count" => [u64::MAX] },"unrepresentable repeat count"));
        assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}('',count) FROM input"),&inputs).is_err());
        let inputs = single_table("input",must_ok(df! { "count" => [i64::MAX] },"capacity repeat count"));
        assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}('😊',count) FROM input"),&inputs).is_err());
        let output = execute(&format!("SELECT {function}('',count) AS value FROM input"),&inputs);
        assert_eq!(column_optional_string_values(&output,"value"),[Some("")]);
    }
}

#[test]
fn split_preserves_nullable_operands_literal_delimiters_and_broadcasting() {
    let mut frame = must_ok(df! { "text" => [Some("é😊z"),Some("a..b.."),Some(""),None,Some("x,y")], "delimiter" => [Some("😊"),Some(".."),Some(","),Some(","),None] },"split inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),5,&DataType::Null).into()),"NULL split operand");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,3)),"chunked split inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,3),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        let output = execute("SELECT SPLIT(text,delimiter) AS dynamic, SPLIT('a..b..',delimiter) AS broadcast, SPLIT(NULL,delimiter) AS null_source, SPLIT(untyped,',') AS null_column, SPLIT(text,NULL) AS null_delimiter, SPLIT(text,untyped) AS null_delimiter_column, SPLIT(NULL,NULL) AS both_null, SPLIT('é😊','') AS characters FROM input",&inputs);
        assert_eq!(output.height(),rows);
        for name in ["dynamic","broadcast","null_source","null_column","null_delimiter","null_delimiter_column","both_null","characters"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::String)),"{name}"); }
        for name in ["null_source","null_column","both_null"] { assert_eq!(named_column(&output,name).null_count(),rows,"{name}"); }
        let expected = [Some(vec!["é","z"]),Some(vec!["a","b",""]),Some(vec![""]),None,Some(vec!["x,y"])];
        let broadcast = [Some(vec!["a..b.."]),Some(vec!["a","b",""]),Some(vec!["a..b.."]),Some(vec!["a..b.."]),Some(vec!["a..b.."])];
        let null_delimiter = [Some(vec!["é😊z"]),Some(vec!["a..b.."]),Some(vec![""]),None,Some(vec!["x,y"])];
        for row in 0..rows {
            for (name,expected) in [("dynamic",&expected[start+row]),("broadcast",&broadcast[start+row]),("null_delimiter",&null_delimiter[start+row]),("null_delimiter_column",&null_delimiter[start+row])] {
                let actual = must_ok(named_column(&output,name).list(),name).get_as_series(row).map(|values| must_ok(values.str(),"split values").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>());
                assert_eq!(actual,expected.as_ref().map(|values| values.iter().map(|value| Some((*value).to_owned())).collect::<Vec<_>>()));
            }
            let characters = must_some(must_ok(named_column(&output,"characters").list(),"character splits").get_as_series(row),"character row");
            assert_eq!(must_ok(characters.str(),"Unicode characters").iter().collect::<Vec<_>>(),[Some("é"),Some("😊")]);
        }
        for arguments in ["1,NULL","NULL,1","TRUE,','","text,TRUE","missing,NULL","NULL,missing"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT SPLIT({arguments}) FROM input"),&inputs).is_err(),"{arguments}");
        }
    }
}

#[test]
fn split_empty_delimiter_columns_match_scalar_unicode_character_splitting() {
    let frame = must_ok(df! { "delimiter" => [Some(""),Some("😊"),None] },"character split delimiters");
    let inputs = single_table("input",frame);
    let output = execute("SELECT SPLIT('é😊',delimiter) AS characters, SPLIT('',delimiter) AS empty FROM input",&inputs);
    for (name,expected) in [
        ("characters",[Some(vec!["é","😊"]),Some(vec!["é",""]),Some(vec!["é😊"])]),
        ("empty",[Some(vec![""]),Some(vec![""]),Some(vec![""])]),
    ] {
        let lists = must_ok(named_column(&output,name).list(),name);
        for (row,expected) in expected.iter().enumerate() {
            assert_eq!(lists.get_as_series(row).map(|values| must_ok(values.str(),"split characters").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>()),expected.as_ref().map(|values| values.iter().map(|value| Some((*value).to_owned())).collect::<Vec<_>>()));
        }
    }
}

#[test]
fn regex_split_aliases_preserve_null_lists_patterns_and_scalar_broadcasting() {
    let mut frame = must_ok(df! { "text" => [Some("é  😊"),Some("a,b;"),Some(""),None,Some("x y")], "pattern" => [Some("\\s+"),Some("[,;]"),Some("[0-9]+"),Some("\\s+"),None] },"regex split inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),5,&DataType::Null).into()),"NULL regex split operand");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,3)),"chunked regex split inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,3),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["REGEX_SPLIT","REGEXP_SPLIT"] {
            let output = execute(&format!("SELECT {function}(text,pattern) AS dynamic, {function}('a,b;',pattern) AS broadcast, {function}(NULL,pattern) AS null_source, {function}(untyped,pattern) AS null_column, {function}(text,NULL) AS null_pattern, {function}(text,untyped) AS null_pattern_column, {function}(NULL,NULL) AS both_null, {function}('é😊','') AS characters FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for name in ["dynamic","broadcast","null_source","null_column","null_pattern","null_pattern_column","both_null","characters"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::String)),"{function}: {name}"); }
            for name in ["null_source","null_column","both_null"] { assert_eq!(named_column(&output,name).null_count(),rows,"{function}: {name}"); }
            let dynamic = [Some(vec!["é","😊"]),Some(vec!["a","b",""]),Some(vec![""]),None,Some(vec!["x y"])];
            let broadcast = [Some(vec!["a,b;"]),Some(vec!["a","b",""]),Some(vec!["a,b;"]),Some(vec!["a,b;"]),Some(vec!["a,b;"])];
            let null_pattern = [Some(vec!["é  😊"]),Some(vec!["a,b;"]),Some(vec![""]),None,Some(vec!["x y"])];
            for row in 0..rows {
                for (name,expected) in [("dynamic",&dynamic[start+row]),("broadcast",&broadcast[start+row]),("null_pattern",&null_pattern[start+row]),("null_pattern_column",&null_pattern[start+row])] {
                    let actual = must_ok(named_column(&output,name).list(),name).get_as_series(row).map(|values| must_ok(values.str(),"regex split strings").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>());
                    assert_eq!(actual,expected.as_ref().map(|values| values.iter().map(|value| Some((*value).to_owned())).collect::<Vec<_>>()),"{function}: {name}");
                }
                let characters = must_some(must_ok(named_column(&output,"characters").list(),"regex characters").get_as_series(row),"character row");
                assert_eq!(must_ok(characters.str(),"Unicode regex split").iter().collect::<Vec<_>>(),[Some("é"),Some("😊")]);
            }
            for arguments in ["1,NULL","NULL,1","TRUE,pattern","text,TRUE","missing,NULL","NULL,missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"),&inputs).is_err(),"{function}: {arguments}");
            }
        }
    }
    let inputs = single_table("input",frame);
    for function in ["REGEX_SPLIT","REGEXP_SPLIT"] {
        assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}('text','[') FROM input"),&inputs).is_err());
    }
}

#[test]
fn regex_extract_all_aliases_preserve_null_lists_empty_matches_and_row_patterns() {
    let mut frame = must_ok(df! { "text" => [Some("a1b22"),Some("é😊é"),Some("none"),Some(""),None,Some("x9")], "pattern" => [Some("[0-9]+"),Some("é|😊"),Some("[0-9]+"),Some("[0-9]+"),Some("."),None] },"regex extraction inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),6,&DataType::Null).into()),"NULL regex extraction operand");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,4)),"chunked extraction inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,3),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["REGEX_EXTRACT_ALL","REGEXP_EXTRACT_ALL"] {
            let output = execute(&format!("SELECT {function}(text,pattern) AS dynamic, {function}('a1é😊22',pattern) AS broadcast, {function}(text,'([0-9]+)') AS scalar_pattern, {function}(NULL,pattern) AS null_source, {function}(untyped,pattern) AS null_column, {function}(text,NULL) AS null_pattern, {function}(text,untyped) AS null_pattern_column, {function}(NULL,NULL) AS both_null, {function}('é😊','') AS empty_pattern FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for name in ["dynamic","broadcast","scalar_pattern","null_source","null_column","null_pattern","null_pattern_column","both_null","empty_pattern"] { assert_eq!(named_column(&output,name).dtype(),&DataType::List(Box::new(DataType::String)),"{function}: {name}"); }
            for name in ["null_source","null_column","null_pattern","null_pattern_column","both_null"] { assert_eq!(named_column(&output,name).null_count(),rows,"{function}: {name}"); }
            let dynamic = [Some(vec!["1","22"]),Some(vec!["é","😊","é"]),Some(vec![]),Some(vec![]),None,None];
            let broadcast = [Some(vec!["1","22"]),Some(vec!["é","😊"]),Some(vec!["1","22"]),Some(vec!["1","22"]),Some(vec!["a","1","é","😊","2","2"]),None];
            let scalar = [Some(vec!["1","22"]),Some(vec![]),Some(vec![]),Some(vec![]),None,Some(vec!["9"])];
            for row in 0..rows {
                for (name,expected) in [("dynamic",&dynamic[start+row]),("broadcast",&broadcast[start+row]),("scalar_pattern",&scalar[start+row])] {
                    let actual = must_ok(named_column(&output,name).list(),name).get_as_series(row).map(|values| must_ok(values.str(),"regex matches").iter().map(|value| value.map(str::to_owned)).collect::<Vec<_>>());
                    assert_eq!(actual,expected.as_ref().map(|values| values.iter().map(|value| Some((*value).to_owned())).collect::<Vec<_>>()),"{function}: {name}");
                }
                let empty_pattern = must_some(must_ok(named_column(&output,"empty_pattern").list(),"zero-width matches").get_as_series(row),"zero-width match row");
                assert_eq!(must_ok(empty_pattern.str(),"match boundaries").iter().collect::<Vec<_>>(),[Some(""),Some(""),Some("")]);
            }
            for arguments in ["1,NULL","NULL,1","TRUE,pattern","text,TRUE","missing,NULL","NULL,missing"] {
                assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}({arguments}) FROM input"),&inputs).is_err(),"{function}: {arguments}");
            }
        }
    }
    for function in ["REGEX_EXTRACT_ALL","REGEXP_EXTRACT_ALL"] {
        let inputs = single_table("input",must_ok(df! { "pattern" => ["[","[0-9]+"] },"invalid extraction pattern"));
        for pattern in ["'['","pattern"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}('a1',{pattern}) FROM input"),&inputs).is_err());
        }
    }
}

#[test]
fn regex_count_aliases_broadcast_scalar_text_without_losing_nulls_or_boundaries() {
    let mut frame = must_ok(df! { "pattern" => [Some("[0-9]+"),Some("é|😊"),Some(""),Some("z+"),None,Some("[0-9]+")], "text" => [Some("a1b22"),Some("é😊é"),Some(""),Some("zz"),Some("abc"),None] },"broadcast regex count inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),6,&DataType::Null).into()),"NULL regex count operand");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,4)),"chunked regex count input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,3),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["REGEX_COUNT","REGEXP_COUNT"] {
            let output = execute(&format!("SELECT {function}('a1é😊22',pattern) AS broadcast, {function}(text,pattern) AS dynamic, {function}('',pattern) AS empty, {function}(NULL,pattern) AS null_source, {function}(untyped,pattern) AS null_column, {function}(text,NULL) AS null_pattern FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for (name,expected) in [
                ("broadcast",[Some(2_i64),Some(2),Some(7),Some(0),None,Some(2)]),
                ("dynamic",[Some(2),Some(3),Some(1),Some(1),None,None]),
                ("empty",[Some(0),Some(0),Some(1),Some(0),None,Some(0)]),
                ("null_source",[None,None,None,None,None,None]),("null_column",[None,None,None,None,None,None]),("null_pattern",[None,None,None,None,None,None]),
            ] {
                assert_eq!(named_column(&output,name).dtype(),&DataType::Int64,"{function}: {name}");
                assert_eq!(must_ok(named_column(&output,name).i64(),"regex count values").iter().collect::<Vec<_>>(),expected[start..start+rows],"{function}: {name}");
            }
        }
    }
    for function in ["REGEX_COUNT","REGEXP_COUNT"] {
        let inputs = single_table("input",must_ok(df! { "pattern" => ["[","[0-9]+"] },"invalid count pattern"));
        assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}('text',pattern) FROM input"),&inputs).is_err());
    }
}

#[test]
fn substring_index_broadcasts_nullable_integer_counts_and_preserves_delimiter_boundaries() {
    let mut frame = must_ok(df! { "text" => [Some("é::😊::z"),Some("a::b::"),Some("x"),Some("a::b"),None,Some("z"),Some("a::b::c")], "count" => [Some(2_i64),Some(-1),Some(0),None,Some(i64::MIN),Some(i64::MAX),Some(-2)] },"row-wise substring input");
    must_ok(frame.with_column(Series::full_null("untyped".into(),7,&DataType::Null).into()),"NULL substring count input");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,5)),"chunked substring inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,3),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        let output = execute("SELECT SUBSTRING_INDEX(text,'::',count) AS dynamic, SUBSTRING_INDEX('a::b::c','::',count) AS broadcast, SUBSTRING_INDEX(text,'::',count + 0) AS computed, SUBSTRING_INDEX(text,'',count) AS empty_delimiter, SUBSTRING_INDEX(text,'::',NULL) AS null_count, SUBSTRING_INDEX(text,'::',untyped) AS null_column, SUBSTRING_INDEX(NULL,'::',count) AS null_source, SUBSTRING_INDEX('aaa','aa',count) AS overlap FROM input",&inputs);
        assert_eq!(output.height(),rows);
        for (name,expected) in [
            ("dynamic",[Some("é::😊"),Some(""),Some(""),None,None,Some("z"),Some("b::c")]),
            ("computed",[Some("é::😊"),Some(""),Some(""),None,None,Some("z"),Some("b::c")]),
            ("broadcast",[Some("a::b"),Some("c"),Some(""),None,Some("a::b::c"),Some("a::b::c"),Some("b::c")]),
            ("overlap",[Some("aaa"),Some("a"),Some(""),None,Some("aaa"),Some("aaa"),Some("aaa")]),
            ("empty_delimiter",[Some(""),Some(""),Some(""),None,None,Some(""),Some("")]),
            ("null_count",[None,None,None,None,None,None,None]),("null_column",[None,None,None,None,None,None,None]),("null_source",[None,None,None,None,None,None,None]),
        ] {
            assert_eq!(named_column(&output,name).dtype(),&DataType::String,"{name}");
            assert_eq!(column_optional_string_values(&output,name),expected[start..start+rows],"{name}");
        }
        for count in ["TRUE","1.5","'2'","ARRAY[1]","missing"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT SUBSTRING_INDEX(NULL,'',{count}) FROM input"),&inputs).is_err(),"{count}");
        }
    }
    let inputs = single_table("input",must_ok(df! { "count" => [u64::MAX] },"out-of-range substring count"));
    assert!(seaglass_sql::engine::statement_translator::execute("SELECT SUBSTRING_INDEX(NULL,'',count) FROM input",&inputs).is_err());
}

#[test]
fn sql_string_repetition_returns_errors_for_failed_reservations_and_capacity_overflow() {
    let inputs = single_table("input",must_ok(df! { "count" => [4_294_967_296_i64] },"allocation error input"));
    for expression in ["SPACE(9223372036854775807)","REPEAT('x',9223372036854775807)","REPLICATE('é',4611686018427387903)","REPEAT('ab',9223372036854775807)","SPACE(4294967296)","SPACE(count)","REPEAT('x',count)","REPEAT('é',count/2)","REPLICATE('🙂',count/4)"] {
        assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {expression} FROM input"),&inputs).is_err(),"{expression}");
    }
    let output = execute("SELECT SPACE(3) AS spaces, REPEAT('é😊',3) AS repeated FROM input",&inputs);
    assert_eq!(column_optional_string_values(&output,"spaces"),[Some("   ")]);
    assert_eq!(column_optional_string_values(&output,"repeated"),[Some("é😊é😊é😊")]);
}

#[test]
fn sql_string_repetition_preserves_utf8_at_doubling_and_remainder_boundaries() {
    let counts = [0_i64,1,3,8,9];
    let texts = ["abc","é","😊x","é😊","\0"];
    let inputs = single_table("input",must_ok(df! { "count" => counts,"text" => texts },"repetition copy boundaries"));
    let output = execute("SELECT REPEAT(text,count) AS repeated, REPLICATE('é😊',count) AS broadcast, SPACE(count) AS spaces FROM input",&inputs);
    for (row,(text,count)) in texts.iter().zip(counts).enumerate() {
        let count = must_ok(usize::try_from(count),"test repetition count");
        for (name,expected) in [("repeated",text.repeat(count)),("broadcast","é😊".repeat(count)),("spaces"," ".repeat(count))] {
            assert_eq!(must_ok(named_column(&output,name).str(),name).get(row),Some(expected.as_str()),"{name}: {count}");
        }
    }
}

#[test]
fn regex_column_patterns_honor_native_compile_budget() {
    const CHILD: &str = "SEAGLASS_REGEX_BUDGET_TEST_CHILD";
    let mode = std::env::var(CHILD).ok();
    if mode.is_none() {
        for (mode,limit) in [("limited","1"),("allowed","1048576")] {
            let output = must_ok(std::process::Command::new(must_ok(std::env::current_exe(),"regex budget test executable"))
                .args(["--exact","regex_column_patterns_honor_native_compile_budget","--nocapture"])
                .env(CHILD,mode).env("POLARS_REGEX_SIZE_LIMIT",limit).output(),"isolated regex budget test");
            assert!(output.status.success(),"{mode}: {}\n{}",String::from_utf8_lossy(&output.stdout),String::from_utf8_lossy(&output.stderr));
        }
        return;
    }
    let inputs = single_table("input",must_ok(df! { "text" => ["abcdefghij","klmnopqrst"],"pattern" => ["[a-z]{10}","[a-z]{10}"] },"regex compile budget inputs"));
    for function in ["REGEX_COUNT","REGEXP_COUNT","REGEX_EXTRACT_ALL","REGEXP_EXTRACT_ALL","REGEX_REPLACE","REGEXP_REPLACE"] {
        for pattern in ["'[a-z]{10}'","pattern"] {
            let replacement = if function.ends_with("REPLACE") { ",'X'" } else { "" };
            let result = seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}(text,{pattern}{replacement}) AS value FROM input"),&inputs);
            if mode.as_deref() == Some("limited") { assert!(result.is_err(),"{function}: {pattern}"); }
            else {
                let output = must_ok(result,"regex within compile budget");
                if function.ends_with("COUNT") {
                    assert_eq!(column_i64_values(&output,"value"),[1,1]);
                } else if function.ends_with("REPLACE") {
                    assert_eq!(column_optional_string_values(&output,"value"),[Some("X"),Some("X")]);
                } else {
                    let lists = must_ok(named_column(&output,"value").list(),"budgeted regex matches");
                    for (row,text) in ["abcdefghij","klmnopqrst"].iter().enumerate() {
                        let values = must_some(lists.get_as_series(row),"budgeted match row");
                        assert_eq!(must_ok(values.str(),"budgeted string matches").iter().collect::<Vec<_>>(),[Some(*text)]);
                    }
                }
            }
        }
    }
}

#[test]
fn initcap_preserves_separators_and_capitalizes_alphanumeric_words() {
    let text = [Some("HELLO-WORLD"),Some("hello\tWORLD\nNEXT\rLINE"),Some("(ÉCOLE) déjà_VU"),Some("o'NEILL/MC.DONALD"),Some("123ABC 42HELLO abc123DEF"),Some("  hello  WORLD  "),Some("\u{a0}ÉCOLE\u{2003}DÉJÀ"),Some("ßETA-İSTANBUL"),Some("é😊WORLD\0NEXT"),Some("--\t\n"),Some(""),None];
    let expected = [Some("Hello-World"),Some("Hello\tWorld\nNext\rLine"),Some("(École) Déjà_Vu"),Some("O'Neill/Mc.Donald"),Some("123abc 42hello Abc123def"),Some("  Hello  World  "),Some("\u{a0}École\u{2003}Déjà"),Some("SSeta-İstanbul"),Some("É😊World\0Next"),Some("--\t\n"),Some(""),None];
    let frame = must_ok(df! { "text" => text },"INITCAP word boundaries");
    let mut chunked = frame.head(Some(3));
    must_ok(chunked.vstack_mut(&frame.slice(3,9)),"chunked title input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(2,5),2),(chunked,0)] {
        let rows = input.height();
        let output = execute("SELECT INITCAP(text) AS title, INITCAP('hello-WORLD') AS scalar FROM input",&single_table("input",input));
        assert_eq!(output.height(),rows);
        assert_eq!(named_column(&output,"title").dtype(),&DataType::String);
        assert_eq!(column_optional_string_values(&output,"title"),expected[start..start+rows]);
        assert_eq!(column_optional_string_values(&output,"scalar"),vec![Some("Hello-World");rows]);
    }
}

#[test]
fn initcap_preserves_whole_word_unicode_lowercase_context_and_initial_expansions() {
    let frame = must_ok(df! { "text" => [Some("ΟΣ"),Some("(ΟΣ)\tΑΣ"),Some("ΣΟΣ"),Some("İΣ"),Some("ßΣ"),Some("123Σ"),Some(""),None] },"contextual title casing input");
    let expected = [Some("Ος"),Some("(Ος)\tΑς"),Some("Σος"),Some("İς"),Some("SSς"),Some("123σ"),Some(""),None];
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,6)),"chunked contextual casing input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,4),1),(chunked,0)] {
        let rows = input.height();
        let output = execute("SELECT INITCAP(text) AS title FROM input",&single_table("input",input));
        assert_eq!(output.height(),rows);
        assert_eq!(named_column(&output,"title").dtype(),&DataType::String);
        assert_eq!(column_optional_string_values(&output,"title"),expected[start..start+rows]);
    }
}

#[test]
fn translate_broadcasts_nullable_character_mapping_columns_without_changing_mapping_rules() {
    let mut frame = must_ok(df! { "text" => [Some("é😊é"),Some("abca"),Some("aéaa"),Some("é😊z"),Some("same"),Some("abc"),None,Some("abc"),Some("zzz")], "source" => [Some("é😊"),Some("ab"),Some("aéaa"),Some("é😊"),Some(""),Some("abc"),Some("ab"),None,Some("ab")], "target" => [Some("xy"),Some("X"),Some("XØYZ"),Some("Ø"),Some("unused"),Some(""),Some("xy"),Some("xy"),None] },"row-wise character mapping inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),9,&DataType::Null).into()),"NULL character mapping");
    let mut chunked = frame.head(Some(3));
    must_ok(chunked.vstack_mut(&frame.slice(3,6)),"chunked character mappings");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(2,4),2),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        let output = execute("SELECT TRANSLATE(text,source,target) AS dynamic, TRANSLATE('aé😊za',source,target) AS broadcast, TRANSLATE(text,'aé','QÖ') AS scalar_mapping, TRANSLATE(text,source,'X') AS source_column, TRANSLATE(text,'aé😊',target) AS target_column, TRANSLATE(text,NULL,target) AS null_source_mapping, TRANSLATE(text,source,untyped) AS null_target_mapping FROM input",&inputs);
        assert_eq!(output.height(),rows);
        for (name,expected) in [
            ("dynamic",[Some("xyx"),Some("XcX"),Some("XØXX"),Some("Øz"),Some("same"),Some(""),None,None,None]),
            ("broadcast",[Some("axyza"),Some("Xé😊zX"),Some("XØ😊zX"),Some("aØza"),Some("aé😊za"),Some("é😊z"),Some("xé😊zx"),None,None]),
            ("scalar_mapping",[Some("Ö😊Ö"),Some("QbcQ"),Some("QÖQQ"),Some("Ö😊z"),Some("sQme"),Some("Qbc"),None,Some("Qbc"),Some("zzz")]),
            ("source_column",[Some("XX"),Some("XcX"),Some("XXX"),Some("Xz"),Some("same"),Some("X"),None,None,Some("zzz")]),
            ("target_column",[Some("yy"),Some("XbcX"),Some("XØXX"),Some("z"),Some("sume"),Some("bc"),None,Some("xbc"),None]),
            ("null_source_mapping",[None;9]),("null_target_mapping",[None;9]),
        ] {
            assert_eq!(named_column(&output,name).dtype(),&DataType::String,"{name}");
            assert_eq!(column_optional_string_values(&output,name),expected[start..start+rows],"{name}");
        }
        for arguments in ["1,source,target","NULL,1,target","text,source,TRUE","text,missing,NULL","text,NULL,missing"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT TRANSLATE({arguments}) FROM input"),&inputs).is_err(),"{arguments}");
        }
    }
}

#[test]
fn sql_padding_rejects_impossible_reservations_and_utf8_byte_overflow_without_aborting() {
    let inputs = single_table("input",must_ok(df! { "width" => [i64::MAX] },"padding allocation limit"));
    for function in ["LPAD","RPAD"] {
        for fill in ["'0'","'😊'"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}('x',width,{fill}) FROM input"),&inputs).is_err(),"{function}: {fill}");
        }
        for (text,width,fill) in [("''","4294967296","'x'"),("''","1073741824","'🙂'"),("'é'","4294967295","'x'")] {
            let query = format!("SELECT {function}({text},{width},{fill}) FROM input");
            assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
        }
        let output = execute(&format!("SELECT {function}(NULL,width,'😊') AS value FROM input"),&inputs);
        assert_eq!(column_optional_string_values(&output,"value"),[None]);
        let output = execute(&format!("SELECT {function}('é',3,'😊') AS value FROM input"),&inputs);
        assert_eq!(column_optional_string_values(&output,"value"),[Some(if function == "LPAD" { "😊😊é" } else { "é😊😊" })]);
    }
}

#[test]
fn sql_padding_preserves_unicode_truncation_and_buffer_reuse_across_row_widths() {
    let frame = must_ok(df! { "text" => [Some("é😊"),Some("abc"),Some("é😊z"),Some(""),None,Some("x"),Some("q")],"width" => [Some(5_i64),Some(1),Some(0),Some(2),Some(9),None,Some(4)] },"padding buffer transitions");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,5)),"chunked padding input");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,4),1),(chunked,0)] {
        let rows = input.height();
        let output = execute("SELECT LPAD(text,width,'😊') AS left_pad, RPAD(text,width,'😊') AS right_pad, LPAD('é',width,'0') AS broadcast FROM input",&single_table("input",input));
        assert_eq!(output.height(),rows);
        for (name,expected) in [
            ("left_pad",[Some("😊😊😊é😊"),Some("a"),Some(""),Some("😊😊"),None,None,Some("😊😊😊q")]),
            ("right_pad",[Some("é😊😊😊😊"),Some("a"),Some(""),Some("😊😊"),None,None,Some("q😊😊😊")]),
            ("broadcast",[Some("0000é"),Some("é"),Some(""),Some("0é"),Some("00000000é"),None,Some("000é")]),
        ] {
            assert_eq!(named_column(&output,name).dtype(),&DataType::String);
            assert_eq!(column_optional_string_values(&output,name),expected[start..start+rows],"{name}");
        }
    }
    let inputs = single_table("input",must_ok(df! { "width" => [-1_i64] },"negative padding width"));
    for function in ["LPAD","RPAD"] {
        let output = execute(&format!("SELECT {function}(NULL,width,'0') AS value FROM input"),&inputs);
        assert_eq!(column_optional_string_values(&output,"value"),[None]);
        let output = execute(&format!("SELECT {function}('abc',width,'0') AS value FROM input"),&inputs);
        assert_eq!(column_optional_string_values(&output,"value"),[Some("")]);
    }
}

#[test]
fn replace_rejects_nonstring_operands_in_every_role_even_with_null_peers() {
    let mut frame = must_ok(df! { "number" => [1_i64,2] },"replacement type input");
    must_ok(frame.with_column(Series::full_null("untyped".into(),2,&DataType::Null).into()),"NULL replacement peer");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for invalid in ["number","1.5","TRUE","DATE '2026-11-06'","TIMESTAMP '2026-11-06 01:02:03'","ARRAY['a']"] {
            for null in ["NULL","untyped"] {
                for arguments in [format!("{invalid},{null},'x'"),format!("{null},{invalid},'x'"),format!("'a',{null},{invalid}")] {
                    assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT REPLACE({arguments}) FROM input"),&inputs).is_err(),"{arguments}");
                }
            }
        }
        for arguments in ["missing,NULL,'x'","NULL,missing,'x'","'a',NULL,missing"] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT REPLACE({arguments}) FROM input"),&inputs).is_err(),"{arguments}");
        }
    }
}

#[test]
fn replace_preserves_typed_nulls_literal_matching_and_scalar_broadcasting() {
    let mut frame = must_ok(df! { "text" => [Some("éaé"),None,Some("")],"needle" => [Some("é"),Some(""),Some("x")],"replacement" => [Some("😊"),Some("x"),None] },"nullable replacement inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),3,&DataType::Null).into()),"NULL replacement operand");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,2)),"chunked replacement inputs");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,2),1),(chunked,0)] {
        let rows = input.height();
        let output = execute("SELECT REPLACE(text,needle,replacement) AS dynamic, REPLACE('a.a',needle,replacement) AS broadcast, REPLACE(untyped,needle,replacement) AS null_source, REPLACE(text,untyped,replacement) AS null_needle, REPLACE(text,needle,untyped) AS null_replacement FROM input",&single_table("input",input));
        assert_eq!(output.height(),rows);
        for (name,expected) in [("dynamic",[Some("😊a😊"),None,None]),("broadcast",[Some("a.a"),Some("a.a"),None]),("null_source",[None;3]),("null_needle",[None;3]),("null_replacement",[None;3])] {
            assert_eq!(named_column(&output,name).dtype(),&DataType::String,"{name}");
            assert_eq!(column_optional_string_values(&output,name),expected[start..start+rows],"{name}");
        }
    }
}

#[test]
fn regex_replacement_aliases_broadcast_nullable_patterns_and_preserve_capture_expansion() {
    let mut frame = must_ok(df! { "text" => [Some("a1b22"),Some("é😊é"),Some("ab12"),Some(""),None,Some("aaa")],"pattern" => [Some("[0-9]+"),Some("é"),Some("([a-z]+)([0-9]+)"),Some(""),Some("x"),None],"replacement" => [Some("X"),Some("😊"),Some("${2}-${1}"),Some("-"),Some("q"),Some("z")],"number" => [1_i64,2,3,4,5,6] },"row-wise regex replacement inputs");
    must_ok(frame.with_column(Series::full_null("untyped".into(),6,&DataType::Null).into()),"NULL regex replacement input");
    let mut chunked = frame.head(Some(2));
    must_ok(chunked.vstack_mut(&frame.slice(2,4)),"chunked regex replacements");
    for (input,start) in [(frame.clone(),0),(frame.head(Some(1)),0),(frame.head(Some(0)),0),(frame.slice(1,3),1),(chunked,0)] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["REGEX_REPLACE","REGEXP_REPLACE"] {
            let output = execute(&format!("SELECT {function}(text,pattern,replacement) AS dynamic, {function}('a1',pattern,replacement) AS broadcast, {function}('a1b2',number,TRUE) AS coerced, {function}(NULL,pattern,replacement) AS null_source, {function}(text,untyped,replacement) AS null_pattern, {function}(text,pattern,NULL) AS null_replacement, {function}(NULL,NULL,NULL) AS all_null FROM input"),&inputs);
            assert_eq!(output.height(),rows);
            for (name,expected) in [
                ("dynamic",[Some("aXbX"),Some("😊😊😊"),Some("12-ab"),Some("-"),None,None]),
                ("broadcast",[Some("aX"),Some("a1"),Some("1-a"),Some("-a-1-"),Some("a1"),None]),
                ("coerced",[Some("atrueb2"),Some("a1btrue"),Some("a1b2"),Some("a1b2"),Some("a1b2"),Some("a1b2")]),
                ("null_source",[None;6]),("null_pattern",[None;6]),("null_replacement",[None;6]),("all_null",[None;6]),
            ] {
                assert_eq!(named_column(&output,name).dtype(),&DataType::String,"{function}: {name}");
                assert_eq!(column_optional_string_values(&output,name),expected[start..start+rows],"{function}: {name}");
            }
        }
    }
    let inputs = single_table("input",must_ok(df! { "pattern" => ["[","x"] },"invalid replacement patterns"));
    for function in ["REGEX_REPLACE","REGEXP_REPLACE"] {
        assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {function}(NULL,pattern,NULL) FROM input"),&inputs).is_err());
    }
}

#[test]
fn translate_large_unicode_maps_keep_first_source_precedence_and_target_deletions() {
    for size in [4_u32,32,256] {
        let characters = (0..size).map(|offset| must_some(char::from_u32(0x1000+offset),"mapping character")).collect::<Vec<_>>();
        let mut source = characters.iter().collect::<String>();
        source.push(characters[0]);
        let target = format!("X{}Z","y".repeat(must_ok(usize::try_from(size-1),"mapping size")));
        let text = format!("{}{}x",characters[0],characters[characters.len()-1]);
        let frame = must_ok(df! { "text" => [text.clone(),text],"source" => [source.clone(),source.clone()],"target" => [target.clone(),"X".to_string()] },"large Unicode character maps");
        for input in [frame.clone(),frame.head(Some(0))] {
            let rows = input.height();
            let output = execute(&format!("SELECT TRANSLATE(text,source,target) AS dynamic, TRANSLATE(text,'{source}','{target}') AS scalar FROM input"),&single_table("input",input));
            assert_eq!(column_optional_string_values(&output,"dynamic"),[Some("Xyx"),Some("Xx")][..rows]);
            assert_eq!(column_optional_string_values(&output,"scalar"),[Some("Xyx"),Some("Xyx")][..rows]);
        }
    }
}

#[test]
fn literal_search_positions_propagate_null_operands_in_every_role() {
    let frame = must_ok(DataFrame::new(3, vec![polars::prelude::Column::full_null("untyped".into(),3,&DataType::Null)]),"NULL search operands");
    for input in [frame.clone(),frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("t",input);
        for null in ["NULL","untyped","CAST(NULL AS STRING)"] {
            for (text,needle) in [(null,"'x'"),("'é😊x'",null),(null,null)] {
                for expression in [format!("POSITION({needle} IN {text})"),format!("INSTR({text},{needle})"),format!("STRPOS({text},{needle})"),format!("LOCATE({needle},{text})"),format!("CHARINDEX({needle},{text})")] {
                    let output = execute(&format!("SELECT {expression} AS value FROM t"),&inputs);
                    assert_eq!(must_ok(named_column(&output,"value").i64(),&expression).iter().collect::<Vec<_>>(),vec![None;rows],"{expression}");
                }
            }
        }
    }
}

#[test]
fn literal_search_positions_validate_sources_and_bindings_before_null_propagation() {
    let frame = must_ok(df! { "n" => [1_i64,2] },"invalid search sources");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("t",input);
        for (text,needle) in [("missing","NULL"),("NULL","missing"),("n","NULL"),("TRUE","NULL"),("DATE '2026-01-02'","NULL")] {
            for expression in [format!("POSITION({needle} IN {text})"),format!("INSTR({text},{needle})"),format!("STRPOS({text},{needle})"),format!("LOCATE({needle},{text})"),format!("CHARINDEX({needle},{text})")] {
                let query = format!("SELECT {expression} FROM t");
                assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
            }
        }
    }
}

#[test]
fn literal_search_positions_preserve_native_pattern_casts_and_borrowed_row_views() {
    let frame = must_ok(df! { "text" => [Some("é2"),Some("true 2.5 1970-01-03"),None],"n" => [2_i64,8,4] },"literal search coercions");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,2)),"chunked search operands");
    for (input,start,rows) in [(frame.clone(),0,3),(frame.slice(1,2),1,2),(chunked,0,3),(frame.head(Some(0)),0,0)] {
        let inputs = single_table("t",input);
        for (needle,expected) in [("n",[Some(2),Some(0),None]),("2.5",[Some(0),Some(6),None]),("TRUE",[Some(0),Some(1),None]),("DATE '1970-01-03'",[Some(0),Some(10),None])] {
            for expression in [format!("POSITION({needle} IN text)"),format!("INSTR(text,{needle})"),format!("STRPOS(text,{needle})"),format!("LOCATE({needle},text)"),format!("CHARINDEX({needle},text)")] {
                let output = execute(&format!("SELECT {expression} AS value FROM t"),&inputs);
                assert_eq!(must_ok(named_column(&output,"value").i64(),&expression).iter().collect::<Vec<_>>(),expected[start..start+rows],"{expression}");
            }
        }
    }
}

#[test]
fn fuzzy_shared_affixes_preserve_unicode_edits_and_original_length_normalization() {
    let pairs = [
        ("é🙂abcΩz","é🙂axcΩz",1_i64),
        ("éa","êa",1),("aé","aê",1),
        ("aaa","aaaa",1),("aaaa","aaa",1),
        ("prefixabcSUFFIX","prefixaXYcSUFFIX",2),
        ("suffix","presuffix",3),("prefix","prefixpost",4),
        ("ab","ba",2),("é🙂","é🙂",0),("","é🙂",2),("é🙂","",2),("","",0),
    ];
    let frame = must_ok(df! {
        "a" => pairs.iter().map(|(a,_,_)| *a).collect::<Vec<_>>(),
        "b" => pairs.iter().map(|(_,b,_)| *b).collect::<Vec<_>>()
    },"shared Unicode affix pairs");
    let mut chunked = frame.head(Some(4));
    must_ok(chunked.vstack_mut(&frame.slice(4,pairs.len()-4)),"chunked affix pairs");
    for (input,start,rows) in [(frame.clone(),0,pairs.len()),(frame.slice(1,7),1,7),(chunked,0,pairs.len()),(frame.head(Some(0)),0,0)] {
        let output = execute("SELECT LEVENSHTEIN(a,b) AS distance, LEVENSHTEIN(b,a) AS reversed, SIMILARITY_SCORE(a,b) AS score, FUZZY_MATCH(a,b) AS matched FROM pairs",&single_table("pairs",input));
        let expected = &pairs[start..start+rows];
        for column in ["distance","reversed"] {
            assert_eq!(column_i64_values(&output,column),expected.iter().map(|(_,_,distance)| *distance).collect::<Vec<_>>(),"{column}");
        }
        let scores = expected.iter().map(|(a,b,distance)| {
            let longest = a.chars().count().max(b.chars().count());
            Some(if longest == 0 { 1.0 } else { 1.0 - *distance as f64 / longest as f64 })
        }).collect::<Vec<_>>();
        assert_eq!(must_ok(named_column(&output,"score").f64(),"affix scores").iter().collect::<Vec<_>>(),scores);
        assert_eq!(must_ok(named_column(&output,"matched").bool(),"affix verdicts").iter().collect::<Vec<_>>(),scores.iter().map(|score| score.map(|value| value >= 0.8)).collect::<Vec<_>>());
    }
}

#[test]
fn fuzzy_length_bounds_preserve_threshold_edges_and_require_real_edits_for_eligible_pairs() {
    let pairs = [
        (Some("abcd"),Some("abcde"),true),
        (Some("abc"),Some("abcde"),false),
        (Some("abcde"),Some("abcdef"),true),
        (Some("abcde"),Some("abcdefg"),false),
        (Some("abcdefgh"),Some("abcdefghij"),true),
        (Some("é🙂xy"),Some("é🙂xyz"),true),
        (Some("é🙂"),Some("é🙂a"),false),
        (Some("abcde"),Some("abcdf"),true),
        (Some("abcd"),Some("abce"),false),
        (Some("abcd"),Some("wxyzq"),false),
        (Some("abcde"),Some("vwxyz"),false),
        (Some("aaaa"),Some("bbbbbbbbbb"),false),
        (Some(""),Some(""),true),(Some(""),Some("abcde"),false),
        (None,Some("abcde"),false),(Some("abcde"),None,false),
    ];
    let frame = must_ok(df! {
        "a" => pairs.iter().map(|(a,_,_)| *a).collect::<Vec<_>>(),
        "b" => pairs.iter().map(|(_,b,_)| *b).collect::<Vec<_>>()
    },"fuzzy length-bound pairs");
    let mut chunked = frame.head(Some(3));
    must_ok(chunked.vstack_mut(&frame.slice(3,pairs.len()-3)),"chunked fuzzy length bounds");
    for (input,start,rows) in [(frame.clone(),0,pairs.len()),(frame.slice(1,8),1,8),(chunked,0,pairs.len()),(frame.head(Some(0)),0,0)] {
        let output = execute("SELECT FUZZY_MATCH(a,b) AS forward, FUZZY_MATCH(b,a) AS backward FROM pairs",&single_table("pairs",input));
        let expected = pairs[start..start+rows].iter().map(|(_,_,matched)| Some(*matched)).collect::<Vec<_>>();
        for column in ["forward","backward"] {
            assert_eq!(must_ok(named_column(&output,column).bool(),column).iter().collect::<Vec<_>>(),expected,"{column}");
        }
    }
}

#[test]
fn split_part_direct_fields_preserve_empty_parts_nonoverlap_and_nullable_indices() {
    let cases = [
        (Some("é,,🙂,"),Some(","),Some(1_i64),Some("é")),
        (Some("é,,🙂,"),Some(","),Some(2),Some("")),
        (Some("é,,🙂,"),Some(","),Some(3),Some("🙂")),
        (Some("é,,🙂,"),Some(","),Some(4),Some("")),
        (Some(""),Some(","),Some(1),Some("")),
        (Some("aaa"),Some("aa"),Some(1),Some("")),
        (Some("aaa"),Some("aa"),Some(2),Some("a")),
        (Some("aaa"),Some("aa"),Some(-1),Some("a")),
        (Some("aaa"),Some("aa"),Some(-2),Some("")),
        (Some("aaa"),Some("aa"),Some(-3),None),
        (Some("é,,🙂,"),Some(","),Some(-1),Some("")),
        (Some("a,b"),Some(","),Some(i64::MIN),None),
        (Some("a<>b<>c"),Some("<>"),Some(3),Some("c")),
        (Some("pré🙂mid🙂fin"),Some("🙂"),Some(2),Some("mid")),
        (Some("a.b.c"),Some("."),Some(2),Some("b")),
        (Some("a,b"),Some(","),Some(3),None),
        (None,Some(","),Some(1),None),(Some("a,b"),None,Some(1),None),
        (Some("a,b"),Some(","),None,None),(Some("a,b"),Some(","),Some(0),None),
        (Some("a,b"),Some(","),Some(i64::MAX),None),
    ];
    let frame = must_ok(df! {
        "text" => cases.iter().map(|(text,_,_,_)| *text).collect::<Vec<_>>(),
        "delimiter" => cases.iter().map(|(_,delimiter,_,_)| *delimiter).collect::<Vec<_>>(),
        "n" => cases.iter().map(|(_,_,n,_)| *n).collect::<Vec<_>>()
    },"direct split fields");
    let mut chunked = frame.head(Some(3));
    must_ok(chunked.vstack_mut(&frame.slice(3,cases.len()-3)),"chunked split fields");
    for (input,start,rows) in [(frame.clone(),0,cases.len()),(frame.slice(1,8),1,8),(chunked,0,cases.len()),(frame.head(Some(0)),0,0)] {
        let output = execute("SELECT SPLIT_PART(text,delimiter,n) AS value FROM input",&single_table("input",input));
        assert_eq!(column_optional_string_values(&output,"value"),cases[start..start+rows].iter().map(|(_,_,_,expected)| *expected).collect::<Vec<_>>());
    }
}

#[test]
fn split_part_computed_empty_delimiters_preserve_boundary_parts_and_scalar_broadcasting() {
    let frame = must_ok(df! { "text" => [Some("é🙂"),Some(""),None,Some("x"),Some("tail")],"delimiter" => ["";5],"n" => [1_i64,2,3,4,5] },"empty split delimiters");
    for input in [frame.clone(),frame.head(Some(0))] {
        let rows = input.height();
        let output = execute("SELECT SPLIT_PART('é🙂',delimiter,n) AS unicode, SPLIT_PART('',delimiter,n) AS empty, SPLIT_PART(text,LOWER(''),n) AS dynamic, SPLIT_PART('é🙂',delimiter,2) AS scalar_index FROM input",&single_table("input",input));
        for (column,expected) in [
            ("unicode",[Some("é"),Some("🙂"),Some(""),Some(""),Some("")]),
            ("empty",[Some(""),Some(""),Some(""),Some(""),Some("")]),
            ("dynamic",[Some("é"),Some(""),None,Some(""),Some("")]),
            ("scalar_index",[Some("🙂");5]),
        ] {
            assert_eq!(column_optional_string_values(&output,column),expected[..rows],"{column}");
        }
    }
}

#[test]
fn substring_index_preserves_utf8_and_forward_overlapping_boundaries() {
    for (text,delimiter,expected) in [
        ("ééé","éé",["","ééé","é","ééé"]),
        ("🙂🙂🙂🙂🙂","🙂🙂",["","🙂🙂","🙂","🙂🙂🙂"]),
        ("pré🙂milieu🙂fin","🙂",["pré","pré🙂milieu","fin","milieu🙂fin"]),
        ("éêéê","ê",["é","éêé","","éê"]),
        ("aéa","ê",["aéa";4]),
        ("cafe\u{301}é","\u{301}",["cafe","cafe\u{301}é","é","cafe\u{301}é"]),
    ] {
        let frame = must_ok(df! { "n" => [1_i64,2,-1,-2] },"UTF-8 substring boundaries");
        let output = execute(&format!("SELECT SUBSTRING_INDEX('{text}','{delimiter}',n) AS value FROM input"),&single_table("input",frame));
        assert_eq!(column_optional_string_values(&output,"value"),expected.map(Some),"{text:?} / {delimiter:?}");
    }
}

#[test]
fn concat_ws_null_separator_keeps_binding_cast_and_operand_type_errors() {
    let frame = must_ok(df! { "text" => [Some("é"),None,Some("")],"n" => [1_i64,2,3] },"concat validation inputs");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for separator in ["NULL","'|'"] {
            for values in ["missing","MADE_UP(text)","CAST(ARRAY[1] AS BIGINT)","text,missing","SUM(missing)"] {
                let query = format!("SELECT CONCAT_WS({separator},{values}) FROM input");
                assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
            }
        }
    }
}

#[test]
fn concat_ws_null_separator_preserves_valid_coercions_repeated_values_and_row_views() {
    let frame = must_ok(df! { "text" => [Some("é"),None,Some("")],"n" => [1_i64,2,3],"flag" => [true,false,true] },"nullable concat inputs");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,2)),"chunked concat inputs");
    for (input,start,rows) in [(frame.clone(),0,3),(frame.slice(1,2),1,2),(chunked,0,3),(frame.head(Some(0)),0,0)] {
        let output = execute("SELECT CONCAT_WS(NULL,text) AS simple, CONCAT_WS(NULL,text,text) AS repeated, CONCAT_WS(NULL,n,flag,DATE '1970-01-03',CAST(NULL AS STRING)) AS coercions, CONCAT_WS(NULL) AS no_values, CONCAT_WS(NULL,CAST('bad' AS BIGINT)) AS permissive, CONCAT_WS('|',CAST('bad' AS BIGINT),'x') AS skipped_cast, CONCAT_WS('|',text,n,flag) AS control FROM input",&single_table("input",input));
        for column in ["simple","repeated","coercions","no_values","permissive"] {
            assert_eq!(column_optional_string_values(&output,column),vec![None;rows],"{column}");
        }
        assert_eq!(column_optional_string_values(&output,"control"),[Some("é|1|true"),Some("2|false"),Some("|3|true")][start..start+rows]);
        assert_eq!(column_optional_string_values(&output,"skipped_cast"),vec![Some("x");rows]);
    }
}

#[test]
fn concat_ws_null_separator_retains_global_and_grouped_aggregate_cardinality() {
    let frame = must_ok(df! { "g" => [1_i64,1,2],"n" => [1_i64,2,3] },"concat aggregate inputs");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        let output = execute("SELECT CONCAT_WS(NULL,SUM(n),COUNT(*)) AS value FROM input",&inputs);
        assert_eq!(column_optional_string_values(&output,"value"),[None]);
    }
    let output = execute("SELECT g,CONCAT_WS(NULL,SUM(n),COUNT(*)) AS value FROM input GROUP BY g ORDER BY g",&single_table("input",frame));
    assert_eq!(column_i64_values(&output,"g"),[1,2]);
    assert_eq!(column_optional_string_values(&output,"value"),[None,None]);
}

#[test]
fn null_string_aggregate_separators_keep_value_types_bindings_and_ordering_errors() {
    let frame = must_ok(df! { "text" => [Some("é"),None,Some("x")],"n" => [1_i64,2,3],"g" => [1_i64,1,2] },"NULL aggregate separator inputs");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for function in ["STRING_AGG","GROUP_CONCAT"] {
            for arguments in ["missing,NULL","ARRAY[1],NULL","CAST(ARRAY[1] AS BIGINT),NULL","text,NULL ORDER BY missing","'x',NULL ORDER BY missing","'x',NULL ORDER BY MADE_UP(n)","text,NULL ORDER BY CAST(ARRAY[1] AS BIGINT)"] {
                for grouping in [""," GROUP BY g"] {
                    let query = format!("SELECT {function}({arguments}) FROM input{grouping}");
                    assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
                }
                if function == "STRING_AGG" {
                    let query = format!("SELECT STRING_AGG({arguments}) OVER (PARTITION BY g) FROM input");
                    assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
                }
            }
        }
        for partition in ["missing","CAST(ARRAY[1] AS BIGINT)"] {
            let query = format!("SELECT STRING_AGG(text,NULL) OVER (PARTITION BY {partition}) FROM input");
            assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
        }
    }
}

#[test]
fn null_string_aggregate_separators_preserve_constant_column_and_empty_global_results() {
    let frame = must_ok(df! { "text" => [Some("é"),None,Some("")],"n" => [1_i64,2,3],"g" => [1_i64,1,2] },"valid NULL string aggregates");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,2)),"chunked NULL string aggregates");
    for input in [frame.clone(),frame.slice(1,2),chunked,frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for function in ["STRING_AGG","GROUP_CONCAT"] {
            for value in ["text","n","'é'","NULL","CAST(NULL AS STRING)","1","CAST('bad' AS BIGINT)"] {
                for distinct in ["","DISTINCT "] {
                    let query = format!("SELECT {function}({distinct}{value},NULL ORDER BY n) AS value FROM input");
                    let output = execute(&query,&inputs);
                    assert_eq!(column_optional_string_values(&output,"value"),[None],"{query}");
                }
            }
        }
    }
}

#[test]
fn null_string_aggregate_separators_preserve_grouped_and_windowed_cardinality() {
    let frame = must_ok(df! { "text" => [Some("é"),None,Some("x")],"n" => [1_i64,2,3],"g" => [1_i64,1,2] },"NULL string aggregate groups");
    for input in [frame.clone(),frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for function in ["STRING_AGG","GROUP_CONCAT"] {
            let query = format!("SELECT g,{function}(text,NULL ORDER BY n) AS value,{function}('é',NULL ORDER BY n) AS constant,{function}(n,NULL) AS numeric FROM input GROUP BY g ORDER BY g");
            let output = execute(&query,&inputs);
            let expected_groups = if rows == 0 { Vec::new() } else { vec![1,2] };
            assert_eq!(column_i64_values(&output,"g"),expected_groups);
            for column in ["value","constant","numeric"] {
                assert_eq!(column_optional_string_values(&output,column),vec![None;expected_groups.len()],"{query}: {column}");
            }
        }
        let output = execute("SELECT STRING_AGG(text,NULL ORDER BY n) OVER (PARTITION BY g) AS value, STRING_AGG('é',NULL ORDER BY n) OVER (PARTITION BY g) AS constant, STRING_AGG(n,NULL) OVER (PARTITION BY g) AS numeric, STRING_AGG(text,NULL) OVER () AS unpartitioned, STRING_AGG('é',NULL) OVER () AS constant_unpartitioned FROM input",&inputs);
        for column in ["value","constant","numeric","unpartitioned","constant_unpartitioned"] {
            assert_eq!(column_optional_string_values(&output,column),vec![None;rows],"{column}");
        }
    }
}

#[test]
fn list_joins_reject_backend_string_width_overflow_and_allow_subsequent_execution() {
    let inputs = single_table("input",must_ok(df! { "n" => [1_i64] },"list join width guard"));
    for function in ["LIST_JOIN","ARRAY_JOIN"] {
        let query = format!("SELECT {function}(ARRAY_REPEAT('x',4097),REPEAT('.',1048576)) FROM input");
        assert!(matches!(execute_err(&query,&inputs),seaglass_sql::ExpressionError::EvaluationError(_)),"{function}");
        let output = execute(&format!("SELECT {function}(ARRAY['é','🙂'],'界') AS value FROM input"),&inputs);
        assert_eq!(column_optional_string_values(&output,"value"),[Some("é界🙂")]);
    }
    let output = execute("SELECT ARRAY_JOIN(ARRAY_REPEAT(CAST(NULL AS STRING),4097),REPEAT('.',1048576)) AS filtered, LIST_JOIN(ARRAY_REPEAT(CAST(NULL AS STRING),4097),REPEAT('.',1048576)) AS strict FROM input",&inputs);
    assert_eq!(column_optional_string_values(&output,"filtered"),[Some("")]);
    assert_eq!(column_optional_string_values(&output,"strict"),[None]);
}

#[test]
fn constant_string_aggregates_reject_backend_width_before_building_results() {
    let frame = must_ok(DataFrame::new(65536,vec![polars::prelude::Column::new_scalar("g".into(),polars::prelude::Scalar::from(0_i64),65536)]), "aggregate width input");
    let inputs = single_table("input",frame);
    let separator = ".".repeat(65538);
    for function in ["STRING_AGG","GROUP_CONCAT"] {
        for (over,grouping) in [("",""),(""," GROUP BY g"),(" OVER (PARTITION BY g)","")] {
            if function == "GROUP_CONCAT" && !over.is_empty() { continue; }
            for (value,separator) in [("REPEAT('x',65536)",""),("REPEAT('é',32768)",""),("''",separator.as_str())] {
                let query = format!("SELECT {function}({value},'{separator}'){over} AS value FROM input{grouping}");
                assert!(matches!(execute_err(&query,&inputs),seaglass_sql::ExpressionError::EvaluationError(_)),"{function}, value={value}");
            }
            let query = if over.is_empty() {
                format!("SELECT {function}(DISTINCT 'é🙂','{separator}') AS value FROM input{grouping}")
            } else {
                "SELECT STRING_AGG('','') OVER (PARTITION BY g) AS value FROM input".to_string()
            };
            let output = execute(&query,&inputs);
            let expected = if over.is_empty() {"é🙂"} else {""};
            assert_eq!(column_optional_string_values(&output,"value"),vec![Some(expected);if over.is_empty() {1} else {65536}]);
        }
    }
}

#[test]
fn constant_string_aggregate_capacity_accounting_keeps_empty_null_and_singleton_results() {
    let separator = ".".repeat(65538);
    for rows in [0,1,3] {
        let frame = must_ok(DataFrame::new(rows,vec![polars::prelude::Column::new_scalar("g".into(),polars::prelude::Scalar::from(0_i64),rows)]), "aggregate capacity edge rows");
        let inputs = single_table("input",frame);
        for function in ["STRING_AGG","GROUP_CONCAT"] {
            let output = execute(&format!("SELECT {function}('','{separator}') AS empty, {function}(CAST(NULL AS STRING),'{separator}') AS null_value, {function}('🙂','界') AS text FROM input"),&inputs);
            let empty = if rows == 0 {None} else {Some(separator.repeat(rows-1))};
            assert_eq!(column_optional_string_values(&output,"empty"),[empty.as_deref()]);
            assert_eq!(column_optional_string_values(&output,"null_value"),[None]);
            let text = if rows == 0 {None} else {Some(vec!["🙂";rows].join("界"))};
            assert_eq!(column_optional_string_values(&output,"text"),[text.as_deref()]);
        }
    }
}

#[test]
fn checked_list_joins_preserve_utf8_null_policy_replacements_and_buffer_reuse() {
    let frame = must_ok(df! { "text" => [Some("é"),None,Some(""),Some("x")],"separator" => [Some("界"),Some(""),None,Some("::")],"replacement" => [Some("r"),None,Some("R"),Some("z")] },"checked list join rows");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,3)),"chunked checked list joins");
    for (input,start,rows) in [(frame.clone(),0,4),(frame.slice(1,3),1,3),(chunked,0,4),(frame.head(Some(0)),0,0)] {
        let output = execute("SELECT ARRAY_JOIN(ARRAY[text,NULL,'🙂'],separator) AS filtered, LIST_JOIN(ARRAY[text,NULL,'🙂'],separator) AS strict, LIST_JOIN(ARRAY[text,NULL,'🙂'],separator,replacement) AS replaced, ARRAY_JOIN(ARRAY[text],REPEAT('界',10000)) AS singleton, ARRAY_JOIN(LIST_DROP_NULLS(ARRAY[CAST(NULL AS STRING)]),separator) AS empty, LIST_JOIN(ARRAY['é','🙂'],separator) AS scalar FROM input",&single_table("input",input));
        for (column,expected) in [
            ("filtered",[Some("é界🙂"),Some("🙂"),None,Some("x::🙂")]),
            ("strict",[None;4]),
            ("replaced",[Some("é界r界🙂"),Some("🙂"),None,Some("x::z::🙂")]),
            ("singleton",[Some("é"),Some(""),Some(""),Some("x")]),
            ("empty",[Some(""),Some(""),None,Some("")]),
            ("scalar",[Some("é界🙂"),Some("é🙂"),None,Some("é::🙂")]),
        ] {
            assert_eq!(column_optional_string_values(&output,column),expected[start..start+rows],"{column}");
        }
    }
}

#[test]
fn null_pattern_operators_reject_non_string_operands_independently_of_pattern_nullness() {
    let frame = must_ok(df! { "n" => [1_i64,2,3],"g" => [1_i64,1,2] },"NULL pattern operand types");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for operator in ["LIKE","NOT LIKE","ILIKE","NOT ILIKE","SIMILAR TO","NOT SIMILAR TO"] {
            for value in ["n","1","1.5","TRUE","DATE '2026-11-06'","TIMESTAMP '2026-11-06 01:02:03'","ARRAY[1]","CAST(NULL AS BIGINT)","CAST(NULL AS DATE)"] {
                for pattern in ["NULL","'x'"] {
                    let query = format!("SELECT {value} {operator} {pattern} AS value FROM input");
                    assert!(matches!(execute_err(&query,&inputs),seaglass_sql::ExpressionError::EvaluationError(_)),"{query}");
                }
            }
            for grouping in [""," GROUP BY g"] {
                let query = format!("SELECT MAX(n) {operator} NULL FROM input{grouping}");
                assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
            }
        }
    }
}

#[test]
fn null_pattern_operators_preserve_string_nulls_row_views_and_aggregate_cardinality() {
    let mut frame = must_ok(df! { "text" => [Some("é🙂"),None,Some(""),Some("x")],"g" => [1_i64,1,2,2] },"valid NULL pattern operands");
    must_ok(frame.with_column(polars::prelude::Column::full_null("untyped".into(),4,&DataType::Null)),"polymorphic NULL pattern operand");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,3)),"chunked NULL pattern operands");
    for input in [frame.clone(),frame.slice(1,3),chunked,frame.head(Some(0))] {
        let rows = input.height();
        let inputs = single_table("input",input);
        for operator in ["LIKE","NOT LIKE","ILIKE","NOT ILIKE","SIMILAR TO","NOT SIMILAR TO"] {
            for value in ["text","'é🙂'","NULL","untyped","CAST(NULL AS STRING)","CAST(g AS STRING)"] {
                let query = format!("SELECT {value} {operator} NULL AS value FROM input");
                let output = execute(&query,&inputs);
                assert_eq!(must_ok(named_column(&output,"value").bool(),&query).iter().collect::<Vec<_>>(),vec![None;rows],"{query}");
            }
            let output = execute(&format!("SELECT MAX(text) {operator} NULL AS value FROM input"),&inputs);
            assert_eq!(must_ok(named_column(&output,"value").bool(),"global NULL pattern result").iter().collect::<Vec<_>>(),[None]);
            let output = execute(&format!("SELECT g,MAX(text) {operator} NULL AS value FROM input GROUP BY g ORDER BY g"),&inputs);
            let groups = if rows == 0 { 0 } else { 2 };
            assert_eq!(must_ok(named_column(&output,"value").bool(),"grouped NULL pattern result").iter().collect::<Vec<_>>(),vec![None;groups]);
            let output = execute(&format!("SELECT MAX(text) OVER (PARTITION BY g) {operator} NULL AS value FROM input"),&inputs);
            assert_eq!(must_ok(named_column(&output,"value").bool(),"windowed NULL pattern result").iter().collect::<Vec<_>>(),vec![None;rows]);
            let output = execute(&format!("SELECT g FROM input WHERE text {operator} NULL"),&inputs);
            assert_eq!(column_i64_values(&output,"g"),Vec::<i64>::new());
        }
    }
}

#[test]
fn postgres_regex_operators_accept_polymorphic_null_sources_without_losing_rows() {
    let mut frame = must_ok(df!("text" => [Some("é🙂"),None,Some("x"),Some("")], "g" => [1_i64,1,2,2]), "nullable regex operands");
    must_ok(frame.with_column(polars::prelude::Column::full_null("untyped".into(),4,&DataType::Null)), "Null-typed regex source");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,3)), "chunked regex input");
    for (input,start,rows) in [(frame.clone(),0,4),(frame.slice(1,3),1,3),(chunked,0,4),(frame.head(Some(0)),0,0)] {
        let inputs = single_table("input",input);
        for operator in ["~","!~"] {
            for (source,pattern) in [("NULL","'x'"),("untyped","'x'"),("NULL","NULL"),("untyped","NULL"),("text","NULL")] {
                let query = format!("SELECT {source} {operator} {pattern} AS value FROM input");
                let output = execute(&query,&inputs);
                assert_eq!(must_ok(named_column(&output,"value").bool(),"nullable regex Boolean").iter().collect::<Vec<_>>(),vec![None;rows],"{query}");
            }
            let output = execute(&format!("SELECT text {operator} 'é' AS value FROM input"),&inputs);
            let expected = [Some(true),None,Some(false),Some(false)].map(|value| value.map(|matched| if operator == "!~" {!matched} else {matched}));
            assert_eq!(must_ok(named_column(&output,"value").bool(),"regex matches").iter().collect::<Vec<_>>(),expected[start..start+rows]);
            let output = execute(&format!("SELECT MAX(untyped) {operator} 'x' AS value FROM input"),&inputs);
            assert_eq!(must_ok(named_column(&output,"value").bool(),"aggregate regex NULL").iter().collect::<Vec<_>>(),[None]);
            let output = execute(&format!("SELECT g FROM input WHERE untyped {operator} 'x'"),&inputs);
            assert_eq!(column_i64_values(&output,"g"),Vec::<i64>::new());
        }
    }
}

#[test]
fn postgres_regex_operators_keep_non_string_source_errors_with_null_patterns() {
    let frame = must_ok(df!("n" => [1_i64,2]), "regex source types");
    for input in [frame.clone(),frame.head(Some(0))] {
        let inputs = single_table("input",input);
        for operator in ["~","!~"] {
            for source in ["n","TRUE","DATE '2026-11-06'","ARRAY[1]","CAST(NULL AS BIGINT)"] {
                for pattern in ["'x'","NULL"] {
                    let query = format!("SELECT {source} {operator} {pattern} FROM input");
                    assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
                }
            }
            let query = format!("SELECT missing {operator} NULL FROM input");
            assert!(seaglass_sql::engine::statement_translator::execute(&query,&inputs).is_err(),"{query}");
        }
    }
}

#[test]
fn insensitive_regex_operators_match_unicode_and_dynamic_patterns_without_losing_rows() {
    let frame = must_ok(df!("text" => [Some("ÉCOLE"),Some("prefix\nAbC"),None,Some("x"),Some("")], "pattern" => [Some("éco"),Some("abc$"),Some("x"),None,Some("")]), "insensitive regex input");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,4)), "chunked insensitive regex input");
    for (input,start,rows) in [(frame.clone(),0,5),(frame.slice(1,4),1,4),(chunked,0,5),(frame.head(Some(0)),0,0)] {
        let inputs = single_table("input",input);
        for operator in ["~*","!~*"] {
            for (expression,expected) in [
                (format!("text {operator} pattern"),[Some(true),Some(true),None,None,Some(true)]),
                (format!("text {operator} 'éco'"),[Some(true),Some(false),None,Some(false),Some(false)]),
                (format!("'ÉCOLE' {operator} pattern"),[Some(true),Some(false),Some(false),None,Some(true)]),
            ] {
                let output = execute(&format!("SELECT {expression} AS value FROM input"),&inputs);
                let expected = expected.map(|value| value.map(|matched| if operator == "!~*" {!matched} else {matched}));
                assert_eq!(must_ok(named_column(&output,"value").bool(),"insensitive matches").iter().collect::<Vec<_>>(),expected[start..start+rows],"{expression}");
            }
            for expression in [format!("NULL {operator} 'x'"),format!("text {operator} NULL")] {
                let output = execute(&format!("SELECT {expression} AS value FROM input"),&inputs);
                assert_eq!(must_ok(named_column(&output,"value").bool(),"insensitive unknown").iter().collect::<Vec<_>>(),vec![None;rows]);
            }
        }
    }
    let output = execute("SELECT text FROM input WHERE text ~* '^éco'",&single_table("input",frame));
    assert_eq!(column_optional_string_values(&output,"text"),[Some("ÉCOLE")]);
}

#[test]
fn insensitive_regex_operators_reject_invalid_patterns_and_non_string_sources() {
    let inputs = single_table("input",must_ok(df!("text" => ["ÉCOLE"]), "regex error input"));
    use seaglass_sql::engine::type_checker::{check_expression_str,ExprType};
    let schema = std::collections::HashMap::from([("text".to_string(),ExprType::String)]);
    for operator in ["~*","!~*"] {
        for expression in [format!("text {operator} '['"),format!("1 {operator} NULL"),format!("CAST(NULL AS BIGINT) {operator} 'x'"),format!("missing {operator} 'x'")] {
            assert!(seaglass_sql::engine::statement_translator::execute(&format!("SELECT {expression} FROM input"),&inputs).is_err(),"{expression}");
        }
        let expression = format!("text {operator} 'x'");
        assert_eq!(must_ok(check_expression_str(&expression,&schema), "regex result type"),ExprType::Boolean);
        assert!(check_expression_str(&format!("({expression}) + 1"),&schema).is_err());
    }
    let output = execute("SELECT 'ÉCOLE' ~ 'éco' AS sensitive, 'ÉCOLE' ~* 'éco' AS insensitive FROM input",&inputs);
    for (name,expected) in [("sensitive",false),("insensitive",true)] {
        assert_eq!(must_ok(named_column(&output,name).bool(),"regex case mode").iter().collect::<Vec<_>>(),[Some(expected)]);
    }
}
