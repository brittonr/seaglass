#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_nickel::evaluator::{
    evaluate_pipeline_str, evaluate_str, evaluate_to_json_str, evaluate_with_contract,
    ContractSource,
};
use seaglass_nickel::NickelError;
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
    must_ok(evaluate_pipeline_str(input.source), input.context)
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
fn evaluate_pipeline_str_with_transforms() {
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
        pipeline = [{
            id = "n1",
            name = "Node",
            input_source = "original",
            transformations = [{
                "type" = "UpperCase",
                column = "name",
                description = "upper",
                enabled = true,
                index = 0,
            }],
        }],
    }"#;
    let result = evaluate_pipeline_json(JsonEvaluation {
        source,
        context: "evaluate pipeline with transform",
    });
    let nodes = must_json_array(&result["pipeline"], "pipeline should contain nodes");
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0]["transformations"][0]["type"], "UpperCase");
}

#[test]
fn evaluate_pipeline_str_version_remains_optional() {
    let source = r#"{
        metadata = { description = "test" },
        pipeline = [],
    }"#;
    let result = evaluate_pipeline_json(JsonEvaluation {
        source,
        context: "pipeline version should remain optional",
    });
    assert!(result["version"].is_null());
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
        context: "custom output mode record should pass compatibility contract",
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
        evaluate_pipeline_str::<Value>(source),
        "blank custom output mode record should fail compatibility contract",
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
    let result: Result<Value, _> = evaluate_pipeline_str(source);
    assert!(result.is_err(), "missing 'pipeline' should fail contract");
}

// ---------------------------------------------------------------------------
// Stdlib import through eval path
// ---------------------------------------------------------------------------

#[test]
fn evaluate_str_with_stdlib_import() {
    let source = r#"
        let T = import "transforms.ncl" in
        T.upper "name"
    "#;
    let result = evaluate_json(JsonEvaluation {
        source,
        context: "stdlib import should resolve",
    });
    assert_eq!(result["type"], "UpperCase");
    assert_eq!(result["column"], "name");
}

#[test]
fn evaluate_str_with_patterns_import() {
    let source = r#"
        let P = import "patterns.ncl" in
        P.node "n1" "Test" []
    "#;
    let result = evaluate_json(JsonEvaluation {
        source,
        context: "patterns import should resolve",
    });
    assert_eq!(result["id"], "n1");
    assert_eq!(result["name"], "Test");
}

// ---------------------------------------------------------------------------
// Expanded stdlib roundtrip tests (Phase 4)
// ---------------------------------------------------------------------------

#[test]
fn stdlib_capitalize_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.capitalize "name""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "capitalize roundtrip",
    });
    assert_eq!(value["type"], "Capitalize");
    assert_eq!(value["column"], "name");
}

#[test]
fn stdlib_normalize_ws_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.normalize_ws "addr""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "normalize whitespace roundtrip",
    });
    assert_eq!(value["type"], "NormalizeWhitespace");
}

#[test]
fn stdlib_substring_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.substring "col" 0 5"#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "substring roundtrip",
    });
    assert_eq!(value["type"], "Substring");
    assert_eq!(value["params"]["start"], "0");
    assert_eq!(value["params"]["length"], "5");
}

#[test]
fn stdlib_round_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.round "price" 2"#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "round roundtrip",
    });
    assert_eq!(value["type"], "Round");
    assert_eq!(value["params"]["decimal_places"], "2");
}

#[test]
fn stdlib_ceil_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.ceil "qty""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "ceil roundtrip",
    });
    assert_eq!(value["type"], "Ceil");
}

#[test]
fn stdlib_floor_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.floor "qty""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "floor roundtrip",
    });
    assert_eq!(value["type"], "Floor");
}

#[test]
fn stdlib_abs_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.abs "delta""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "abs roundtrip",
    });
    assert_eq!(value["type"], "Abs");
}

#[test]
fn stdlib_add_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.add "price" "10""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "add roundtrip",
    });
    assert_eq!(value["type"], "Add");
    assert_eq!(value["params"]["value"], "10");
}

#[test]
fn stdlib_multiply_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.multiply "qty" "1.1""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "multiply roundtrip",
    });
    assert_eq!(value["type"], "Multiply");
    assert_eq!(value["params"]["value"], "1.1");
}

#[test]
fn stdlib_format_date_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.format_date "dob" "%d/%m/%Y""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "format date roundtrip",
    });
    assert_eq!(value["type"], "FormatDate");
    assert_eq!(value["params"]["format"], "%d/%m/%Y");
}

#[test]
fn stdlib_extract_year_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.extract_year "date""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "extract year roundtrip",
    });
    assert_eq!(value["type"], "ExtractYear");
}

#[test]
fn stdlib_add_days_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.add_days "date" 30"#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "add days roundtrip",
    });
    assert_eq!(value["type"], "AddDays");
    assert_eq!(value["params"]["days"], "30");
}

#[test]
fn stdlib_rename_col_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.rename_col "old" "new""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "rename column roundtrip",
    });
    assert_eq!(value["type"], "RenameColumn");
    assert_eq!(value["params"]["new_name"], "new");
}

#[test]
fn stdlib_fill_null_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.fill_null "col" "N/A""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "fill null roundtrip",
    });
    assert_eq!(value["type"], "FillNull");
    assert_eq!(value["params"]["default"], "N/A");
}

#[test]
fn stdlib_to_string_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.to_string "id""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "to string roundtrip",
    });
    assert_eq!(value["type"], "ToString");
}

#[test]
fn stdlib_to_int_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.to_int "count""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "to int roundtrip",
    });
    assert_eq!(value["type"], "ToInt");
}

#[test]
fn stdlib_to_float_roundtrip() {
    let source = r#"let T = import "transforms.ncl" in T.to_float "amount""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "to float roundtrip",
    });
    assert_eq!(value["type"], "ToFloat");
}

#[test]
fn stdlib_mapping_capitalize_roundtrip() {
    let source = r#"let M = import "mappings.ncl" in M.capitalize "src" "tgt""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "mapping capitalize roundtrip",
    });
    assert_eq!(value["source_field"], "src");
    assert_eq!(value["target_field"], "tgt");
    assert_eq!(value["transformation_type"], "Capitalize");
}

#[test]
fn stdlib_mapping_round_roundtrip() {
    let source = r#"let M = import "mappings.ncl" in M.round "price" "rounded" 2"#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "mapping round roundtrip",
    });
    assert_eq!(value["transformation_type"], "Round");
    assert_eq!(value["params"]["decimal_places"], "2");
}

#[test]
fn stdlib_mapping_extract_year_roundtrip() {
    let source = r#"let M = import "mappings.ncl" in M.extract_year "date" "year""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "mapping extract year roundtrip",
    });
    assert_eq!(value["transformation_type"], "ExtractYear");
}

#[test]
fn stdlib_mapping_to_int_roundtrip() {
    let source = r#"let M = import "mappings.ncl" in M.to_int "count" "count_int""#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "mapping to int roundtrip",
    });
    assert_eq!(value["transformation_type"], "ToInt");
}
