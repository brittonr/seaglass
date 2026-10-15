#[test]
fn evaluate_length_function() {
    let data = row(&[(
        "name",
        seaglass_sql::adapters::AdapterValue::String("Alice".into()),
    )]);
    let result = evaluate_expression("LENGTH(name)", &data);
    assert_eq!(result, seaglass_sql::adapters::AdapterValue::Integer(5));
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
