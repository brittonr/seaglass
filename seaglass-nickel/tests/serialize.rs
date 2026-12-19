#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_nickel_eval::serialize::{emit_key, emit_value, is_nickel_identifier, to_nickel};
use serde_json::json;
use std::collections::HashMap;
use std::fmt::Display;

fn must_ok<T, E: Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

// --- to_nickel ---

#[test]
fn to_nickel_string() {
    let result = must_ok(to_nickel(&"hello"), "serialize string to Nickel");
    assert!(result.contains("\"hello\""));
}

#[test]
fn to_nickel_integer() {
    let result = must_ok(to_nickel(&42i64), "serialize integer to Nickel");
    assert!(result.contains("42"));
}

#[test]
fn to_nickel_float() {
    let result = must_ok(to_nickel(&2.78f64), "serialize float to Nickel");
    assert!(result.contains("2.78"));
}

#[test]
fn to_nickel_bool() {
    let result = must_ok(to_nickel(&true), "serialize bool to Nickel");
    assert!(result.contains("true"));
}

#[test]
fn to_nickel_vec() {
    let result = must_ok(to_nickel(&vec![1, 2, 3]), "serialize vec to Nickel");
    assert!(result.contains('['));
    assert!(result.contains("1"));
    assert!(result.contains("3"));
}

#[test]
fn to_nickel_hashmap() {
    let mut map = HashMap::new();
    map.insert("key", "value");
    let result = must_ok(to_nickel(&map), "serialize hashmap to Nickel");
    assert!(result.contains("key"));
    assert!(result.contains("\"value\""));
}

#[test]
fn to_nickel_null_fields_skipped() {
    let value = json!({"name": "test", "empty": null});
    let result = must_ok(to_nickel(&value), "serialize object with null field");
    assert!(result.contains("name"));
    assert!(!result.contains("empty"));
}

// --- emit_value ---

#[test]
fn emit_null() {
    let mut out = String::new();
    emit_value(&json!(null), &mut out, 0);
    assert_eq!(out, "null");
}

#[test]
fn emit_bool_true() {
    let mut out = String::new();
    emit_value(&json!(true), &mut out, 0);
    assert_eq!(out, "true");
}

#[test]
fn emit_bool_false() {
    let mut out = String::new();
    emit_value(&json!(false), &mut out, 0);
    assert_eq!(out, "false");
}

#[test]
fn emit_integer() {
    let mut out = String::new();
    emit_value(&json!(99), &mut out, 0);
    assert_eq!(out, "99");
}

#[test]
fn emit_negative_integer() {
    let mut out = String::new();
    emit_value(&json!(-7), &mut out, 0);
    assert_eq!(out, "-7");
}

#[test]
fn emit_string_escapes_quotes() {
    let mut out = String::new();
    emit_value(&json!("say \"hi\""), &mut out, 0);
    assert_eq!(out, r#""say \"hi\"""#);
}

#[test]
fn emit_string_escapes_backslash() {
    let mut out = String::new();
    emit_value(&json!("path\\to"), &mut out, 0);
    assert_eq!(out, r#""path\\to""#);
}

#[test]
fn emit_empty_string() {
    let mut out = String::new();
    emit_value(&json!(""), &mut out, 0);
    assert_eq!(out, r#""""#);
}

#[test]
fn emit_empty_array() {
    let mut out = String::new();
    emit_value(&json!([]), &mut out, 0);
    assert_eq!(out, "[]");
}

#[test]
fn emit_empty_object() {
    let mut out = String::new();
    emit_value(&json!({}), &mut out, 0);
    assert_eq!(out, "{}");
}

#[test]
fn emit_nested_record() {
    let value = json!({"a": {"b": 1}});
    let mut out = String::new();
    emit_value(&value, &mut out, 0);
    assert!(out.contains("a"));
    assert!(out.contains("b"));
    assert!(out.contains("1"));
}

// --- emit_key ---

#[test]
fn emit_key_bare_identifier() {
    let mut out = String::new();
    emit_key("name", &mut out);
    assert_eq!(out, "name");
}

#[test]
fn emit_key_keyword_gets_quoted() {
    let mut out = String::new();
    emit_key("type", &mut out);
    assert_eq!(out, r#""type""#);
}

#[test]
fn emit_key_with_hyphen_gets_quoted() {
    let mut out = String::new();
    emit_key("my-key", &mut out);
    assert_eq!(out, r#""my-key""#);
}

// --- is_nickel_identifier ---

#[test]
fn identifier_simple() {
    assert!(is_nickel_identifier("name"));
    assert!(is_nickel_identifier("_private"));
    assert!(is_nickel_identifier("col_1"));
}

#[test]
fn identifier_empty_is_not() {
    assert!(!is_nickel_identifier(""));
}

#[test]
fn identifier_keyword_is_not() {
    assert!(!is_nickel_identifier("if"));
    assert!(!is_nickel_identifier("let"));
    assert!(!is_nickel_identifier("null"));
    assert!(!is_nickel_identifier("true"));
    assert!(!is_nickel_identifier("false"));
    assert!(!is_nickel_identifier("type"));
}

#[test]
fn identifier_starts_with_digit_is_not() {
    assert!(!is_nickel_identifier("1abc"));
}

#[test]
fn identifier_with_hyphen_is_not() {
    assert!(!is_nickel_identifier("my-key"));
}

#[test]
fn identifier_with_space_is_not() {
    assert!(!is_nickel_identifier("my key"));
}
