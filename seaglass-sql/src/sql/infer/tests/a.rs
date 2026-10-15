use super::*;
use crate::engine::SqlEngine;

type HashMap<K, V> = std::collections::HashMap<K, V>;

/// Parse an expression and type-check it against the given schema.
fn check_expr(sql: &str, schema: &Schema) -> Result<ExprType, TypeError> {
    let engine = crate::engine::create_engine();
    let parsed = engine.parse_expression(sql).expect("should parse");
    check(parsed.as_sqlparser_expr(), schema)
}

fn sample_schema() -> Schema {
    HashMap::from([
        ("price".to_string(), ExprType::Float),
        ("quantity".to_string(), ExprType::Integer),
        ("name".to_string(), ExprType::String),
        ("active".to_string(), ExprType::Boolean),
        ("age".to_string(), ExprType::Integer),
        ("first_name".to_string(), ExprType::String),
        ("last_name".to_string(), ExprType::String),
    ])
}

// ── Literals ─────────────────────────────────────────────────────────

#[test]
fn literal_integer() {
    assert_eq!(
        check_expr("42", &HashMap::new()).unwrap(),
        ExprType::Integer
    );
}

#[test]
fn literal_float() {
    assert_eq!(
        check_expr("3.14", &HashMap::new()).unwrap(),
        ExprType::Float
    );
}

#[test]
fn literal_string() {
    assert_eq!(
        check_expr("'hello'", &HashMap::new()).unwrap(),
        ExprType::String
    );
}

#[test]
fn literal_boolean_true() {
    assert_eq!(
        check_expr("TRUE", &HashMap::new()).unwrap(),
        ExprType::Boolean
    );
}

#[test]
fn literal_null() {
    assert_eq!(check_expr("NULL", &HashMap::new()).unwrap(), ExprType::Null);
}

// ── Column references ────────────────────────────────────────────────

#[test]
fn column_known() {
    let s = sample_schema();
    assert_eq!(check_expr("price", &s).unwrap(), ExprType::Float);
    assert_eq!(check_expr("name", &s).unwrap(), ExprType::String);
    assert_eq!(check_expr("active", &s).unwrap(), ExprType::Boolean);
}

#[test]
fn column_unknown_returns_unknown() {
    assert_eq!(
        check_expr("nonexistent", &HashMap::new()).unwrap(),
        ExprType::Unknown
    );
}

// ── Arithmetic ───────────────────────────────────────────────────────

#[test]
fn arithmetic_int_int() {
    let s = sample_schema();
    assert_eq!(check_expr("quantity * age", &s).unwrap(), ExprType::Integer);
}

#[test]
fn arithmetic_float_int_promotion() {
    let s = sample_schema();
    assert_eq!(check_expr("price * quantity", &s).unwrap(), ExprType::Float);
}

#[test]
fn arithmetic_string_error() {
    let s = sample_schema();
    let err = check_expr("name + age", &s).unwrap_err();
    assert!(
        err.message.contains("name"),
        "error should mention column: {err}"
    );
    assert!(
        err.message.contains("String"),
        "error should mention type: {err}"
    );
    assert!(err.suggestion.is_some(), "should suggest a cast");
}

#[test]
fn arithmetic_with_literal() {
    let s = sample_schema();
    assert_eq!(check_expr("price * 1.08", &s).unwrap(), ExprType::Float);
}

// ── Comparison ───────────────────────────────────────────────────────

#[test]
fn comparison_same_type() {
    let s = sample_schema();
    assert_eq!(check_expr("age > 18", &s).unwrap(), ExprType::Boolean);
}

#[test]
fn comparison_incompatible_types() {
    let s = sample_schema();
    let err = check_expr("name > 18", &s).unwrap_err();
    assert!(err.message.contains("compare"), "error: {err}");
}

// ── Logical ──────────────────────────────────────────────────────────

#[test]
fn logical_boolean_and() {
    let s = sample_schema();
    assert_eq!(
        check_expr("active AND age > 18", &s).unwrap(),
        ExprType::Boolean
    );
}

#[test]
fn logical_string_and_error() {
    let s = sample_schema();
    let err = check_expr("name AND active", &s).unwrap_err();
    assert!(err.message.contains("Boolean"), "error: {err}");
}

// ── String functions ─────────────────────────────────────────────────
