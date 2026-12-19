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
fn scientific_literals_without_decimal_points_are_floats() {
    let schema = HashMap::new();
    for expression in ["1e3", "1E3", "1e-3", "1E+3", "-1e3", "+(1E-3)"] {
        assert_eq!(check_expr(expression, &schema).expect("scientific literal"), ExprType::Float, "{expression}");
    }
}

#[test]
fn scientific_literals_promote_composite_numeric_results() {
    let schema = sample_schema();
    for expression in [
        "quantity + 1e-3",
        "CASE WHEN active THEN 1e-3 ELSE quantity END",
        "ABS(1E+3)",
        "COALESCE(NULL, 1e-3, quantity)",
    ] {
        assert_eq!(check_expr(expression, &schema).expect("scientific numeric expression"), ExprType::Float, "{expression}");
    }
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

#[test]
fn typed_literals_infer_declared_temporal_and_character_types() {
    let schema = HashMap::new();
    for (expression, expected) in [
        ("DATE '2024-01-02'", ExprType::Date),
        ("TIMESTAMP '2024-01-02 03:04:05.123'", ExprType::DateTime),
        ("CHAR(3) 'ab'", ExprType::String),
        ("VARCHAR(2) 'abcd'", ExprType::String),
    ] {
        assert_eq!(check_expr(expression, &schema).expect("typed literal"), expected, "{expression}");
    }
}

#[test]
fn typed_literal_types_propagate_and_reject_invalid_operations() {
    let schema = sample_schema();
    for (expression, expected) in [
        ("COALESCE(NULL, DATE '2024-01-02')", ExprType::Date),
        ("CASE WHEN active THEN DATE '2024-01-02' ELSE TIMESTAMP '2024-01-02 03:04:05' END", ExprType::DateTime),
        ("CASE WHEN active THEN CHAR(3) 'ab' ELSE VARCHAR(4) 'xy' END", ExprType::String),
        ("DATE '2024-01-02' = TIMESTAMP '2024-01-02 03:04:05'", ExprType::Boolean),
    ] {
        assert_eq!(check_expr(expression, &schema).expect("typed literal expression"), expected, "{expression}");
    }
    for expression in [
        "DATE '2024-01-02' AND active",
        "DATE '2024-01-02' LIKE '2024%'",
        "name LIKE DATE '2024-01-02'",
        "CASE DATE '2024-01-02' WHEN quantity THEN 1 ELSE 0 END",
        "CAST(DATE '2024-01-02' AND active AS BOOLEAN)",
    ] {
        assert!(check_expr(expression, &schema).is_err(), "{expression}");
    }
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
fn arithmetic_checks_each_known_operand_type() {
    let mut schema = sample_schema();
    schema.insert("null_value".to_string(), ExprType::Null);
    schema.insert("date_value".to_string(), ExprType::Date);
    schema.insert("event_time".to_string(), ExprType::DateTime);
    for operator in ["+", "-", "*", "/", "%"] {
        for invalid in ["name", "active", "date_value", "event_time"] {
            for peer in ["quantity", "price", "NULL", "missing", "null_value"] {
                for expression in [format!("{invalid} {operator} {peer}"), format!("{peer} {operator} {invalid}")] {
                    assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                }
            }
        }
    }
}

#[test]
fn arithmetic_preserves_null_and_unknown_result_inference() {
    let mut schema = sample_schema();
    schema.insert("null_value".to_string(), ExprType::Null);
    for operator in ["+", "-", "*", "/", "%"] {
        for (left, right, expected) in [
            ("quantity", "NULL", ExprType::Null), ("NULL", "price", ExprType::Null),
            ("NULL", "NULL", ExprType::Null), ("null_value", "quantity", ExprType::Null),
            ("price", "null_value", ExprType::Null),
            ("missing", "quantity", ExprType::Unknown), ("price", "missing", ExprType::Unknown),
            ("NULL", "missing", ExprType::Unknown), ("missing", "NULL", ExprType::Unknown),
            ("missing", "missing", ExprType::Unknown),
        ] {
            let expression = format!("{left} {operator} {right}");
            assert_eq!(check_expr(&expression, &schema).expect("numeric-compatible operands"), expected, "{expression}");
        }
    }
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
fn logical_operators_reject_known_nonboolean_operands_independently() {
    let mut schema = sample_schema();
    schema.insert("date_value".to_string(), ExprType::Date);
    schema.insert("event_time".to_string(), ExprType::DateTime);
    for operator in ["AND", "OR"] {
        for peer in ["active", "NULL", "missing"] {
            for nonboolean in ["name", "quantity", "price", "date_value", "event_time"] {
                for expression in [format!("{peer} {operator} {nonboolean}"), format!("{nonboolean} {operator} {peer}")] {
                    assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                }
            }
        }
    }
}

#[test]
fn logical_operators_keep_boolean_null_and_unknown_operands_compatible() {
    let schema = sample_schema();
    for operator in ["AND", "OR"] {
        for left in ["active", "NULL", "missing"] {
            for right in ["active", "NULL", "missing"] {
                let expression = format!("{left} {operator} {right}");
                assert_eq!(check_expr(&expression, &schema).expect("compatible logical operands"), ExprType::Boolean, "{expression}");
            }
        }
    }
}

// ── String functions ─────────────────────────────────────────────────
