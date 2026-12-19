#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for transform composition recipes (stdlib/recipes.ncl).

use seaglass_config_nickel::evaluator::evaluate_str;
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

fn must_json_i64(value: &Value, context: &str) -> i64 {
    must_some(value.as_i64(), context)
}

// ---------------------------------------------------------------------------
// Individual recipe tests
// ---------------------------------------------------------------------------

#[test]
fn recipe_normalize_phone_produces_trim_then_replace() {
    let source = r#"let R = import "recipes.ncl" in R.normalize_phone "phone""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate normalize_phone recipe",
    });
    let transforms = must_json_array(&value, "recipe should return array");
    assert_eq!(transforms.len(), 2);
    assert_eq!(transforms[0]["type"], "Trim");
    assert_eq!(transforms[0]["column"], "phone");
    assert_eq!(transforms[0]["index"], 0);
    assert_eq!(transforms[1]["type"], "RegexReplace");
    assert_eq!(transforms[1]["column"], "phone");
    assert_eq!(transforms[1]["params"]["pattern"], "[^0-9]");
    assert_eq!(transforms[1]["params"]["replacement"], "");
    assert_eq!(transforms[1]["index"], 1);
}

#[test]
fn recipe_clean_address_produces_trim_normalize_upper() {
    let source = r#"let R = import "recipes.ncl" in R.clean_address "addr""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate clean_address recipe",
    });
    let transforms = must_json_array(&value, "recipe should return array");
    assert_eq!(transforms.len(), 3);
    assert_eq!(transforms[0]["type"], "Trim");
    assert_eq!(transforms[1]["type"], "NormalizeWhitespace");
    assert_eq!(transforms[2]["type"], "UpperCase");
    for transform in transforms {
        assert_eq!(transform["column"], "addr");
    }
}

#[test]
fn recipe_standardize_name_produces_trim_capitalize() {
    let source = r#"let R = import "recipes.ncl" in R.standardize_name "full_name""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate standardize_name recipe",
    });
    let transforms = must_json_array(&value, "recipe should return array");
    assert_eq!(transforms.len(), 2);
    assert_eq!(transforms[0]["type"], "Trim");
    assert_eq!(transforms[1]["type"], "Capitalize");
    assert_eq!(transforms[0]["column"], "full_name");
    assert_eq!(transforms[1]["column"], "full_name");
}

#[test]
fn recipe_clean_email_produces_trim_lower() {
    let source = r#"let R = import "recipes.ncl" in R.clean_email "email""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate clean_email recipe",
    });
    let transforms = must_json_array(&value, "recipe should return array");
    assert_eq!(transforms.len(), 2);
    assert_eq!(transforms[0]["type"], "Trim");
    assert_eq!(transforms[1]["type"], "LowerCase");
}

// ---------------------------------------------------------------------------
// Composability tests
// ---------------------------------------------------------------------------

#[test]
fn recipes_concatenable_with_array_concat() {
    let source = r#"
        let R = import "recipes.ncl" in
        R.normalize_phone "phone" @ R.clean_email "email"
    "#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "concatenate recipe arrays",
    });
    let transforms = must_json_array(&value, "recipe concat should return array");
    assert_eq!(transforms.len(), 4);
    assert_eq!(transforms[0]["column"], "phone");
    assert_eq!(transforms[2]["column"], "email");
}

#[test]
fn recipes_re_indexable_with_t_indexed() {
    let source = r#"
        let T = import "transforms.ncl" in
        let R = import "recipes.ncl" in
        T.indexed (R.normalize_phone "phone" @ R.clean_email "email")
    "#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "reindex concatenated recipes",
    });
    let transforms = must_json_array(&value, "indexed recipe result should be array");
    assert_eq!(transforms.len(), 4);
    for (index, transform) in transforms.iter().enumerate() {
        assert_eq!(
            must_json_i64(&transform["index"], "transform index should be i64"),
            index as i64,
            "index mismatch at position {index}"
        );
    }
}

#[test]
fn recipe_mixed_with_individual_transforms() {
    let source = r#"
        let T = import "transforms.ncl" in
        let R = import "recipes.ncl" in
        T.indexed (R.normalize_phone "phone" @ [T.upper "name"])
    "#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "mix recipe with individual transform",
    });
    let transforms = must_json_array(&value, "mixed recipe result should be array");
    assert_eq!(transforms.len(), 3);
    assert_eq!(transforms[2]["type"], "UpperCase");
    assert_eq!(transforms[2]["column"], "name");
}

// ---------------------------------------------------------------------------
// Transform record conformance
// ---------------------------------------------------------------------------

#[test]
fn recipe_transforms_have_required_fields() {
    let source = r#"let R = import "recipes.ncl" in R.clean_address "x""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate clean_address transform fields",
    });
    for transform in must_json_array(&value, "recipe result should be array") {
        assert!(transform.get("type").is_some(), "missing 'type'");
        assert!(transform.get("column").is_some(), "missing 'column'");
        assert!(
            transform.get("description").is_some(),
            "missing 'description'"
        );
        assert!(transform.get("enabled").is_some(), "missing 'enabled'");
        assert!(transform.get("index").is_some(), "missing 'index'");
        assert_eq!(transform["enabled"], true);
    }
}
