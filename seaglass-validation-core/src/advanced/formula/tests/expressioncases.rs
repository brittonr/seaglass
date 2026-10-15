//! Expression and failure cases.

use super::*;

#[test]
fn fake_table_evaluates_null_predicates() {
    let table = FakeValidationTable::with_score_columns();
    let context = std::collections::HashMap::new();

    let is_not_null = super::super::ExpressionEvaluator::evaluate_with_table(
        &aggregate_expr(("is_not_null", "complete")),
        &table,
        &context,
    )
    .unwrap();
    let null_rate = super::super::ExpressionEvaluator::evaluate_with_table(
        &aggregate_expr(("null_rate", "score")),
        &table,
        &context,
    )
    .unwrap();

    assert_eq!(
        is_not_null,
        crate::definitions::ValidationValue::Boolean(true)
    );
    assert_eq!(
        null_rate,
        crate::definitions::ValidationValue::Float(EXPECTED_NULL_RATE)
    );
}

#[test]
fn fake_table_reports_missing_column() {
    let table = FakeValidationTable::with_score_columns();
    let context = std::collections::HashMap::new();

    let error = super::super::ExpressionEvaluator::evaluate_with_table(
        &aggregate_expr(("sum", "missing")),
        &table,
        &context,
    )
    .unwrap_err();

    assert!(error.to_string().contains("Column missing not found"));
}

#[test]
fn fake_table_reports_unsupported_type() {
    let table = FakeValidationTable::with_score_columns();
    let context = std::collections::HashMap::new();

    let error = super::super::ExpressionEvaluator::evaluate_with_table(
        &aggregate_expr(("min", "label")),
        &table,
        &context,
    )
    .unwrap_err();

    assert!(error.to_string().contains("Unsupported data type for min"));
}

#[test]
fn fake_table_reports_aggregate_failure() {
    let table = FakeValidationTable::with_aggregate_error("aggregate backend unavailable");
    let context = std::collections::HashMap::new();

    let error = super::super::ExpressionEvaluator::evaluate_with_table(
        &aggregate_expr(("sum", "score")),
        &table,
        &context,
    )
    .unwrap_err();

    assert!(error.to_string().contains("aggregate backend unavailable"));
}

#[test]
fn fake_table_reports_null_predicate_failure() {
    let table = FakeValidationTable::with_null_count_error("null predicate backend unavailable");
    let context = std::collections::HashMap::new();

    let error = super::super::ExpressionEvaluator::evaluate_with_table(
        &aggregate_expr(("is_not_null", "score")),
        &table,
        &context,
    )
    .unwrap_err();

    assert!(error
        .to_string()
        .contains("null predicate backend unavailable"));
}

#[test]
fn fake_table_reports_invalid_null_rate_facts() {
    let table = FakeValidationTable::with_impossible_null_count();
    let context = std::collections::HashMap::new();

    let error = super::super::ExpressionEvaluator::evaluate_with_table(
        &aggregate_expr(("null_rate", "score")),
        &table,
        &context,
    )
    .unwrap_err();

    assert!(error.to_string().contains("exceeds total row count"));
}

#[test]
fn fake_table_reports_malformed_function_argument() {
    let table = FakeValidationTable::with_score_columns();
    let context = std::collections::HashMap::new();
    let expr = crate::definitions::ValidationExpression::Function {
        name: "sum".to_string(),
        args: vec![crate::definitions::ValidationExpression::Literal(
            crate::definitions::ValidationValue::Integer(1),
        )],
    };

    let error = super::super::ExpressionEvaluator::evaluate_with_table(&expr, &table, &context)
        .unwrap_err();

    assert!(error
        .to_string()
        .contains("sum() argument must be a column name"));
}

#[test]
fn fake_table_reports_adapter_failure_on_column_lookup() {
    let table = FakeValidationTable::with_has_column_error("schema backend unavailable");
    let context = std::collections::HashMap::new();

    let error = super::super::ExpressionEvaluator::evaluate_with_table(
        &crate::definitions::ValidationExpression::Column("score".to_string()),
        &table,
        &context,
    )
    .unwrap_err();

    assert!(error.to_string().contains("schema backend unavailable"));
}
