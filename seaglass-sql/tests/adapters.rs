#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const ANALYSIS_EXPRESSION: &str = "status == 'active' AND amount > tax";
const NORMALIZED_ANALYSIS_EXPRESSION: &str = "status = 'active' AND amount > tax";
const FIRST_ANALYSIS_COLUMN: &str = "amount";
const SECOND_ANALYSIS_COLUMN: &str = "status";
const THIRD_ANALYSIS_COLUMN: &str = "tax";
const MALFORMED_ANALYSIS_EXPRESSION: &str = ">>> invalid <<<";

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

// --- WhereClauseAdapter ---

#[test]
fn where_clause_simple_comparison() {
    let adapter = seaglass_sql::WhereClauseAdapter::new();
    let expr = must_ok(
        adapter.parse_condition("age > 18"),
        "parse simple comparison",
    );
    // Should produce a valid Polars expression
    let _ = format!("{expr:?}");
}

#[test]
fn where_clause_empty_returns_true_literal() {
    let adapter = seaglass_sql::WhereClauseAdapter::new();
    let expr = must_ok(adapter.parse_condition(""), "parse empty condition");
    let debug = format!("{expr:?}");
    assert!(debug.contains("true"));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn where_clause_extract_columns() {
    let adapter = seaglass_sql::WhereClauseAdapter::new();
    let cols = must_ok(
        adapter.extract_columns("age > 18 AND name = 'Bob'"),
        "extract columns from populated condition",
    );
    assert!(cols.contains(&"age".to_string()));
    assert!(cols.contains(&"name".to_string()));
}

#[test]
fn where_clause_extract_columns_empty() {
    let adapter = seaglass_sql::WhereClauseAdapter::new();
    let cols = must_ok(
        adapter.extract_columns(""),
        "extract columns from empty condition",
    );
    assert!(cols.is_empty());
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn where_clause_validate_valid() {
    let adapter = seaglass_sql::WhereClauseAdapter::new();
    assert!(adapter.validate("price > 0").is_ok());
}

#[test]
fn where_clause_validate_invalid() {
    let adapter = seaglass_sql::WhereClauseAdapter::new();
    assert!(adapter.validate(">>> invalid <<<").is_err());
}

// --- ExpressionAdapter ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn expression_adapter_parse_basic() {
    let adapter = seaglass_sql::ExpressionAdapter::new();
    let expr = adapter.parse("price * quantity");
    assert!(expr.is_ok());
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn expression_adapter_parse_to_polars() {
    let adapter = seaglass_sql::ExpressionAdapter::new();
    let polars_expr = adapter.parse_to_polars("amount + tax");
    assert!(polars_expr.is_ok());
}

#[test]
fn expression_adapter_analyze_returns_backend_neutral_facts() {
    let adapter = seaglass_sql::ExpressionAdapter::new();
    let facts = must_ok(
        adapter.analyze(ANALYSIS_EXPRESSION),
        "analyze expression before backend translation",
    );

    assert_eq!(facts.normalized_sql(), NORMALIZED_ANALYSIS_EXPRESSION);
    assert_eq!(
        facts.columns(),
        &[
            FIRST_ANALYSIS_COLUMN.to_string(),
            SECOND_ANALYSIS_COLUMN.to_string(),
            THIRD_ANALYSIS_COLUMN.to_string(),
        ]
    );
}

#[test]
fn expression_adapter_analyze_rejects_malformed_sql() {
    let adapter = seaglass_sql::ExpressionAdapter::new();
    let error = match adapter.analyze(MALFORMED_ANALYSIS_EXPRESSION) {
        Ok(facts) => {
            assert!(false, "malformed SQL should not produce facts: {facts:?}");
            std::process::abort();
        }
        Err(error) => error,
    };

    assert!(
        matches!(
            error,
            seaglass_sql::ExpressionError::SyntaxError(_)
                | seaglass_sql::ExpressionError::BoundaryViolation(_)
        ),
        "malformed SQL should return a structured parser/boundary error: {error:?}"
    );
}

#[test]
fn expression_adapter_extract_columns() {
    let adapter = seaglass_sql::ExpressionAdapter::new();
    let expr = must_ok(
        adapter.parse("price + tax"),
        "parse expression for column extraction",
    );
    let cols = adapter.extract_columns(&expr);
    assert!(cols.contains(&"price".to_string()));
    assert!(cols.contains(&"tax".to_string()));
}

#[test]
fn predicate_dependencies_include_truth_null_safe_and_ilike_operands() {
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    for predicate in ["IS TRUE", "IS NOT TRUE", "IS FALSE", "IS NOT FALSE", "IS UNKNOWN", "IS NOT UNKNOWN"] {
        let source = format!("account.flag {predicate}");
        assert_eq!(must_ok(engine.extract_columns(&source), "truth predicate dependencies"), vec!["flag".to_string()], "{source}");
    }
    for (source, expected) in [
        ("lhs IS DISTINCT FROM rhs", vec!["lhs", "rhs"]),
        ("(lhs + offset) IS NOT DISTINCT FROM COALESCE(rhs, fallback)", vec!["lhs", "offset", "rhs", "fallback"]),
        ("customer ILIKE pattern", vec!["customer", "pattern"]),
        ("NOT (customer ILIKE pattern) OR (flag IS NOT UNKNOWN AND lhs IS NOT DISTINCT FROM rhs)", vec!["customer", "pattern", "flag", "lhs", "rhs"]),
        ("lhs IS DISTINCT FROM lhs", vec!["lhs", "lhs"]),
        ("'constant' ILIKE 'pattern'", vec![]),
    ] {
        let columns = must_ok(engine.extract_columns(source), "predicate dependencies");
        assert_eq!(columns.iter().map(String::as_str).collect::<Vec<_>>(), expected, "{source}");
    }
}

#[test]
fn ordered_function_dependencies_include_window_keys_and_aggregate_operands() {
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    for (source, expected) in [
        ("ROW_NUMBER() OVER (PARTITION BY team ORDER BY seq)", vec!["team", "seq"]),
        ("FIRST_VALUE(COALESCE(value, fallback)) OVER (PARTITION BY team, region ORDER BY seq + tie)", vec!["value", "fallback", "team", "region", "seq", "tie"]),
        ("SUM(amount) OVER (PARTITION BY amount ORDER BY amount)", vec!["amount", "amount", "amount"]),
        ("ARRAY_AGG(value)", vec!["value"]),
        ("ARRAY_AGG(value ORDER BY priority LIMIT cap)", vec!["value", "priority", "cap"]),
        ("STRING_AGG(label, ',' ORDER BY priority)", vec!["label", "priority"]),
        ("ROW_NUMBER() OVER (ORDER BY 1)", vec![]),
    ] {
        let columns = must_ok(engine.extract_columns(source), "ordered function dependencies");
        assert_eq!(columns.iter().map(String::as_str).collect::<Vec<_>>(), expected, "{source}");
    }
}

#[test]
fn special_syntax_dependencies_include_every_operand() {
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    for (source, expected) in [
        ("TRY_CAST(t.code AS BIGINT)", vec!["code"]),
        ("EXTRACT(YEAR FROM created)", vec!["created"]),
        ("CEIL(amount) + FLOOR(fee)", vec!["amount", "fee"]),
        ("SUBSTRING(name FROM start FOR len)", vec!["name", "start", "len"]),
        ("SUBSTRING(name FROM 2)", vec!["name"]),
        ("TRIM(BOTH pad FROM name)", vec!["name", "pad"]),
        ("TRIM(name)", vec!["name"]),
        ("POSITION(needle IN name)", vec!["needle", "name"]),
        ("UPPER(TRIM(name)) = LOWER(SUBSTRING(alias FROM 1 FOR len))", vec!["name", "alias", "len"]),
        ("EXTRACT(YEAR FROM DATE '2024-01-02')", vec![]),
    ] {
        let columns = must_ok(engine.extract_columns(source), "special syntax dependencies");
        assert_eq!(columns.iter().map(String::as_str).collect::<Vec<_>>(), expected, "{source}");
    }
}

#[test]
fn container_access_and_quantified_dependencies_include_every_operand() {
    use seaglass_sql::engine::SqlEngine;
    let engine = seaglass_sql::engine::create_engine();
    for (source, expected) in [
        ("(a, t.b) = (1, c)", vec!["a", "b", "c"]),
        ("ARRAY[a, b + 1]", vec!["a", "b"]),
        ("tags[idx]", vec!["tags", "idx"]),
        ("a = ANY(choices)", vec!["a", "choices"]),
        ("a > ALL(limits)", vec!["a", "limits"]),
        ("payload -> key", vec!["payload", "key"]),
        ("(1, 2) = (1, 2)", vec![]),
    ] {
        let columns = must_ok(engine.extract_columns(source), "container dependencies");
        assert_eq!(columns.iter().map(String::as_str).collect::<Vec<_>>(), expected, "{source}");
    }
}
