//! Aggregate and null-policy cases.

use super::*;

#[test]
fn table_function_plan_extracts_backend_neutral_aggregate_facts() {
    let args = vec![crate::definitions::ValidationExpression::Column(
        "score".to_string(),
    )];

    let Ok(plan) =
        super::super::dispatch::TableFunctionPlan::from_call(super::super::FUNCTION_SUM, &args)
    else {
        panic!("valid aggregate function facts should plan successfully");
    };

    assert_eq!(
        plan,
        super::super::dispatch::TableFunctionPlan::Aggregate {
            column_name: "score",
            aggregate: crate::tabularfacts::ValidationAggregate::Sum,
        }
    );
}

#[test]
fn table_function_plan_normalizes_mean_alias() {
    let args = vec![crate::definitions::ValidationExpression::Column(
        "score".to_string(),
    )];

    let Ok(plan) =
        super::super::dispatch::TableFunctionPlan::from_call(super::super::FUNCTION_MEAN, &args)
    else {
        panic!("mean alias should plan as an aggregate");
    };

    assert_eq!(
        plan,
        super::super::dispatch::TableFunctionPlan::Aggregate {
            column_name: "score",
            aggregate: crate::tabularfacts::ValidationAggregate::Mean,
        }
    );
}

#[test]
fn table_function_plan_rejects_malformed_aggregate_argument() {
    let args = vec![crate::definitions::ValidationExpression::Literal(
        crate::definitions::ValidationValue::Integer(1),
    )];

    let Err(error) =
        super::super::dispatch::TableFunctionPlan::from_call(super::super::FUNCTION_SUM, &args)
    else {
        panic!("malformed aggregate argument should fail before adapter execution");
    };

    assert!(error
        .to_string()
        .contains("sum() argument must be a column name"));
}

#[test]
fn table_function_plan_rejects_unknown_function_before_adapter_execution() {
    let Err(error) = super::super::dispatch::TableFunctionPlan::from_call("median", &[]) else {
        panic!("unknown function should fail before adapter execution");
    };

    assert!(error.to_string().contains("Unknown function: median"));
}

#[test]
fn fake_table_evaluates_valid_aggregate_expression() {
    let table = FakeValidationTable::with_score_columns();
    let context = std::collections::HashMap::new();
    let expr = crate::definitions::ValidationExpression::BinaryOp {
        left: Box::new(aggregate_expr(("sum", "score"))),
        operator: ">".to_string(),
        right: Box::new(literal_float(SCORE_THRESHOLD)),
    };

    let result =
        super::super::ExpressionEvaluator::evaluate_with_table(&expr, &table, &context).unwrap();
    let count = super::super::ExpressionEvaluator::evaluate_with_table(
        &crate::definitions::ValidationExpression::Function {
            name: "count".to_string(),
            args: Vec::new(),
        },
        &table,
        &context,
    )
    .unwrap();

    assert_eq!(result, crate::definitions::ValidationValue::Boolean(true));
    assert_eq!(
        count,
        crate::definitions::ValidationValue::Integer(SCORE_ROW_COUNT_I64)
    );
}
