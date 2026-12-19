#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for environment overlays (environments/*.ncl).

use seaglass_config_nickel::evaluator::{evaluate_pipeline_strict_str, evaluate_str};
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

// ---------------------------------------------------------------------------
// Development overlay
// ---------------------------------------------------------------------------

#[test]
fn development_overlay_sets_expected_defaults() {
    let source = r#"
        { pipeline = [] }
        & (import "environments/development.ncl")
    "#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate development overlay",
    });
    assert_eq!(value["execution"]["log_level"], "debug");
    assert_eq!(value["execution"]["batch_size_rows"], 100);
    assert_eq!(value["execution"]["cache_enabled"], false);
    assert_eq!(value["execution"]["memory_limit_mb"], 512);
}

// ---------------------------------------------------------------------------
// Production overlay
// ---------------------------------------------------------------------------

#[test]
fn production_overlay_sets_expected_defaults() {
    let source = r#"
        { pipeline = [] }
        & (import "environments/production.ncl")
    "#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate production overlay",
    });
    assert_eq!(value["execution"]["log_level"], "warn");
    assert_eq!(value["execution"]["batch_size_rows"], 10000);
    assert_eq!(value["execution"]["cache_enabled"], true);
    assert_eq!(value["execution"]["memory_limit_mb"], 4096);
}

// ---------------------------------------------------------------------------
// Override behavior
// ---------------------------------------------------------------------------

#[test]
fn explicit_pipeline_values_override_overlay_defaults() {
    let source = r#"
        { pipeline = [], execution = { log_level = "info" } }
        & (import "environments/development.ncl")
    "#;
    let value = evaluate_json(JsonEvaluation {
        source,
        context: "evaluate development overlay override",
    });
    assert_eq!(value["execution"]["log_level"], "info");
    assert_eq!(value["execution"]["batch_size_rows"], 100);
}

// ---------------------------------------------------------------------------
// Composability with presets
// ---------------------------------------------------------------------------

#[test]
fn overlay_merged_with_preset_produces_valid_pipeline() {
    let source = r#"
        (import "presets/data_cleaning.ncl")
        & { columns = ["name"] }
        & (import "environments/production.ncl")
    "#;
    let value = must_ok(
        evaluate_pipeline_strict_str::<Value>(source),
        "preset plus production overlay should produce valid pipeline",
    );
    assert_eq!(value["execution"]["log_level"], "warn");
    let transforms = must_json_array(
        &value["pipeline"][0]["transformations"],
        "preset pipeline should include transforms",
    );
    assert!(
        !transforms.is_empty(),
        "should still have transforms from preset"
    );
}
