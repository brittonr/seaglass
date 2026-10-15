#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_validation::advanced::expression_evaluator::{
    ExpressionEvaluator, MAX_VALIDATION_EXPRESSION_DEPTH,
};
use seaglass_validation::advanced::validation_types::{
    AdvancedValidationError, ValidationExpression, ValidationValue,
};
use std::collections::HashMap;

fn test_df() -> DataFrame {
    dataframe_ok(df!(
        "age" => [25i64, 30, 35, 40],
        "score" => [80.0f64, 90.0, 70.0, 85.0],
        "name" => ["Alice", "Bob", "Charlie", "Diana"]
    ))
}

fn empty_ctx() -> HashMap<String, ValidationValue> {
    HashMap::new()
}

fn col_expr(name: &str) -> ValidationExpression {
    ValidationExpression::Column(name.to_string())
}

fn lit_int(v: i64) -> ValidationExpression {
    ValidationExpression::Literal(ValidationValue::Integer(v))
}

fn lit_float(v: f64) -> ValidationExpression {
    ValidationExpression::Literal(ValidationValue::Float(v))
}

fn lit_bool(v: bool) -> ValidationExpression {
    ValidationExpression::Literal(ValidationValue::Boolean(v))
}

fn func(name: &str, args: Vec<ValidationExpression>) -> ValidationExpression {
    ValidationExpression::Function {
        name: name.to_string(),
        args,
    }
}

fn binop(
    left: ValidationExpression,
    op: &str,
    right: ValidationExpression,
) -> ValidationExpression {
    ValidationExpression::BinaryOp {
        left: Box::new(left),
        operator: op.to_string(),
        right: Box::new(right),
    }
}

fn unop(op: &str, operand: ValidationExpression) -> ValidationExpression {
    ValidationExpression::UnaryOp {
        operator: op.to_string(),
        operand: Box::new(operand),
    }
}

fn dataframe_ok(result: PolarsResult<DataFrame>) -> DataFrame {
    assert!(result.is_ok());
    if let Ok(dataframe) = result {
        dataframe
    } else {
        DataFrame::empty()
    }
}

fn evaluate_ok(
    expr: &ValidationExpression,
    dataframe: &DataFrame,
    context: &HashMap<String, ValidationValue>,
) -> ValidationValue {
    let result = ExpressionEvaluator::evaluate(expr, dataframe, context);
    assert!(result.is_ok());
    if let Ok(value) = result {
        value
    } else {
        ValidationValue::Boolean(false)
    }
}

struct FloatExpectation {
    expected: f64,
    tolerance: f64,
}

fn assert_float_value(result: ValidationValue, expectation: FloatExpectation) {
    let is_float = matches!(&result, ValidationValue::Float(_));
    assert!(is_float);
    if let ValidationValue::Float(value) = result {
        assert!((value - expectation.expected).abs() < expectation.tolerance);
    }
}

fn nested_not_expr(depth: u32) -> ValidationExpression {
    let mut expr = lit_bool(depth.is_multiple_of(2));
    for _ in 0..depth {
        expr = unop("NOT", expr);
    }
    expr
}

// --- Literal evaluation ---

#[test]
fn eval_literal_integer() {
    let df = test_df();
    let result = evaluate_ok(&lit_int(42), &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Integer(42));
}

#[test]
fn eval_literal_float() {
    let df = test_df();
    let result = evaluate_ok(&lit_float(2.78), &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Float(2.78));
}

#[test]
fn eval_literal_bool() {
    let df = test_df();
    let result = evaluate_ok(&lit_bool(true), &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true));
}

// --- Column evaluation ---

#[test]
fn eval_bare_column_exists_fails_closed() {
    let df = test_df();
    let result = ExpressionEvaluator::evaluate(&col_expr("age"), &df, &empty_ctx());

    assert!(result.is_err());
    if let Err(error) = result {
        assert!(error
            .to_string()
            .contains("only supported as a function argument"));
    }
}

#[test]
fn eval_column_missing_no_context_errors() {
    let df = test_df();
    let result = ExpressionEvaluator::evaluate(&col_expr("nonexistent"), &df, &empty_ctx());
    assert!(result.is_err());
}

#[test]
fn eval_column_fallback_to_context() {
    let df = test_df();
    let mut ctx = HashMap::new();
    ctx.insert("threshold".to_string(), ValidationValue::Integer(100));
    let result = evaluate_ok(&col_expr("threshold"), &df, &ctx);
    assert_eq!(result, ValidationValue::Integer(100));
}

// --- Function evaluation ---

#[test]
fn eval_count() {
    let df = test_df();
    let result = evaluate_ok(&func("count", vec![]), &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Integer(4));
}

#[test]
fn eval_sum() {
    let df = test_df();
    let result = evaluate_ok(&func("sum", vec![col_expr("score")]), &df, &empty_ctx());
    assert_float_value(
        result,
        FloatExpectation {
            expected: 325.0,
            tolerance: 0.01,
        },
    ); // 80+90+70+85
}

#[test]
fn eval_avg() {
    let df = test_df();
    let result = evaluate_ok(&func("avg", vec![col_expr("score")]), &df, &empty_ctx());
    assert_float_value(
        result,
        FloatExpectation {
            expected: 81.25,
            tolerance: 0.01,
        },
    ); // 325/4
}

#[test]
fn eval_mean_alias() {
    let df = test_df();
    let result = evaluate_ok(&func("mean", vec![col_expr("score")]), &df, &empty_ctx());
    assert_float_value(
        result,
        FloatExpectation {
            expected: 81.25,
            tolerance: 0.01,
        },
    );
}

#[test]
fn eval_max_float() {
    let df = test_df();
    let result = evaluate_ok(&func("max", vec![col_expr("score")]), &df, &empty_ctx());
    assert_float_value(
        result,
        FloatExpectation {
            expected: 90.0,
            tolerance: 0.01,
        },
    );
}

#[test]
fn eval_min_float() {
    let df = test_df();
    let result = evaluate_ok(&func("min", vec![col_expr("score")]), &df, &empty_ctx());
    assert_float_value(
        result,
        FloatExpectation {
            expected: 70.0,
            tolerance: 0.01,
        },
    );
}

#[test]
fn eval_max_int() {
    let df = test_df();
    let result = evaluate_ok(&func("max", vec![col_expr("age")]), &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Integer(40));
}

#[test]
fn eval_min_int() {
    let df = test_df();
    let result = evaluate_ok(&func("min", vec![col_expr("age")]), &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Integer(25));
}

#[test]
fn eval_is_not_null_no_nulls() {
    let df = test_df();
    let result = evaluate_ok(
        &func("is_not_null", vec![col_expr("age")]),
        &df,
        &empty_ctx(),
    );
    assert_eq!(result, ValidationValue::Boolean(true));
}

#[test]
fn eval_is_not_null_with_nulls() {
    let df = dataframe_ok(df!("x" => [Some(1i64), None, Some(3)]));
    let result = evaluate_ok(&func("is_not_null", vec![col_expr("x")]), &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(false));
}

#[test]
fn eval_null_rate_no_nulls() {
    let df = test_df();
    let result = evaluate_ok(&func("null_rate", vec![col_expr("age")]), &df, &empty_ctx());
    assert_float_value(
        result,
        FloatExpectation {
            expected: 0.0,
            tolerance: f64::EPSILON,
        },
    );
}

#[test]
fn eval_null_rate_half_null() {
    let df = dataframe_ok(df!("x" => [Some(1i64), None, Some(3), None]));
    let result = evaluate_ok(&func("null_rate", vec![col_expr("x")]), &df, &empty_ctx());
    assert_float_value(
        result,
        FloatExpectation {
            expected: 0.5,
            tolerance: f64::EPSILON,
        },
    );
}

#[test]
fn eval_unknown_function_errors() {
    let df = test_df();
    let result = ExpressionEvaluator::evaluate(&func("foobar", vec![]), &df, &empty_ctx());
    assert!(result.is_err());
}

#[test]
fn eval_function_missing_arg_errors() {
    let df = test_df();
    let result = ExpressionEvaluator::evaluate(&func("sum", vec![]), &df, &empty_ctx());
    assert!(result.is_err());
}

// --- Binary operations ---

#[test]
fn eval_equality() {
    let df = test_df();
    let expr = binop(lit_int(5), "==", lit_int(5));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true));
}

#[test]
fn eval_inequality() {
    let df = test_df();
    let expr = binop(lit_int(5), "!=", lit_int(3));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true));
}

#[test]
fn eval_greater_than_int() {
    let df = test_df();
    let expr = binop(lit_int(10), ">", lit_int(5));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true));
}

#[test]
fn eval_less_than_float() {
    let df = test_df();
    let expr = binop(lit_float(1.0), "<", lit_float(2.0));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true));
}

#[test]
fn eval_and_true() {
    let df = test_df();
    let expr = binop(lit_bool(true), "AND", lit_bool(true));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true));
}

#[test]
fn eval_and_false() {
    let df = test_df();
    let expr = binop(lit_bool(true), "AND", lit_bool(false));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(false));
}

#[test]
fn eval_or() {
    let df = test_df();
    let expr = binop(lit_bool(false), "OR", lit_bool(true));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true));
}

#[test]
fn eval_and_non_bool_errors() {
    let df = test_df();
    let expr = binop(lit_int(1), "AND", lit_int(2));
    assert!(ExpressionEvaluator::evaluate(&expr, &df, &empty_ctx()).is_err());
}

#[test]
fn eval_unknown_operator_errors() {
    let df = test_df();
    let expr = binop(lit_int(1), "XOR", lit_int(2));
    assert!(ExpressionEvaluator::evaluate(&expr, &df, &empty_ctx()).is_err());
}

// --- Unary operations ---

#[test]
fn eval_not() {
    let df = test_df();
    let expr = unop("NOT", lit_bool(false));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true));
}

#[test]
fn eval_negate_int() {
    let df = test_df();
    let expr = unop("-", lit_int(42));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Integer(-42));
}

#[test]
fn eval_negate_float() {
    let df = test_df();
    let expr = unop("-", lit_float(2.78));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Float(-2.78));
}

#[test]
fn eval_not_non_bool_errors() {
    let df = test_df();
    let expr = unop("NOT", lit_int(1));
    assert!(ExpressionEvaluator::evaluate(&expr, &df, &empty_ctx()).is_err());
}

// --- Conditional ---

#[test]
fn eval_conditional_true_branch() {
    let df = test_df();
    let expr = ValidationExpression::Conditional {
        condition: Box::new(lit_bool(true)),
        if_true: Box::new(lit_int(1)),
        if_false: Box::new(lit_int(2)),
    };
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Integer(1));
}

#[test]
fn eval_conditional_false_branch() {
    let df = test_df();
    let expr = ValidationExpression::Conditional {
        condition: Box::new(lit_bool(false)),
        if_true: Box::new(lit_int(1)),
        if_false: Box::new(lit_int(2)),
    };
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Integer(2));
}

#[test]
fn eval_conditional_non_bool_condition_errors() {
    let df = test_df();
    let expr = ValidationExpression::Conditional {
        condition: Box::new(lit_int(1)),
        if_true: Box::new(lit_int(1)),
        if_false: Box::new(lit_int(2)),
    };
    assert!(ExpressionEvaluator::evaluate(&expr, &df, &empty_ctx()).is_err());
}

// --- Composed expressions ---

#[test]
fn eval_count_greater_than_threshold() {
    let df = test_df();
    let expr = binop(func("count", vec![]), ">", lit_int(2));
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true)); // 4 > 2
}

#[test]
fn eval_null_rate_below_limit() {
    let df = test_df();
    let expr = binop(
        func("null_rate", vec![col_expr("age")]),
        "<",
        lit_float(0.1),
    );
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true)); // 0.0 < 0.1
}

#[test]
fn eval_nested_expression_at_limit() {
    let df = test_df();
    let expr = nested_not_expr(MAX_VALIDATION_EXPRESSION_DEPTH);
    let result = evaluate_ok(&expr, &df, &empty_ctx());
    assert_eq!(result, ValidationValue::Boolean(true));
}

#[test]
fn eval_nested_expression_over_limit_errors() {
    let df = test_df();
    let expr = nested_not_expr(MAX_VALIDATION_EXPRESSION_DEPTH.saturating_add(1_u32));
    let result = ExpressionEvaluator::evaluate(&expr, &df, &empty_ctx());
    assert!(matches!(
        result,
        Err(AdvancedValidationError::ExpressionDepthExceeded(
            MAX_VALIDATION_EXPRESSION_DEPTH
        ))
    ));
}
