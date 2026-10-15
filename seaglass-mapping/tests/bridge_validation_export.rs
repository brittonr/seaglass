#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for bridge::validation_nickel_export — pure Nickel generation from validation rules

use seaglass_mapping::bridge::validation_nickel_export::generate_validation_nickel;
use seaglass_types::pipeline::validation_item::Validation;
use seaglass_types::validation::ValidationMode;

fn validation(
    name: &str,
    column: Option<&str>,
    expression: Option<&str>,
    message: &str,
) -> Validation {
    Validation {
        name: name.to_string(),
        description: None,
        column: column.map(|value| value.to_string()),
        expression: expression.map(|value| value.to_string()),
        severity: None,
        active: true,
        where_clause: None,
        enabled: true,
        error_message: message.to_string(),
        mode: ValidationMode::Warn,
        index: 0,
        color: None,
        tags: vec![],
    }
}

// --- Structure ---

#[test]
fn empty_validations_produce_empty_array() {
    let nickel = generate_validation_nickel(&[]);
    assert!(nickel.contains("let V ="));
    assert!(nickel.trim().ends_with("[]"));
}

#[test]
fn output_has_stdlib_import() {
    let item = validation("test", Some("col"), Some("col IS NOT NULL"), "required");
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("let V ="));
}

#[test]
fn disabled_validations_are_skipped() {
    let mut item = validation("test", Some("col"), Some("col IS NOT NULL"), "required");
    item.enabled = false;
    let nickel = generate_validation_nickel(&[item]);
    assert!(!nickel.contains("V.mapping_not_null"));
}

// --- Pattern detection ---

#[test]
fn detects_not_null_from_expression() {
    let item = validation(
        "nn",
        Some("email"),
        Some("email IS NOT NULL"),
        "email required",
    );
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("V.mapping_not_null \"email\""));
}

#[test]
fn detects_not_null_case_insensitive() {
    let item = validation(
        "nn",
        Some("name"),
        Some("name is not null"),
        "name required",
    );
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("V.mapping_not_null \"name\""));
}

#[test]
fn detects_regex_from_caret() {
    let item = validation("fmt", Some("zip"), Some("^\\d{5}$"), "bad zip");
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("V.mapping_regex \"zip\""));
}

#[test]
fn detects_regex_from_matches_prefix() {
    let item = validation("fmt", Some("code"), Some("MATCHES '[A-Z]+'"), "bad code");
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("V.mapping_regex \"code\""));
}

#[test]
fn detects_range_dot_notation() {
    let item = validation("age_check", Some("age"), Some("0..150"), "bad age");
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("V.mapping_range \"age\" 0 150"));
}

#[test]
fn detects_range_between_notation() {
    let item = validation(
        "sal",
        Some("salary"),
        Some("salary BETWEEN 0 AND 500000"),
        "bad salary",
    );
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("V.mapping_range \"salary\" 0 500000"));
}

// --- Fallback ---

#[test]
fn uses_custom_for_unknown_pattern() {
    let item = validation("custom", Some("col"), Some("LENGTH(col) > 3"), "too short");
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("V.mapping_custom \"col\" \"LENGTH(col) > 3\""));
}

#[test]
fn fallback_record_when_no_column() {
    let item = validation("global", None, Some("1 = 1"), "always true");
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("name = \"global\""));
}

// --- Multiple validations ---

#[test]
fn multiple_validations_all_present() {
    let validations = vec![
        validation("nn", Some("a"), Some("a IS NOT NULL"), "a required"),
        validation("rng", Some("b"), Some("0..100"), "b range"),
    ];
    let nickel = generate_validation_nickel(&validations);
    assert!(nickel.contains("V.mapping_not_null \"a\""));
    assert!(nickel.contains("V.mapping_range \"b\""));
}

// --- Escaping ---

#[test]
fn escapes_quotes_in_column_names() {
    let item = validation(
        "test",
        Some("col\"name"),
        Some("col\"name IS NOT NULL"),
        "bad",
    );
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains("col\\\"name"));
}

#[test]
fn escapes_backslashes() {
    let item = validation(
        "test",
        Some(r"path\col"),
        Some(r"path\col IS NOT NULL"),
        "bad",
    );
    let nickel = generate_validation_nickel(&[item]);
    assert!(nickel.contains(r"path\\col"));
}
