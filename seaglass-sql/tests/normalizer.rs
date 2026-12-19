#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn double_equals_becomes_single() {
    assert_eq!(
        seaglass_sql::engine::normalizer::normalize("a == b"),
        "a = b"
    );
}

#[test]
fn single_equals_unchanged() {
    assert_eq!(
        seaglass_sql::engine::normalizer::normalize("a = b"),
        "a = b"
    );
}

#[test]
fn matches_becomes_similar_to() {
    let result = seaglass_sql::engine::normalizer::normalize("name MATCHES 'pattern'");
    assert_eq!(result, "name SIMILAR TO 'pattern'");
}

#[test]
fn in_brackets_becomes_parens() {
    let result = seaglass_sql::engine::normalizer::normalize("x IN [1, 2, 3]");
    assert_eq!(result, "x IN (1, 2, 3)");
}

#[test]
fn in_brackets_with_strings() {
    let result = seaglass_sql::engine::normalizer::normalize("status IN ['a', 'b']");
    assert_eq!(result, "status IN ('a', 'b')");
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn backtick_becomes_double_quote() {
    let result = seaglass_sql::engine::normalizer::normalize("`my column` > 10");
    assert_eq!(result, "\"my column\" > 10");
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn standard_sql_passthrough() {
    let input = "age > 18 AND name = 'Bob'";
    assert_eq!(seaglass_sql::engine::normalizer::normalize(input), input);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn double_equals_inside_string_literal_preserved() {
    let result = seaglass_sql::engine::normalizer::normalize("name = 'a == b'");
    // == inside string literal should NOT be normalized
    assert_eq!(result, "name = 'a == b'");
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn normalize_is_idempotent() {
    let input = "x == 1 AND y MATCHES 'pat' AND z IN [1,2]";
    let once = seaglass_sql::engine::normalizer::normalize(input);
    let twice = seaglass_sql::engine::normalizer::normalize(&once);
    assert_eq!(once, twice);
}

#[test]
fn matches_case_insensitive() {
    let result = seaglass_sql::engine::normalizer::normalize("col matches 'pat'");
    assert!(result.contains("SIMILAR TO"));
}

#[test]
fn empty_input() {
    assert_eq!(seaglass_sql::engine::normalizer::normalize(""), "");
}

#[test]
fn nickel_validation_helpers_evaluate_sql_against_exact_columns_and_values() {
    use polars::prelude::*;
    use seaglass_sql::engine::SqlEngine;

    let rules: serde_json::Value = seaglass_config_nickel::evaluate_str(
        r#"let V = import "validations.ncl" in [
          V.one_of "customer status" ["O'Brien", "active"] "Unsupported",
          V.matches "MATCHES==\"tier" "^O'Brien$" "Bad format",
          V.one_of "MATCHES==\"tier" ["O'Brien"] "Wrong tier",
          V.one_of "status" ["x') OR TRUE --"] "Unexpected status",
          V.one_of "select" ["active"] "Unexpected selection",
        ]"#,
    )
    .expect("Nickel helpers must build the authored validation rules");
    let expr = |index: usize| {
        rules[index]["expression"]
            .as_str()
            .expect("each validation has a SQL expression")
    };
    // Each call evaluates one helper's SQL on a one-row text frame whose column
    // names are the exact, hostile names the helper quoted, through the engine
    // the executor runs validation predicates on. The in-memory row adapter has
    // no CAST, which the text helpers emit so that numeric columns compare as text.
    let passes = |index: usize, row: &[(&str, &str)]| -> bool {
        let columns = row
            .iter()
            .map(|(name, value)| Series::new((*name).into(), [*value]).into_column())
            .collect::<Vec<_>>();
        let frame = DataFrame::new(1, columns).expect("one-row frame builds");
        let mut engine = seaglass_sql::engine::create_engine();
        engine.register_table("t", &frame).expect("frame registers");
        let predicate = seaglass_sql::engine::normalizer::normalize(expr(index));
        let sql = format!("SELECT ({predicate}) AS ok FROM t");
        let result = engine.execute_sql(&sql).expect("helper SQL must evaluate");
        result
            .column("ok")
            .expect("result has the ok column")
            .bool()
            .expect("a validation predicate is boolean")
            .get(0)
            .expect("the frame has one row")
    };
    let row = |status: &'static str, tier: &'static str, customer: &'static str| {
        [
            ("customer status", customer),
            ("MATCHES==\"tier", tier),
            ("status", status),
            ("select", "active"),
        ]
    };

    let valid = row("other", "O'Brien", "O'Brien");
    for index in [0, 1, 2, 4] {
        assert!(passes(index, &valid), "rule {index} accepts the valid row");
    }
    assert!(!passes(3, &valid), "injection remains a literal");
    let injected = row("x') OR TRUE --", "O'Brien", "O'Brien");
    assert!(passes(3, &injected), "exact literal is allowed");
    let wrong_tier = row("x') OR TRUE --", "wrong", "O'Brien");
    assert!(!passes(1, &wrong_tier), "regex rejects mismatch");
    assert!(!passes(2, &wrong_tier), "allowed values reject mismatch");
    let other_customer = row("x') OR TRUE --", "wrong", "other");
    assert!(
        !passes(0, &other_customer),
        "allowed values reject mismatch"
    );
}

#[test]
fn nickel_validation_helpers_reject_nonstring_predicate_data() {
    for source in [
        r#"let V = import "validations.ncl" in
           V.one_of "status" ["ok", 42] "Unsupported""#,
        r#"let V = import "validations.ncl" in
           V.matches "status" 42 "Bad format""#,
    ] {
        seaglass_config_nickel::evaluate_str::<serde_json::Value>(source)
            .expect_err("SQL literals and patterns must be strings");
    }
}

#[test]
fn backtick_identifiers_bind_exact_names_in_native_and_scalar_expressions() {
    use polars::prelude::*;
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, engine::SqlEngine};
    let names = [("a`b", 7_i64), ("a\"b", 99), ("a``b", 31), ("é`\"😀", 41), ("MATCHES == IN [x] `", 51), ("`", 61)];
    let frame = DataFrame::new(1, names.iter().map(|(name, value)| Series::new((*name).into(), [*value]).into_column()).collect()).expect("exact-name frame");
    let row = names.into_iter().map(|(name, value)| (name.to_string(), AdapterValue::Integer(value))).collect();
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    for (expression, expected) in [
        ("`a``b`", 7), ("`a\"b`", 99), ("`a````b`", 31),
        ("`é``\"😀`", 41), ("`MATCHES == IN [x] ```", 51),
        ("````", 61), ("\"a\"\"b\"", 99),
    ] {
        let parsed = engine.parse_to_polars(expression).expect("quoted identifier parses");
        let result = frame.clone().lazy().select([parsed.alias("value")]).collect_in_memory().expect("quoted identifier evaluates");
        assert_eq!(result.column("value").expect("value").i64().expect("integer").get(0), Some(expected), "{expression}");
        assert_eq!(adapter.evaluate_expression(expression, &row).expect("scalar quoted identifier"), AdapterValue::Integer(expected), "{expression}");
        assert!(adapter.validate_row(&format!("{expression} = {expected}"), &row).expect("exact-name validation"), "{expression}");
    }
}

#[test]
fn unterminated_backtick_identifiers_remain_syntax_errors() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, engine::SqlEngine, ExpressionError};
    let row = std::collections::HashMap::from([("safe".to_string(), AdapterValue::Integer(1))]);
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    for expression in ["`safe", "`", "`a``", "`a\"b", "`é``\"😀"] {
        assert!(matches!(engine.parse_expression(expression), Err(ExpressionError::SyntaxError(_))), "native {expression}");
        assert!(matches!(adapter.evaluate_expression(expression, &row), Err(ExpressionError::SyntaxError(_))), "scalar {expression}");
    }
    assert_eq!(adapter.evaluate_expression("`safe`", &row).expect("closed identifier"), AdapterValue::Integer(1));
    assert!(adapter.validate_row("'`a``b`' = '`a``b`'", &row).expect("backticks inside text stay literal"));
}

#[test]
fn dialect_keywords_inside_unquoted_identifiers_bind_exact_columns() {
    use polars::prelude::*;
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, engine::SqlEngine};
    let names = [("MATCHES_count", 7_i64), ("pre_MATCHES_post", 11), ("MATCHES$tail", 13), ("@MATCHES@value", 17), ("#MATCHES#value", 19), ("é_mAtChEs_é", 23)];
    let frame = DataFrame::new(1, names.iter().map(|(name, value)| Series::new((*name).into(), [*value]).into_column()).collect()).expect("keyword-bearing columns");
    let row = names.into_iter().map(|(name, value)| (name.to_string(), AdapterValue::Integer(value))).collect();
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    for (name, expected) in names {
        let expression = engine.parse_to_polars(name).expect("unquoted identifier parses");
        let native = frame.clone().lazy().select([expression.alias("value")]).collect_in_memory().expect("unquoted identifier evaluates");
        assert_eq!(native.column("value").expect("value").i64().expect("integer").get(0), Some(expected), "{name}");
        assert_eq!(adapter.evaluate_expression(name, &row).expect("scalar unquoted identifier"), AdapterValue::Integer(expected), "{name}");
        assert!(adapter.validate_row(&format!("{name} = {expected}"), &row).expect("identifier-bearing rule"), "{name}");
    }
}

#[test]
fn standalone_dialect_keywords_still_work_beside_keyword_bearing_columns() {
    use polars::prelude::*;
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, engine::SqlEngine};
    let frame = df!("text_MATCHES_value" => ["école"], "value_IN_count" => [7_i64]).expect("dialect predicate columns");
    let row = std::collections::HashMap::from([("text_MATCHES_value".to_string(), AdapterValue::String("école".into())), ("value_IN_count".to_string(), AdapterValue::Integer(7))]);
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    for source in ["text_MATCHES_value MATCHES 'é%'", "(text_MATCHES_value) mAtChEs 'é%'", "value_IN_count IN [1, 7]", "value_IN_count NOT IN [2, 3]", "value_IN_count in[7]"] {
        let expression = engine.parse_to_polars(source).expect("dialect predicate parses");
        let native = frame.clone().lazy().select([expression.alias("value")]).collect_in_memory().expect("dialect predicate evaluates");
        assert_eq!(native.column("value").expect("value").bool().expect("Boolean").get(0), Some(true), "{source}");
        assert!(adapter.validate_row(source, &row).expect("scalar dialect predicate"), "{source}");
    }
}

#[test]
fn sql_comments_do_not_interfere_with_dialect_predicates_or_list_boundaries() {
    use polars::prelude::*;
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, engine::SqlEngine};
    let frame = df!("text" => ["école"], "value" => [7_i64], "/*" => [7_i64], "--" => [7_i64]).expect("comment predicate frame");
    let row = std::collections::HashMap::from([("text".to_string(), AdapterValue::String("école".into())), ("value".to_string(), AdapterValue::Integer(7)), ("/*".to_string(), AdapterValue::Integer(7)), ("--".to_string(), AdapterValue::Integer(7))]);
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    for (source, expected) in [
        ("text /* ' */ MATCHES 'é%'", true),
        ("text /* ' */ MATCHES 'z%'", false),
        ("text /* outer /* ' */ ` */ MATCHES 'é%'", true),
        ("text -- ' ` MATCHES\n MATCHES 'é%'", true),
        ("text -- ' ` MATCHES\r\n MATCHES 'é%'", true),
        ("value IN [/* ] ' ` */ 1,7]", true),
        ("value IN [1, -- ] ' ` [\n 7]", true),
        ("value IN /* ] ' ` */ [1,7]", true),
        ("value IN -- ' ] `\n [1,7]", true),
        ("value IN /* ] */ [1,2]", false),
        ("value > 0 -- ' ` MATCHES [", true),
        ("'/* -- ` ]' = '/* -- ` ]'", true),
        ("value IN [\"/*\", \"--\"]", true),
        ("value IN [`/*`, `--`]", true),
        ("value / 1 == 7 AND -value < 0", true),
    ] {
        let expression = engine.parse_to_polars(source).expect("comment-bearing predicate parses");
        let native = frame.clone().lazy().select([expression.alias("result")]).collect_in_memory().expect("comment-bearing predicate evaluates");
        assert_eq!(native.column("result").expect("result").bool().expect("Boolean").get(0), Some(expected), "{source}");
        assert_eq!(adapter.validate_row(source, &row).expect("scalar comment-bearing predicate"), expected, "{source}");
    }
}

#[test]
fn unterminated_sql_block_comments_are_not_repaired_by_normalization() {
    use seaglass_sql::{adapters::{AdapterValue, ValidationAdapter}, engine::SqlEngine, ExpressionError};
    let row = std::collections::HashMap::from([("value".to_string(), AdapterValue::Integer(7))]);
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    for source in ["/*", "value > 0 /* ' ` ]", "value IN /* no end", "value IN [1, /* ]", "value /* outer /* inner */ > 0"] {
        assert!(matches!(engine.parse_expression(source), Err(ExpressionError::SyntaxError(_))), "native {source}");
        assert!(matches!(adapter.evaluate_expression(source, &row), Err(ExpressionError::SyntaxError(_))), "scalar {source}");
    }
}
