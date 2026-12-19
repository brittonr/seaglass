#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for pipeline presets (presets/*.ncl).

use seaglass_config_nickel::evaluator::{evaluate_pipeline_strict_str, evaluate_str};
use serde_json::Value;
use std::fmt::Display;

const EXPECTED_DATA_CLEANING_TRANSFORM_COUNT: usize = 6;
const EXPECTED_DATA_CLEANING_VALIDATION_COUNT: usize = 2;
const EXPECTED_SINGLE_COLUMN_TRANSFORM_COUNT: usize = 3;
const EXPECTED_FIELD_MAPPING_RENAME_COUNT: usize = 2;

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

struct NickelSource<'a> {
    source: &'a str,
    context: &'a str,
}

fn evaluate_json(input: NickelSource<'_>) -> Value {
    must_ok(evaluate_str(input.source), input.context)
}

fn must_json_array<'a>(value: &'a Value, context: &str) -> &'a [Value] {
    must_some(value.as_array().map(Vec::as_slice), context)
}

fn first_pipeline_node<'a>(value: &'a Value, context: &str) -> &'a Value {
    let pipeline = must_json_array(&value["pipeline"], context);
    must_some(pipeline.first(), context)
}

fn assert_pipeline_contract_ok(input: NickelSource<'_>) {
    let _: Value = must_ok(evaluate_pipeline_strict_str(input.source), input.context);
}

fn assert_pipeline_contract_err(input: NickelSource<'_>) {
    let result: Result<Value, _> = evaluate_pipeline_strict_str(input.source);
    assert!(result.is_err(), "{}", input.context);
}

// ---------------------------------------------------------------------------
// Data cleaning preset
// ---------------------------------------------------------------------------

#[test]
fn data_cleaning_preset_evaluates_with_columns() {
    let source = r#"
        (import "presets/data_cleaning.ncl") & {
            columns = ["name", "email"],
        }
    "#;
    let value = evaluate_json(NickelSource {
        source,
        context: "evaluate data_cleaning preset with columns",
    });
    let node = first_pipeline_node(
        &value,
        "data_cleaning preset should contain one pipeline node",
    );
    assert_eq!(
        must_json_array(&value["pipeline"], "pipeline should be an array").len(),
        1
    );
    assert_eq!(node["id"], "clean");
    let transforms = must_json_array(
        &node["transformations"],
        "data_cleaning node should contain transformations",
    );
    assert_eq!(transforms.len(), EXPECTED_DATA_CLEANING_TRANSFORM_COUNT);
    let validations = must_json_array(
        &node["validations"],
        "data_cleaning node should contain validations",
    );
    assert_eq!(validations.len(), EXPECTED_DATA_CLEANING_VALIDATION_COUNT);
}

#[test]
fn data_cleaning_preset_passes_pipeline_contract() {
    let source = r#"
        let preset = (import "presets/data_cleaning.ncl") & {
            columns = ["name", "email"],
        } in
        {
            version = preset.version,
            metadata = preset.metadata,
            io = preset.io,
            pipeline = preset.pipeline,
        }
    "#;
    assert_pipeline_contract_ok(NickelSource {
        source,
        context: "data_cleaning preset should pass PipelineStrict contract",
    });
}

#[test]
fn data_cleaning_preset_custom_io() {
    let source = r#"
        (import "presets/data_cleaning.ncl") & {
            columns = ["name"],
            io = {
                input_files = ["data.parquet"],
                output_file = "out.parquet",
                input_format = "parquet",
                output_format = "parquet",
            },
        }
    "#;
    debug_assert!(source.contains("io ="));
    debug_assert!(source.contains("data.parquet"));
    let value = evaluate_json(NickelSource {
        source,
        context: "evaluate data_cleaning preset with custom io",
    });
    let node = first_pipeline_node(
        &value,
        "data_cleaning preset should keep a pipeline node with custom io",
    );
    let transforms = must_json_array(
        &node["transformations"],
        "data_cleaning node should contain transformations with custom io",
    );
    assert_eq!(transforms.len(), EXPECTED_SINGLE_COLUMN_TRANSFORM_COUNT);
}

#[test]
fn data_cleaning_preset_not_exported_fields_absent() {
    let source = r#"
        (import "presets/data_cleaning.ncl") & {
            columns = ["name"],
        }
    "#;
    let value = evaluate_json(NickelSource {
        source,
        context: "evaluate data_cleaning preset hidden fields",
    });
    assert!(
        value.get("columns").is_none(),
        "columns should be not_exported"
    );
}

#[test]
fn data_cleaning_preset_missing_columns_fails_pipeline_contract() {
    let source = r#"
        (import "presets/data_cleaning.ncl")
    "#;
    assert_pipeline_contract_err(NickelSource {
        source,
        context: "data_cleaning preset without columns should fail Pipeline contract",
    });
}

// ---------------------------------------------------------------------------
// CSV to Parquet preset
// ---------------------------------------------------------------------------

#[test]
fn csv_to_parquet_preset_evaluates() {
    let source = r#"
        (import "presets/csv_to_parquet.ncl") & {
            src_file = "data.csv",
            dst_file = "data.parquet",
        }
    "#;
    let value = evaluate_json(NickelSource {
        source,
        context: "evaluate csv_to_parquet preset",
    });
    assert_eq!(value["io"]["input_format"], "csv");
    assert_eq!(value["io"]["output_format"], "parquet");
    assert_eq!(value["execution"]["enable_type_inference"], true);
}

#[test]
fn csv_to_parquet_preset_passes_pipeline_contract() {
    let source = r#"
        let preset = (import "presets/csv_to_parquet.ncl") & {
            src_file = "data.csv",
            dst_file = "data.parquet",
        } in
        {
            version = preset.version,
            metadata = preset.metadata,
            io = preset.io,
            execution = preset.execution,
            pipeline = preset.pipeline,
        }
    "#;
    assert_pipeline_contract_ok(NickelSource {
        source,
        context: "csv_to_parquet preset should pass PipelineStrict contract",
    });
}

#[test]
fn csv_to_parquet_not_exported_fields_absent() {
    let source = r#"
        (import "presets/csv_to_parquet.ncl") & {
            src_file = "data.csv",
            dst_file = "data.parquet",
        }
    "#;
    let value = evaluate_json(NickelSource {
        source,
        context: "evaluate csv_to_parquet hidden fields",
    });
    assert!(
        value.get("src_file").is_none(),
        "src_file should be not_exported"
    );
    assert!(
        value.get("dst_file").is_none(),
        "dst_file should be not_exported"
    );
}

#[test]
fn csv_to_parquet_missing_destination_fails_pipeline_contract() {
    let source = r#"
        (import "presets/csv_to_parquet.ncl") & {
            src_file = "data.csv",
        }
    "#;
    assert_pipeline_contract_err(NickelSource {
        source,
        context: "csv_to_parquet preset without destination should fail Pipeline contract",
    });
}

// ---------------------------------------------------------------------------
// Field mapping preset
// ---------------------------------------------------------------------------

#[test]
fn field_mapping_preset_evaluates() {
    let source = r#"
        (import "presets/field_mapping.ncl") & {
            mappings = [
                { from = "fname", to = "first_name" },
                { from = "lname", to = "last_name" },
            ],
        }
    "#;
    let value = evaluate_json(NickelSource {
        source,
        context: "evaluate field_mapping preset",
    });
    let node = first_pipeline_node(
        &value,
        "field_mapping preset should contain one pipeline node",
    );
    let transforms = must_json_array(
        &node["transformations"],
        "field_mapping node should contain transformations",
    );
    assert_eq!(transforms.len(), EXPECTED_FIELD_MAPPING_RENAME_COUNT);
    assert_eq!(transforms[0]["type"], "RenameColumn");
    assert_eq!(transforms[0]["column"], "fname");
    assert_eq!(transforms[0]["params"]["new_name"], "first_name");
    assert_eq!(transforms[1]["type"], "RenameColumn");
    assert_eq!(transforms[1]["column"], "lname");
}

#[test]
fn field_mapping_preset_passes_pipeline_contract() {
    let source = r#"
        let preset = (import "presets/field_mapping.ncl") & {
            mappings = [
                { from = "fname", to = "first_name" },
            ],
        } in
        {
            version = preset.version,
            metadata = preset.metadata,
            io = preset.io,
            pipeline = preset.pipeline,
        }
    "#;
    assert_pipeline_contract_ok(NickelSource {
        source,
        context: "field_mapping preset should pass PipelineStrict contract",
    });
}

#[test]
fn field_mapping_not_exported_fields_absent() {
    let source = r#"
        (import "presets/field_mapping.ncl") & {
            mappings = [{ from = "a", to = "b" }],
        }
    "#;
    let value = evaluate_json(NickelSource {
        source,
        context: "evaluate field_mapping hidden fields",
    });
    assert!(
        value.get("mappings").is_none(),
        "mappings should be not_exported"
    );
}

#[test]
fn field_mapping_missing_mappings_fails_pipeline_contract() {
    let source = r#"
        (import "presets/field_mapping.ncl")
    "#;
    assert_pipeline_contract_err(NickelSource {
        source,
        context: "field_mapping preset without mappings should fail Pipeline contract",
    });
}
