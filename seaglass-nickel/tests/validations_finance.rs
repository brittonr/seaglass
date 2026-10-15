#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for finance domain validation library (stdlib/validations_finance.ncl).

use seaglass_nickel::evaluator::evaluate_str;
use serde_json::Value;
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

fn must_some<T>(option: Option<T>, context: &str) -> T {
    match option {
        Some(value) => value,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

struct JsonEvaluation<'a> {
    source: &'a str,
    context: &'a str,
}

fn evaluate_json(input: JsonEvaluation<'_>) -> Value {
    must_ok(evaluate_str(input.source), input.context)
}

fn must_json_array<'a>(value: &'a Value, context: &str) -> &'a [Value] {
    must_some(value.as_array().map(Vec::as_slice), context)
}

fn must_json_str<'a>(value: &'a Value, context: &str) -> &'a str {
    must_some(value.as_str(), context)
}

fn must_json_i64(value: &Value, context: &str) -> i64 {
    must_some(value.as_i64(), context)
}

// ---------------------------------------------------------------------------
// Individual helper tests
// ---------------------------------------------------------------------------

#[test]
fn valid_gl_account_matches_nnnn_nnnn() {
    let source = r#"let F = import "validations_finance.ncl" in F.valid_gl_account "account""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate valid_gl_account helper",
    });
    assert!(
        must_json_str(&value["expression"], "expression should be string")
            .contains("^[0-9]{4}-[0-9]{4}$"),
        "should match GL account pattern"
    );
    assert_eq!(value["column"], "account");
    let tags = must_json_array(&value["tags"], "tags should be array");
    assert!(tags.iter().any(|tag| tag == "finance"));
    assert!(tags.iter().any(|tag| tag == "gl-account"));
}

#[test]
fn positive_amount_checks_greater_than_zero() {
    let source = r#"let F = import "validations_finance.ncl" in F.positive_amount "debit""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate positive_amount helper",
    });
    assert_eq!(value["expression"], "debit > 0");
    assert_eq!(value["column"], "debit");
    let tags = must_json_array(&value["tags"], "tags should be array");
    assert!(tags.iter().any(|tag| tag == "finance"));
    assert!(tags.iter().any(|tag| tag == "amount"));
}

#[test]
fn non_negative_checks_gte_zero() {
    let source = r#"let F = import "validations_finance.ncl" in F.non_negative "balance""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate non_negative helper",
    });
    assert_eq!(value["expression"], "balance >= 0");
    assert_eq!(value["column"], "balance");
}

#[test]
fn balanced_checks_abs_difference() {
    let source = r#"let F = import "validations_finance.ncl" in F.balanced "debit" "credit""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate balanced helper",
    });
    let expression = must_json_str(&value["expression"], "expression should be string");
    assert!(expression.contains("ABS"), "should use ABS");
    assert!(
        expression.contains("debit"),
        "should reference debit column"
    );
    assert!(
        expression.contains("credit"),
        "should reference credit column"
    );
    assert!(expression.contains("0.01"), "should use 0.01 threshold");
    let tags = must_json_array(&value["tags"], "tags should be array");
    assert!(tags.iter().any(|tag| tag == "balance"));
}

#[test]
fn valid_currency_matches_three_letter_code() {
    let source = r#"let F = import "validations_finance.ncl" in F.valid_currency "currency""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate valid_currency helper",
    });
    assert!(
        must_json_str(&value["expression"], "expression should be string").contains("^[A-Z]{3}$"),
        "should match 3-letter uppercase pattern"
    );
    assert_eq!(value["column"], "currency");
    let tags = must_json_array(&value["tags"], "tags should be array");
    assert!(tags.iter().any(|tag| tag == "currency"));
}

// ---------------------------------------------------------------------------
// Validation record conformance
// ---------------------------------------------------------------------------

#[test]
fn finance_validations_have_required_fields() {
    let source = r#"let F = import "validations_finance.ncl" in F.positive_amount "total""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate finance validation record",
    });
    assert!(value.get("name").is_some(), "missing 'name'");
    assert!(value.get("expression").is_some(), "missing 'expression'");
    assert!(
        value.get("error_message").is_some(),
        "missing 'error_message'"
    );
    assert!(value.get("mode").is_some(), "missing 'mode'");
    assert!(value.get("severity").is_some(), "missing 'severity'");
    assert!(value.get("column").is_some(), "missing 'column'");
    assert!(value.get("enabled").is_some(), "missing 'enabled'");
    assert!(value.get("active").is_some(), "missing 'active'");
    assert!(value.get("tags").is_some(), "missing 'tags'");
    assert!(value.get("index").is_some(), "missing 'index'");
}

// ---------------------------------------------------------------------------
// Composability with base validations
// ---------------------------------------------------------------------------

#[test]
fn finance_composable_with_base_validations() {
    let source = r#"
        let V = import "validations.ncl" in
        let F = import "validations_finance.ncl" in
        V.with_indices [
            V.not_null "account" "Account required",
            F.valid_gl_account "account",
            F.positive_amount "debit",
        ]
    "#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "compose finance validations with base validations",
    });
    let validations = must_json_array(&value, "validation list should be array");
    assert_eq!(validations.len(), 3);
    for (index, validation) in validations.iter().enumerate() {
        assert_eq!(
            must_json_i64(&validation["index"], "validation index should be i64"),
            index as i64,
            "index mismatch at position {index}"
        );
    }
    assert!(must_json_str(
        &validations[0]["name"],
        "validation[0] name should be string"
    )
    .contains("not_null"));
    assert!(must_json_str(
        &validations[1]["name"],
        "validation[1] name should be string"
    )
    .contains("gl_account"));
    assert!(must_json_str(
        &validations[2]["name"],
        "validation[2] name should be string"
    )
    .contains("positive"));
}
