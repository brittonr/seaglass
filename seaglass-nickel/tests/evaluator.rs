#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_config_nickel::evaluator::{
    evaluate_pipeline_strict_str, evaluate_str, evaluate_to_json_str, evaluate_with_contract,
    ContractSource,
};
use seaglass_nickel_eval::NickelError;
use serde_json::Value;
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

fn must_err<T, E>(result: Result<T, E>, context: &str) -> E {
    match result {
        Err(error) => error,
        Ok(_) => {
            assert!(false, "{context}");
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

fn evaluate_pipeline_json(input: JsonEvaluation<'_>) -> Value {
    must_ok(evaluate_pipeline_strict_str(input.source), input.context)
}

fn must_json_array<'a>(value: &'a Value, context: &str) -> &'a [Value] {
    must_some(value.as_array().map(Vec::as_slice), context)
}

fn must_json_i64(value: &Value, context: &str) -> i64 {
    must_some(value.as_i64(), context)
}

#[test]
fn evaluate_integer() {
    let result: i64 = must_ok(evaluate_str("42"), "evaluate integer literal");
    assert_eq!(result, 42);
}

#[test]
fn evaluate_string() {
    let result: String = must_ok(evaluate_str(r#""hello""#), "evaluate string literal");
    assert_eq!(result, "hello");
}

#[test]
fn evaluate_bool() {
    let is_true: bool = must_ok(evaluate_str("true"), "evaluate bool literal");
    assert!(is_true);
}

#[test]
fn evaluate_array() {
    let result: Vec<i64> = must_ok(evaluate_str("[1, 2, 3]"), "evaluate array literal");
    assert_eq!(result, vec![1, 2, 3]);
}

#[test]
fn evaluate_record() {
    let result: HashMap<String, String> = must_ok(
        evaluate_str(r#"{ name = "test", value = "ok" }"#),
        "evaluate record literal",
    );
    assert_eq!(
        must_some(result.get("name"), "record should contain name"),
        "test"
    );
    assert_eq!(
        must_some(result.get("value"), "record should contain value"),
        "ok"
    );
}

#[test]
fn evaluate_nested_record() {
    let result = evaluate_json(JsonEvaluation {
        source: r#"{ outer = { inner = 99 } }"#,
        context: "evaluate nested record",
    });
    assert_eq!(result["outer"]["inner"], 99);
}

#[test]
fn evaluate_let_binding() {
    let result: i64 = must_ok(evaluate_str("let x = 10 in x + 5"), "evaluate let binding");
    assert_eq!(result, 15);
}

#[test]
fn evaluate_string_interpolation() {
    let result: String = must_ok(
        evaluate_str(r#"let name = "world" in "hello %{name}""#),
        "evaluate string interpolation",
    );
    assert_eq!(result, "hello world");
}

#[test]
fn evaluate_malformed_nickel_error() {
    let result: Result<i64, _> = evaluate_str("{ invalid syntax !!!");
    assert!(result.is_err());
}

#[test]
fn evaluate_to_json_str_record() {
    let json = must_ok(
        evaluate_to_json_str(r#"{ a = 1, b = "two" }"#),
        "evaluate record to json",
    );
    assert_eq!(json["a"], 1);
    assert_eq!(json["b"], "two");
}

#[test]
fn evaluate_to_json_str_array() {
    let json = must_ok(
        evaluate_to_json_str("[10, 20, 30]"),
        "evaluate array to json",
    );
    let arr = must_json_array(&json, "json result should be an array");
    assert_eq!(arr.len(), 3);
}

// ---------------------------------------------------------------------------
// Contract wrapping tests
// ---------------------------------------------------------------------------

#[test]
fn contract_validates_matching_record() {
    let contract = r#"{ Foo = { name | String, value | Number } }"#;
    let source = r#"{ name = "test", value = 42 }"#;
    let result: Value = must_ok(
        evaluate_with_contract(ContractSource {
            source,
            contract,
            type_name: "Foo",
        }),
        "matching record should satisfy contract",
    );
    assert_eq!(result["name"], "test");
    assert_eq!(result["value"], 42);
}

#[test]
fn contract_rejects_wrong_type() {
    let contract = r#"{ Foo = { name | String } }"#;
    let source = r#"{ name = 42 }"#;
    let err = must_err(
        evaluate_with_contract::<Value>(ContractSource {
            source,
            contract,
            type_name: "Foo",
        }),
        "wrong-type record should fail contract",
    );
    match &err {
        NickelError::ContractViolation { message, .. } => {
            let has_blame = message.contains("blame");
            let has_contract = message.contains("contract");
            if !has_blame {
                assert!(
                    has_contract,
                    "expected blame/contract error, got: {message}"
                );
            }
        }
        NickelError::Evaluation { message, .. } => {
            assert!(
                !message.is_empty(),
                "evaluation fallback should include a message"
            );
        }
        other => {
            assert!(
                false,
                "expected ContractViolation or Evaluation, got: {other:?}"
            );
            std::process::abort();
        }
    }
}

// ---------------------------------------------------------------------------
// Error classification tests
// ---------------------------------------------------------------------------

#[test]
fn syntax_error_classified_as_evaluation() {
    let err = must_err(
        evaluate_str::<i64>("let x = in"),
        "syntax error should fail evaluation",
    );
    assert!(
        matches!(err, NickelError::Evaluation { .. }),
        "syntax error should be Evaluation, got: {err:?}"
    );
}

#[test]
fn unbound_variable_classified_as_evaluation() {
    let err = must_err(
        evaluate_str::<i64>("undefined_var + 1"),
        "unbound variable should fail evaluation",
    );
    assert!(
        matches!(err, NickelError::Evaluation { .. }),
        "unbound variable should be Evaluation, got: {err:?}"
    );
}

#[test]
fn deserialization_mismatch_classified_as_deserialization() {
    let err = must_err(
        evaluate_str::<Vec<i64>>(r#""not an array""#),
        "type mismatch should fail deserialization",
    );
    assert!(
        matches!(err, NickelError::Deserialization(..)),
        "type mismatch should be Deserialization, got: {err:?}"
    );
}

// ---------------------------------------------------------------------------
// coerce_floats_to_ints edge cases (exercised through evaluate_str)
// ---------------------------------------------------------------------------

#[test]
fn coerce_integer_float_to_int() {
    let result = evaluate_json(JsonEvaluation {
        source: "{ count = 42 }",
        context: "coerce integer float to int",
    });
    assert!(
        result["count"].is_i64(),
        "42.0 should be coerced to integer"
    );
    assert_eq!(must_json_i64(&result["count"], "count should be i64"), 42);
}

#[test]
fn coerce_preserves_fractional() {
    let result = evaluate_json(JsonEvaluation {
        source: "{ ratio = 3.14 }",
        context: "preserve fractional float",
    });
    assert!(result["ratio"].is_f64(), "3.14 should stay as float");
}

#[test]
fn coerce_nested_values() {
    let result = evaluate_json(JsonEvaluation {
        source: "{ arr = [1, 2.5, 3], obj = { n = 10 } }",
        context: "coerce nested values",
    });
    assert_eq!(must_json_i64(&result["arr"][0], "arr[0] should be i64"), 1);
    assert!(result["arr"][1].is_f64());
    assert_eq!(must_json_i64(&result["arr"][2], "arr[2] should be i64"), 3);
    assert_eq!(
        must_json_i64(&result["obj"]["n"], "obj.n should be i64"),
        10
    );
}

#[test]
fn coerce_zero_to_int() {
    let result = evaluate_json(JsonEvaluation {
        source: "{ z = 0 }",
        context: "coerce zero to int",
    });
    assert!(result["z"].is_i64());
    assert_eq!(must_json_i64(&result["z"], "z should be i64"), 0);
}

#[test]
fn coerce_negative_to_int() {
    let result = evaluate_json(JsonEvaluation {
        source: "{ n = -5 }",
        context: "coerce negative to int",
    });
    assert!(result["n"].is_i64());
    assert_eq!(must_json_i64(&result["n"], "n should be i64"), -5);
}

// ---------------------------------------------------------------------------
// Pipeline evaluation (contract integration)
// ---------------------------------------------------------------------------

const CUSTOM_OUTPUT_COLUMN: &str = "name_upper";
const OUTPUT_MODE_ERROR_FRAGMENT: &str = "expected a non-empty string";

#[test]
fn evaluate_pipeline_str_minimal() {
    let source = r#"{
        version = "0.1.0",
        metadata = { description = "test" },
        io = {
            input_files = ["in.csv"],
            output_file = "out.csv",
            input_format = "csv",
            output_format = "csv",
            delimiter = ",",
            has_header = true,
        },
        pipeline = [],
    }"#;
    let result = evaluate_pipeline_json(JsonEvaluation {
        source,
        context: "evaluate minimal pipeline",
    });
    assert_eq!(result["version"], "0.1.0");
    assert!(must_json_array(&result["pipeline"], "pipeline should be array").is_empty());
}

#[test]
fn evaluate_pipeline_str_accepts_custom_output_mode_record() {
    let source = format!(
        r#"{{
        version = "0.1.0",
        metadata = {{ description = "test" }},
        pipeline = [{{
            id = "n1",
            name = "Node",
            input_source = "original",
            transformations = [{{
                "type" = "UpperCase",
                column = "name",
                description = "upper",
                enabled = true,
                output_mode = {{ customcolumn = "{CUSTOM_OUTPUT_COLUMN}" }},
            }}],
        }}],
    }}"#
    );
    let result = evaluate_pipeline_json(JsonEvaluation {
        source: &source,
        context: "custom output mode record should pass strict authored contract",
    });
    let nodes = must_json_array(&result["pipeline"], "pipeline should contain nodes");
    assert_eq!(
        nodes[0]["transformations"][0]["output_mode"]["customcolumn"],
        CUSTOM_OUTPUT_COLUMN
    );
}

#[test]
fn evaluate_pipeline_str_rejects_blank_custom_output_mode_record() {
    let source = r#"{
        version = "0.1.0",
        metadata = { description = "test" },
        pipeline = [{
            id = "n1",
            name = "Node",
            input_source = "original",
            transformations = [{
                "type" = "UpperCase",
                column = "name",
                description = "upper",
                enabled = true,
                output_mode = { customcolumn = "   " },
            }],
        }],
    }"#;
    let err = must_err(
        evaluate_pipeline_strict_str::<Value>(source),
        "blank custom output mode record should fail strict authored contract",
    );
    assert!(
        err.to_string().contains(OUTPUT_MODE_ERROR_FRAGMENT),
        "expected custom output mode diagnostic, got: {err}"
    );
}

#[test]
fn evaluate_pipeline_str_missing_required_field() {
    let source = r#"{
        version = "1.0",
        metadata = { description = "test" },
    }"#;
    let result: Result<Value, _> = evaluate_pipeline_strict_str(source);
    assert!(result.is_err(), "missing 'pipeline' should fail contract");
}

// Numeric helper arguments must satisfy the canonical stdlib contracts.
#[test]
fn numeric_helpers_reject_invalid_operands() {
    for expression in [
        r#"T.round "price" (-1)"#,
        r#"T.round "price" 11"#,
        r#"T.round "price" 1.5"#,
        r#"T.round "price" "0""#,
        r#"T.add "price" "10""#,
        r#"T.multiply "price" "2""#,
        r#"T.subtract "price" "1""#,
        r#"T.divide "price" "2""#,
    ] {
        let source = format!("let T = import \"transforms.ncl\" in {expression}");
        let _error = must_err(
            seaglass_config_nickel::evaluate_str::<Value>(&source),
            "invalid numeric helper must fail",
        );
    }
}
