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

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn must_err<T, E>(result: Result<T, E>, context: &str) -> E {
    match result {
        Err(error) => error,
        Ok(_) => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

fn row(
    pairs: &[(&str, seaglass_sql::adapters::AdapterValue)],
) -> std::collections::HashMap<String, seaglass_sql::adapters::AdapterValue> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect()
}

fn validate_row(
    sql: &str,
    data: &std::collections::HashMap<String, seaglass_sql::adapters::AdapterValue>,
) -> bool {
    must_ok(
        seaglass_sql::adapters::ValidationAdapter::new().validate_row(sql, data),
        "validate row expression",
    )
}

fn evaluate_expression(
    sql: &str,
    data: &std::collections::HashMap<String, seaglass_sql::adapters::AdapterValue>,
) -> seaglass_sql::adapters::AdapterValue {
    must_ok(
        seaglass_sql::adapters::ValidationAdapter::new().evaluate_expression(sql, data),
        "evaluate validation expression",
    )
}

fn validate_row_with_context(
    sql: &str,
    data: &std::collections::HashMap<String, seaglass_sql::adapters::AdapterValue>,
    context: &seaglass_sql::adapters::ValidationContext,
) -> bool {
    must_ok(
        seaglass_sql::adapters::ValidationAdapter::new()
            .validate_row_with_context(sql, data, context),
        "validate row expression with context",
    )
}

fn nested_boolean_expression(depth: u32) -> sqlparser::ast::Expr {
    let mut expr = sqlparser::ast::Expr::BinaryOp {
        left: Box::new(sqlparser::ast::Expr::Identifier("age".into())),
        op: sqlparser::ast::BinaryOperator::Gt,
        right: Box::new(sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(
            "0".to_string(),
            false,
        ))),
    };

    for _ in 0..depth {
        expr = sqlparser::ast::Expr::Nested(Box::new(expr));
    }

    expr
}

// --- Basic comparisons ---

#[test]
fn validate_simple_equality_true() {
    let data = row(&[(
        "status",
        seaglass_sql::adapters::AdapterValue::String("active".into()),
    )]);
    assert!(validate_row("status = 'active'", &data));
}

#[test]
fn validate_simple_equality_false() {
    let data = row(&[(
        "status",
        seaglass_sql::adapters::AdapterValue::String("inactive".into()),
    )]);
    assert!(!validate_row("status = 'active'", &data));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn validate_numeric_comparison() {
    let data = row(&[("age", seaglass_sql::adapters::AdapterValue::Integer(25))]);
    assert!(validate_row("age > 18", &data));
    assert!(!validate_row("age > 30", &data));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn validate_float_comparison() {
    let data = row(&[("price", seaglass_sql::adapters::AdapterValue::Float(9.99))]);
    assert!(validate_row("price < 10.0", &data));
}

#[test]
fn scalar_float_comparisons_follow_exact_total_ordering() {
    use seaglass_sql::adapters::AdapterValue::{Boolean, Float, Integer};
    use std::cmp::Ordering::{Equal, Greater, Less};
    for (left, right, order) in [
        (Float(0.0), Float(1e-17), Less),
        (Float(1e-17), Float(0.0), Greater),
        (Float(-1e-17), Float(0.0), Less),
        (Float(0.0), Float(f64::from_bits(1)), Less),
        (Float(1.0), Float(1.0 + f64::EPSILON), Less),
        (Float(-0.0), Float(0.0), Equal),
        (Float(f64::INFINITY), Float(f64::INFINITY), Equal),
        (Float(f64::NEG_INFINITY), Float(f64::NEG_INFINITY), Equal),
        (Float(f64::INFINITY), Float(3.0), Greater),
        (Float(f64::NAN), Float(3.0), Greater),
        (Float(3.0), Float(f64::NAN), Less),
        (Float(f64::NAN), Float(f64::NAN), Equal),
        (Float(f64::NAN), Float(f64::from_bits(0xfff8_0000_0000_1234)), Equal),
        (Float(f64::from_bits(0xfff8_0000_0000_1234)), Float(3.0), Greater),
        (Float(f64::NEG_INFINITY), Float(f64::NAN), Less),
        (Integer(0), Float(1e-17), Less),
        (Float(1e-17), Integer(0), Greater),
        (Integer(0), Float(f64::NAN), Less),
        (Float(f64::NAN), Integer(0), Greater),
        (Integer(2), Float(2.0), Equal),
    ] {
        let data = row(&[("lhs", left), ("rhs", right)]);
        for (operator, expected) in [
            ("=", order == Equal), ("<>", order != Equal),
            ("<", order == Less), ("<=", order != Greater),
            (">", order == Greater), (">=", order != Less),
        ] {
            let expression = format!("lhs {operator} rhs");
            assert_eq!(evaluate_expression(&expression, &data), Boolean(expected), "{expression}: {data:?}");
        }
    }
}

#[test]
fn float_predicates_and_simple_case_use_exact_comparison() {
    use seaglass_sql::adapters::AdapterValue::{Boolean, Float};
    let data = row(&[
        ("tiny", Float(1e-17)), ("nan0", Float(f64::NAN)),
        ("nan1", Float(f64::from_bits(0xfff8_0000_0000_1234))),
    ]);
    for (expression, expected) in [
        ("tiny IN (0.0)", false), ("tiny NOT IN (0.0)", true),
        ("tiny BETWEEN 0.0 AND 0.0", false), ("tiny NOT BETWEEN 0.0 AND 0.0", true),
        ("CASE tiny WHEN 0.0 THEN TRUE ELSE FALSE END", false),
        ("nan0 IN (nan1)", true), ("nan0 NOT IN (nan1)", false),
        ("nan0 BETWEEN 0.0 AND nan1", true),
        ("CASE nan0 WHEN nan1 THEN TRUE ELSE FALSE END", true),
    ] {
        assert_eq!(evaluate_expression(expression, &data), Boolean(expected), "{expression}");
    }
}

// --- Logical operators ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn validate_and() {
    let data = row(&[
        ("age", seaglass_sql::adapters::AdapterValue::Integer(25)),
        ("score", seaglass_sql::adapters::AdapterValue::Integer(90)),
    ]);
    assert!(validate_row("age > 18 AND score > 80", &data));
    assert!(!validate_row("age > 18 AND score > 95", &data));
}
