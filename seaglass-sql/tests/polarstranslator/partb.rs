#[test]
fn translate_identifier() {
    let result = translated_sample("x");
    assert_eq!(column_i64(&result, "x"), Some(10));
}

// --- Values ---

#[test]
fn translate_integer_literal() {
    let result = translated_sample("42");
    let val = first_i32(&result);
    assert_eq!(val, 42);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_float_literal() {
    let result = translated_sample("3.14");
    let val = first_f64(&result);
    assert!((val - 3.14).abs() < 0.001);
}

#[test]
fn translate_string_literal() {
    let result = translated_sample("'hello'");
    let val = first_string(&result);
    assert_eq!(val, "hello");
}

#[test]
fn translate_boolean_literal() {
    let result = translated_sample("true");
    let is_true = first_bool(&result);
    assert!(is_true);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_null_literal() {
    let result = translated_sample("NULL");
    assert!(result.columns()[0].null_count() > 0);
}

// --- Binary ops ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_addition() {
    let result = translated_sample("x + y");
    let val = first_i64(&result);
    assert_eq!(val, 13);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_subtraction() {
    let result = translated_sample("x - y");
    let val = first_i64(&result);
    assert_eq!(val, 7);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_multiplication() {
    let result = translated_sample("x * y");
    let val = first_i64(&result);
    assert_eq!(val, 30);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_division() {
    let result = translated_sample("x / y");
    let val = first_i64(&result);
    assert_eq!(val, 3); // integer division
}

#[test]
fn translate_comparison_eq() {
    let result = translated_sample("x = 10");
    assert!(first_bool(&result));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_comparison_neq() {
    let result = translated_sample("x != 10");
    assert!(!first_bool(&result));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_logical_and() {
    let result = translated_sample("x > 5 AND y < 10");
    assert!(first_bool(&result));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_logical_or() {
    let result = translated_sample("x > 100 OR y < 10");
    assert!(first_bool(&result));
}

// --- Unary ops ---
