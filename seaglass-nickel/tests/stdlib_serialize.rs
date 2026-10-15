#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for stdlib_serialize — Pipeline/Mapping → idiomatic Nickel with stdlib helpers.

use seaglass_config_nickel::{
    mapping_to_nickel_with_stdlib as config_mapping_to_nickel_with_stdlib,
    pipeline_to_nickel_with_stdlib as config_pipeline_to_nickel_with_stdlib,
};
use seaglass_nickel::mapping_to_nickel_with_stdlib;
use seaglass_nickel::pipeline_to_nickel_with_stdlib;
use serde_json::{json, Value};
use std::fmt::Display;
use std::path::Path;

const LOCAL_SERIALIZER_SOURCE: &str = "stdlib_serialize.rs";
const SRC_DIR: &str = "src";

fn must_ok<T, E: Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn pipeline_nickel(pipeline: &Value, context: &str) -> String {
    must_ok(pipeline_to_nickel_with_stdlib(pipeline), context)
}

fn mapping_nickel(mapping: &Value, context: &str) -> String {
    must_ok(mapping_to_nickel_with_stdlib(mapping), context)
}

fn config_pipeline_nickel(pipeline: &Value, context: &str) -> String {
    must_ok(config_pipeline_to_nickel_with_stdlib(pipeline), context)
}

fn config_mapping_nickel(mapping: &Value, context: &str) -> String {
    must_ok(config_mapping_to_nickel_with_stdlib(mapping), context)
}

fn assert_facade_pipeline_matches_config(pipeline: &Value, context: &str) -> String {
    let facade = pipeline_nickel(pipeline, context);
    let config = config_pipeline_nickel(pipeline, context);
    assert_eq!(
        facade, config,
        "{context}: facade should delegate to config owner"
    );
    facade
}

fn assert_facade_mapping_matches_config(mapping: &Value, context: &str) -> String {
    let facade = mapping_nickel(mapping, context);
    let config = config_mapping_nickel(mapping, context);
    assert_eq!(
        facade, config,
        "{context}: facade should delegate to config owner"
    );
    facade
}

#[test]
fn facade_serializer_matches_config_owner_for_supported_transform() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "facade" },
        "pipeline": [{
            "id": "node_1",
            "name": "Clean",
            "transformations": [{
                "type": "UpperCase",
                "column": "name",
                "index": 0,
                "enabled": true,
            }]
        }]
    });

    let nickel = assert_facade_pipeline_matches_config(&pipeline, "serialize supported transform");
    assert!(nickel.contains("T.upper \"name\""));
}

#[test]
fn facade_serializer_matches_config_owner_for_invalid_args_fallback() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "invalid args" },
        "pipeline": [{
            "id": "node_1",
            "name": "Split",
            "transformations": [{
                "type": "Split",
                "column": "full_name",
                "index": 0,
                "enabled": true,
                "params": { "delimiter": " ", "index": "not-an-int" },
            }]
        }]
    });

    let nickel =
        assert_facade_pipeline_matches_config(&pipeline, "serialize invalid args fallback");
    assert!(!nickel.contains("T.split"));
    assert!(nickel.contains("not-an-int"));
}

#[test]
fn facade_serializer_matches_config_owner_for_unknown_mapping_fallback() {
    let mapping = json!({
        "metadata": { "name": "facade" },
        "mappings": [{
            "source_field": "data",
            "target_field": "result",
            "transformation_type": "CustomPlugin",
        }]
    });

    let nickel =
        assert_facade_mapping_matches_config(&mapping, "serialize unknown mapping fallback");
    assert!(!nickel.contains("let M ="));
    assert!(nickel.contains("CustomPlugin"));
}

#[test]
fn nickel_crate_does_not_carry_local_serializer_copy() {
    let local_source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(SRC_DIR)
        .join(LOCAL_SERIALIZER_SOURCE);

    assert!(
        !local_source.exists(),
        "seaglass-nickel should re-export seaglass-config-nickel stdlib serialization instead of carrying a local copy at {}",
        local_source.display()
    );
}

// ---------------------------------------------------------------------------
// Pipeline serialization
// ---------------------------------------------------------------------------

#[test]
fn empty_pipeline() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "empty" },
        "pipeline": []
    });
    let nickel = pipeline_nickel(&pipeline, "serialize empty pipeline");
    assert!(nickel.contains("P.pipeline"));
    assert!(nickel.contains("\"empty\""));
    assert!(nickel.contains("[]"));
}

#[test]
fn uppercase_transform_uses_stdlib() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "pipeline": [{
            "id": "node_1",
            "name": "Clean",
            "transformations": [{
                "type": "UpperCase",
                "column": "name",
                "index": 0,
                "enabled": true,
            }]
        }]
    });
    let nickel = pipeline_nickel(&pipeline, "serialize uppercase transform pipeline");
    assert!(
        nickel.contains("T.upper \"name\""),
        "should use T.upper: {nickel}"
    );
    assert!(nickel.contains("let T = import \"transforms.ncl\""));
}

#[test]
fn lowercase_transform_uses_stdlib() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "pipeline": [{
            "id": "n1",
            "name": "Lower",
            "transformations": [{
                "type": "LowerCase",
                "column": "email",
                "index": 0,
                "enabled": true,
            }]
        }]
    });
    let nickel = pipeline_nickel(&pipeline, "serialize lowercase transform pipeline");
    assert!(nickel.contains("T.lower \"email\""));
}

#[test]
fn trim_transform_uses_stdlib() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "pipeline": [{
            "id": "n1",
            "name": "Trim",
            "transformations": [{
                "type": "Trim",
                "column": "address",
                "index": 0,
                "enabled": true,
            }]
        }]
    });
    let nickel = pipeline_nickel(&pipeline, "serialize trim transform pipeline");
    assert!(nickel.contains("T.trim \"address\""));
}

#[test]
fn regex_replace_uses_stdlib() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "pipeline": [{
            "id": "n1",
            "name": "Replace",
            "transformations": [{
                "type": "RegexReplace",
                "column": "phone",
                "index": 0,
                "enabled": true,
                "params": { "pattern": "\\d{3}", "replacement": "XXX" },
            }]
        }]
    });
    let nickel = pipeline_nickel(&pipeline, "serialize regex replace pipeline");
    assert!(nickel.contains("T.replace \"phone\""));
}

#[test]
fn split_transform_uses_stdlib() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "pipeline": [{
            "id": "n1",
            "name": "Split",
            "transformations": [{
                "type": "Split",
                "column": "full_name",
                "index": 0,
                "enabled": true,
                "params": { "delimiter": " ", "index": "0" },
            }]
        }]
    });
    let nickel = pipeline_nickel(&pipeline, "serialize split transform pipeline");
    assert!(nickel.contains("T.split \"full_name\" \" \" 0"));
}

#[test]
fn disabled_transform_falls_back_to_flat() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "pipeline": [{
            "id": "n1",
            "name": "Disabled",
            "transformations": [{
                "type": "UpperCase",
                "column": "name",
                "index": 0,
                "enabled": false,
            }]
        }]
    });
    debug_assert_eq!(
        pipeline["pipeline"][0]["transformations"][0]["enabled"],
        false
    );
    debug_assert_eq!(
        pipeline["pipeline"][0]["transformations"][0]["type"],
        "UpperCase"
    );
    let nickel = pipeline_nickel(&pipeline, "serialize disabled transform pipeline");
    assert!(
        !nickel.contains("T.upper"),
        "disabled transforms should not use stdlib: {nickel}"
    );
}

#[test]
fn where_clause_prevents_stdlib() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "pipeline": [{
            "id": "n1",
            "name": "Filtered",
            "transformations": [{
                "type": "UpperCase",
                "column": "name",
                "index": 0,
                "enabled": true,
                "where_clause": "age > 18",
            }]
        }]
    });
    debug_assert!(pipeline["pipeline"][0]["transformations"][0]
        .get("where_clause")
        .is_some());
    debug_assert_eq!(
        pipeline["pipeline"][0]["transformations"][0]["enabled"],
        true
    );
    let nickel = pipeline_nickel(&pipeline, "serialize where-clause pipeline");
    assert!(
        !nickel.contains("T.upper"),
        "transforms with where_clause should not use stdlib"
    );
}

#[test]
fn node_with_input_source_uses_node_from() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "pipeline": [
            {
                "id": "n1",
                "name": "First",
                "transformations": [],
            },
            {
                "id": "n2",
                "name": "Second",
                "input_source": "n1",
                "transformations": [],
            }
        ]
    });
    debug_assert_eq!(
        pipeline["pipeline"].as_array().map(|nodes| nodes.len()),
        Some(2)
    );
    debug_assert_eq!(pipeline["pipeline"][1]["input_source"], "n1");
    let nickel = pipeline_nickel(&pipeline, "serialize chained-node pipeline");
    assert!(
        nickel.contains("P.node_from"),
        "chained node should use P.node_from: {nickel}"
    );
}

#[test]
fn csv_io_uses_stdlib() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "io": {
            "input_files": ["data.csv"],
            "output_file": "out.csv",
            "input_format": "csv",
            "output_format": "csv",
            "has_header": true,
        },
        "pipeline": []
    });
    let nickel = pipeline_nickel(&pipeline, "serialize csv io pipeline");
    assert!(nickel.contains("P.csv_io"), "should use P.csv_io: {nickel}");
    assert!(nickel.contains("\"data.csv\""));
    assert!(nickel.contains("\"out.csv\""));
}

#[test]
fn non_csv_io_skips_csv_io_helper() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "io": {
            "input_files": ["data.json"],
            "output_file": "out.json",
            "input_format": "json",
            "output_format": "json",
            "has_header": false,
        },
        "pipeline": []
    });
    let nickel = pipeline_nickel(&pipeline, "serialize non-csv io pipeline");
    assert!(!nickel.contains("P.csv_io"));
}

#[test]
fn no_metadata_falls_back_to_flat_record() {
    let pipeline = json!({
        "version": "0.1.0",
        "pipeline": [{
            "id": "n1",
            "name": "Node",
            "transformations": [],
        }]
    });
    let nickel = pipeline_nickel(&pipeline, "serialize pipeline without metadata");
    assert!(!nickel.contains("P.pipeline"));
}

#[test]
fn complex_metadata_falls_back_to_flat() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": {
            "description": "test",
            "author": "user",
            "tags": ["prod"],
        },
        "pipeline": []
    });
    let nickel = pipeline_nickel(&pipeline, "serialize complex metadata pipeline");
    assert!(!nickel.contains("P.pipeline"));
}

#[test]
fn no_transforms_import_when_not_needed() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "empty" },
        "pipeline": []
    });
    let nickel = pipeline_nickel(&pipeline, "serialize transform-free pipeline");
    assert!(!nickel.contains("let T ="));
}

#[test]
fn string_escaping_in_output() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "test" },
        "pipeline": [{
            "id": "n1",
            "name": "Escape",
            "transformations": [{
                "type": "RegexReplace",
                "column": "data",
                "index": 0,
                "enabled": true,
                "params": { "pattern": "a\"b", "replacement": "c\\d" },
            }]
        }]
    });
    let nickel = pipeline_nickel(&pipeline, "serialize escaped-string pipeline");
    assert!(nickel.contains("a\\\"b"));
    assert!(nickel.contains("c\\\\d"));
}

// ---------------------------------------------------------------------------
// Mapping serialization
// ---------------------------------------------------------------------------

#[test]
fn rename_mapping_uses_stdlib() {
    let mapping = json!({
        "metadata": { "name": "test" },
        "mappings": [{
            "source_field": "old_name",
            "target_field": "new_name",
            "transformation_type": "RenameColumn",
        }]
    });
    let nickel = mapping_nickel(&mapping, "serialize rename mapping");
    assert!(nickel.contains("M.rename \"old_name\" \"new_name\""));
    assert!(nickel.contains("let M = import \"mappings.ncl\""));
}

#[test]
fn lower_mapping_uses_stdlib() {
    let mapping = json!({
        "metadata": { "name": "test" },
        "mappings": [{
            "source_field": "EMAIL",
            "target_field": "email",
            "transformation_type": "LowerCase",
        }]
    });
    let nickel = mapping_nickel(&mapping, "serialize lower mapping");
    assert!(nickel.contains("M.lower \"EMAIL\" \"email\""));
}

#[test]
fn mapping_string_escaping_in_output() {
    let mapping = json!({
        "metadata": { "name": "escape" },
        "mappings": [{
            "source_field": "old\"name",
            "target_field": "new\\name",
            "transformation_type": "LowerCase",
        }]
    });
    let nickel = mapping_nickel(&mapping, "serialize escaped mapping fields");
    assert!(nickel.contains("M.lower \"old\\\"name\" \"new\\\\name\""));
}

#[test]
fn mapping_with_where_clause_falls_back() {
    let mapping = json!({
        "metadata": { "name": "test" },
        "mappings": [{
            "source_field": "name",
            "target_field": "name_upper",
            "transformation_type": "UpperCase",
            "where_clause": "active = true",
        }]
    });
    let nickel = mapping_nickel(&mapping, "serialize where-clause mapping");
    assert!(
        !nickel.contains("M.upper"),
        "where_clause should prevent stdlib usage"
    );
    assert!(!nickel.contains("let M ="));
}

#[test]
fn unknown_mapping_type_falls_back() {
    let mapping = json!({
        "metadata": { "name": "test" },
        "mappings": [{
            "source_field": "data",
            "target_field": "result",
            "transformation_type": "CustomPlugin",
        }]
    });
    let nickel = mapping_nickel(&mapping, "serialize unknown mapping type");
    assert!(!nickel.contains("let M ="));
}

#[test]
fn invalid_mapping_argument_type_falls_back() {
    let mapping = json!({
        "metadata": { "name": "invalid args" },
        "mappings": [{
            "source_field": "full_name",
            "target_field": "first_name",
            "transformation_type": "Split",
            "params": { "delimiter": " ", "index": "not-an-int" },
        }]
    });
    let nickel = mapping_nickel(&mapping, "serialize invalid mapping args");
    assert!(!nickel.contains("M.split"));
    assert!(!nickel.contains("let M ="));
    assert!(nickel.contains("not-an-int"));
}

#[test]
fn missing_mapping_source_field_falls_back() {
    let mapping = json!({
        "metadata": { "name": "missing source" },
        "mappings": [{
            "target_field": "result",
            "transformation_type": "LowerCase",
        }]
    });
    let nickel = mapping_nickel(&mapping, "serialize missing source mapping");
    assert!(!nickel.contains("M.lower"));
    assert!(!nickel.contains("let M ="));
    assert!(nickel.contains("target_field"));
}

#[test]
fn unsupported_mapping_stdlib_call_falls_back() {
    let mapping = json!({
        "metadata": { "name": "unsupported" },
        "mappings": [{
            "source_field": "amount",
            "target_field": "amount_bucket",
            "transformation_type": "ConditionalSplit",
            "params": { "where_clause": "amount > 10" },
        }]
    });
    let nickel = mapping_nickel(&mapping, "serialize unsupported mapping stdlib call");
    assert!(!nickel.contains("let M ="));
    assert!(nickel.contains("ConditionalSplit"));
}

#[test]
fn malformed_mapping_item_falls_back_to_raw_value() {
    let mapping = json!({
        "metadata": { "name": "malformed item" },
        "mappings": ["not-a-record"]
    });
    let nickel = mapping_nickel(&mapping, "serialize malformed mapping item");
    assert!(!nickel.contains("let M ="));
    assert!(nickel.contains("not-a-record"));
}

#[test]
fn empty_mappings_array() {
    let mapping = json!({
        "metadata": { "name": "test" },
        "mappings": []
    });
    let nickel = mapping_nickel(&mapping, "serialize empty mappings");
    assert!(nickel.contains("mappings = ["));
    assert!(!nickel.contains("let M ="));
}

#[test]
fn mixed_stdlib_and_fallback_mappings() {
    let mapping = json!({
        "metadata": { "name": "test" },
        "mappings": [
            {
                "source_field": "name",
                "target_field": "NAME",
                "transformation_type": "UpperCase",
            },
            {
                "source_field": "data",
                "target_field": "result",
                "transformation_type": "CustomPlugin",
            }
        ]
    });
    let nickel = mapping_nickel(&mapping, "serialize mixed mapping set");
    assert!(nickel.contains("M.upper \"name\" \"NAME\""));
    assert!(nickel.contains("let M ="));
}
