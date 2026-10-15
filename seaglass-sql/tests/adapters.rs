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
