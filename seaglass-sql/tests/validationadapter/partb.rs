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

// --- BETWEEN ---

#[test]
fn validate_between() {
    let data = row(&[("age", seaglass_sql::adapters::AdapterValue::Integer(25))]);
    assert!(validate_row("age BETWEEN 18 AND 65", &data));
    assert!(!validate_row("age BETWEEN 30 AND 40", &data));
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

// --- Scalar functions ---
