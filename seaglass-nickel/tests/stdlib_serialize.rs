#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Consumer-visible Pipeline/Mapping serialization round trips.

use seaglass_config_nickel::{mapping_to_nickel_with_stdlib, pipeline_to_nickel_with_stdlib};
use serde_json::{Value, json};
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

fn pipeline_nickel(pipeline: &Value, context: &str) -> String {
    must_ok(pipeline_to_nickel_with_stdlib(pipeline), context)
}

fn mapping_nickel(mapping: &Value, context: &str) -> String {
    must_ok(mapping_to_nickel_with_stdlib(mapping), context)
}

#[test]
fn public_pipeline_serializer_preserves_authored_join_and_transform_values() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": { "description": "Joined customers", "name": "customer join" },
        "io": {
            "input_files": ["customers.csv"],
            "output_file": "joined.csv",
            "input_format": "csv",
            "output_format": "csv",
            "delimiter": ";",
            "has_header": true
        },
        "pipeline": [
            {
                "id": "left",
                "name": "Left",
                "input_source": "original",
                "transformations": [
                    {
                        "type": "UpperCase",
                        "column": "name",
                        "description": "Keep this description",
                        "enabled": false,
                        "index": 10
                    },
                    {
                        "type": "Trim",
                        "column": "name",
                        "description": "Trim whitespace from name",
                        "enabled": true,
                        "index": 20
                    }
                ]
            },
            { "id": "right", "name": "Right", "transformations": [] },
            {
                "id": "joined",
                "name": "Joined",
                "input_source": "left",
                "join_source": "right",
                "transformations": [{
                    "type": "Join",
                    "column": "*",
                    "description": "Join on customer name",
                    "enabled": true,
                    "index": 0,
                    "params": {
                        "join_type": "inner",
                        "left_on": "[\"name\"]",
                        "right_on": "[\"name\"]"
                    }
                }]
            }
        ]
    });

    let nickel = pipeline_nickel(&pipeline, "serialize customer join");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_str(&nickel),
        "evaluate public Nickel pipeline serialization",
    );
    assert_eq!(
        restored, pipeline,
        "serialized pipeline changed authored values:\n{nickel}"
    );
    let _strict: Value = must_ok(
        seaglass_config_nickel::evaluate_pipeline_strict_str(&nickel),
        "validate authored join graph after serialization",
    );
}

#[test]
fn public_pipeline_serializer_preserves_literal_interpolation_in_styled_and_raw_documents() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": {"description": "Show %{1 + 1} literally"},
        "pipeline": [],
    });
    let nickel = pipeline_nickel(&pipeline, "serialize literal pipeline description");
    let strict: Value = must_ok(
        seaglass_config_nickel::evaluate_pipeline_strict_str(&nickel),
        "evaluate serialized styled pipeline with literal interpolation",
    );
    assert_eq!(strict, pipeline, "styled pipeline changed literal description:\n{nickel}");

    let mut raw = pipeline;
    raw["metadata"]["opaque%{1 + 1}"] = Value::Null;
    raw["metadata"]["quoted\"\\key%{1 + 1}"] =
        json!("line 1\nline 2\t\r\u{0001}\\\"%{1 + 1}");
    let nickel = pipeline_nickel(&raw, "serialize nullable raw pipeline");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_str(&nickel),
        "evaluate serialized nullable pipeline with literal key",
    );
    assert_eq!(restored, raw, "raw pipeline changed literal strings or null:\n{nickel}");
}

#[test]
fn public_pipeline_serializer_matches_complete_helper_descriptions_with_escaped_content() {
    let column = "na\"me\\é%{1 + 1} to uppercase";
    let pattern = "p\"at\\é%{1 + 1} in ";
    let target = "out\"\\%{1 + 1}";
    let cases = [
        (
            "UpperCase",
            "T.upper",
            Value::Null,
            format!("Convert {column} to uppercase"),
        ),
        (
            "LowerCase",
            "T.lower",
            Value::Null,
            format!("Convert {column} to lowercase"),
        ),
        (
            "Trim",
            "T.trim",
            Value::Null,
            format!("Trim whitespace from {column}"),
        ),
        (
            "RegexReplace",
            "T.regex_replace",
            json!({"pattern": pattern, "replacement": "x"}),
            format!("Replace {pattern} in {column}"),
        ),
        (
            "RenameColumn",
            "T.rename_col",
            json!({"new_name": target}),
            format!("Rename {column} to {target}"),
        ),
    ];
    for (typ, helper, params, default_description) in cases {
        for (description, should_use_helper) in [
            (default_description.clone(), true),
            (format!("{default_description}!"), false),
        ] {
            let mut transform = json!({
                "type": typ,
                "column": column,
                "description": description,
                "enabled": true,
                "index": 0,
            });
            if !params.is_null() {
                transform["params"] = params.clone();
            }
            let pipeline = json!({
                "version": "0.1.0",
                "metadata": {"description": "Exact descriptions"},
                "pipeline": [{"id": "description", "name": "Description", "transformations": [transform]}],
            });
            let nickel = pipeline_nickel(&pipeline, "serialize adversarial description");
            assert_eq!(
                nickel.contains(helper),
                should_use_helper,
                "wrong helper classification for {typ}: {nickel}"
            );
            let restored: Value = must_ok(
                seaglass_config_nickel::evaluate_str(&nickel),
                "evaluate adversarial pipeline description",
            );
            assert_eq!(restored, pipeline, "{typ} description changed:\n{nickel}");
        }
    }
}

#[test]
fn strict_pipeline_rejects_nonstring_transform_params_and_preserves_typed_values() {
    let source = |params: &str| format!(
        r#"{{
          version = "0.1.0",
          pipeline = [{{
            id = "date",
            name = "Date",
            transformations = [{{
              "type" = "AddDays",
              column = "date",
              description = "Shift",
              index = 0,
              params = {{ days = {params} }},
            }}],
          }}],
        }}"#
    );
    for param in ["9007199254740991", "9007199254 * 1000000 + 740993", "1e100"] {
        let strict = seaglass_config_nickel::evaluate_pipeline_strict_str::<Value>(&source(param));
        assert!(
            strict.is_err(),
            "strict pipeline accepted numeric param {param} unusable by the string-valued runtime"
        );
    }

    let valid = json!({
        "version": "0.1.0",
        "pipeline": [{
            "id": "date",
            "name": "Date",
            "position": {"x": 1e20, "y": -0.125},
            "transformations": [{
                "type": "AddDays",
                "column": "date",
                "description": "Shift",
                "index": 0,
                "params": {"days": "9007199254740993", "label": "1e100"},
            }],
        }],
    });
    let nickel = pipeline_nickel(&valid, "serialize typed string params");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_pipeline_strict_str(&nickel),
        "accept typed transformation params and f32 editor positions",
    );
    assert_eq!(restored, valid);

    #[cfg(feature = "registry-contracts")]
    {
        let typed: seaglass_types::pipeline::Pipeline = must_ok(
            seaglass_config_nickel::evaluate_pipeline_strict_str(&nickel),
            "load the same string parameters into the actual runtime Pipeline type",
        );
        assert_eq!(
            typed.pipeline[0].transformations[0].params.as_ref().unwrap()["days"],
            "9007199254740993"
        );
    }
}

#[test]
fn public_mapping_serializer_preserves_literal_interpolation_in_qualified_records() {
    let mapping = json!({
        "metadata": {"name": "Map %{1 + 1} literally", "version": "1.0"},
        "source": {"format": "csv"},
        "target": {"format": "csv"},
        "mappings": [{
            "source_field": "Name%{1 + 1}",
            "target_field": "name",
            "transformation_type": "LowerCase",
        }],
    });
    let nickel = mapping_nickel(&mapping, "serialize mapping with literal interpolation");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_mapping_strict_str(&nickel),
        "evaluate serialized mapping with literal interpolation",
    );
    assert_eq!(restored, mapping, "mapping changed literal strings:\n{nickel}");
}
#[test]
fn public_pipeline_serializer_preserves_each_wrapper_boundary() {
    let canonical = json!({
        "version": "0.1.0",
        "metadata": { "description": "Exact helper values" },
        "io": {
            "input_files": ["input.csv"],
            "output_file": "output.csv",
            "input_format": "csv",
            "output_format": "csv",
            "delimiter": ",",
            "has_header": true
        },
        "pipeline": [
            {
                "id": "first",
                "name": "First",
                "transformations": [{
                    "type": "UpperCase",
                    "column": "name",
                    "description": "Convert name to uppercase",
                    "enabled": true,
                    "index": 0
                }]
            },
            {
                "id": "second",
                "name": "Second",
                "input_source": "original",
                "transformations": [{
                    "type": "Split",
                    "column": "name",
                    "description": "Split name",
                    "enabled": true,
                    "index": 0,
                    "params": { "delimiter": " ", "index": "0" }
                }]
            }
        ]
    });
    let variants = [
        canonical.clone(),
        {
            let mut variant = canonical.clone();
            variant["pipeline"][0]["transformations"][0] = json!({
                "type": "Round",
                "column": "price",
                "description": "Round price to 0 places",
                "enabled": true,
                "index": 0,
                "params": { "decimals": "0" }
            });
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["pipeline"][0]["transformations"][0] = json!({
                "type": "Add",
                "column": "price",
                "description": "Add 10 to price",
                "enabled": true,
                "index": 0,
                "params": { "value": "10" }
            });
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["metadata"]["author"] = json!("authored");
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["io"]["delimiter"] = json!(";");
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["io"]["encoding"] = json!("utf-8");
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["pipeline"][1]["join_source"] = json!("first");
            variant["pipeline"][1]["transformations"][0] = json!({
                "type": "Join",
                "column": "*",
                "description": "Join on name",
                "enabled": true,
                "index": 0,
                "params": {
                    "join_type": "inner",
                    "left_on": "[\"name\"]",
                    "right_on": "[\"name\"]"
                }
            });
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["pipeline"][0]["note"] = json!("retain node metadata");
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["pipeline"][0]["transformations"][0]["description"] =
                json!("Keep authored description");
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["pipeline"][0]["transformations"][0]["params"] = json!({"unexpected": "keep"});
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["pipeline"][0]["transformations"][0]["index"] = json!(40);
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["pipeline"][0]["transformations"][0]["enabled"] = json!(false);
            variant
        },
        {
            let mut variant = canonical.clone();
            variant["pipeline"][0]["optional_note"] = Value::Null;
            variant
        },
    ];
    for variant in variants {
        let nickel = pipeline_nickel(&variant, "serialize wrapper boundary");
        let restored: Value = must_ok(
            seaglass_config_nickel::evaluate_str(&nickel),
            "evaluate serialized wrapper boundary",
        );
        assert_eq!(
            restored, variant,
            "serializer discarded authored values:\n{nickel}"
        );
    }
}

#[test]
fn public_mapping_serializer_keeps_noncanonical_records() {
    let mapping = json!({
        "metadata": { "name": "Round-trip" },
        "source": { "name": "input" },
        "target": { "name": "output" },
        "mappings": [
            {
                "source_field": "name",
                "target_field": "NAME",
                "transformation_type": "UpperCase",
                "description": "retain"
            },
            {
                "source_field": "id",
                "target_field": "new_id",
                "transformation_type": "RenameColumn",
                "params": { "new_name": "authored_id" }
            },
            {
                "source_field": "legacy",
                "target_field": "renamed",
                "transformation_type": "Rename",
                "params": {"opaque": {"literal": "%{1 + 1}", "empty": null}}
            }
        ]
    });
    let nickel = mapping_nickel(&mapping, "serialize mapping with authored fields");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_str(&nickel),
        "evaluate serialized mapping",
    );
    assert_eq!(
        restored, mapping,
        "serializer discarded mapping fields:\n{nickel}"
    );

    let mut with_extra = mapping;
    with_extra["owner"] = json!("customer-team");
    let nickel = mapping_nickel(&with_extra, "serialize mapping with extra root field");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_str(&nickel),
        "evaluate serialized mapping root",
    );
    assert_eq!(
        restored, with_extra,
        "serializer discarded mapping root fields:\n{nickel}"
    );

    let mut with_null = with_extra;
    with_null["validation"] = Value::Null;
    let nickel = mapping_nickel(&with_null, "serialize mapping with nullable field");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_str(&nickel),
        "evaluate serialized nullable mapping",
    );
    assert_eq!(
        restored, with_null,
        "serializer discarded nullable mapping field:\n{nickel}"
    );
}

#[test]
fn unsupported_pipeline_value_map_serializes_without_a_broken_helper() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": {"description": "preserve non-executable transform"},
        "pipeline": [{
            "id": "n1",
            "name": "Value map",
            "transformations": [{
                "type": "ValueMap",
                "column": "status",
                "index": 0,
                "enabled": true,
                "params": {"mappings": r#"{"active":"enabled"}"#, "default": "unknown"},
            }],
        }],
    });
    let nickel = pipeline_nickel(&pipeline, "serialize unsupported pipeline ValueMap");
    let restored: Value = seaglass_config_nickel::evaluate_str(&nickel)
        .expect("serialized pipeline record should still evaluate");
    assert_eq!(
        restored, pipeline,
        "unsupported transform changed:\n{nickel}"
    );
}

#[test]
fn fill_null_serializers_preserve_registered_value_parameter() {
    let pipeline = json!({
        "version": "1.0.0",
        "metadata": {"name": "Fill values", "description": "Pipeline FillNull"},
        "pipeline": [{
            "id": "fill",
            "name": "Fill",
            "input_source": "original",
            "transformations": [{
                "type": "FillNull",
                "column": "age",
                "description": "Fill missing age",
                "index": 0,
                "enabled": true,
                "params": {"value": "0"},
            }],
        }],
    });
    let emitted = pipeline_nickel(&pipeline, "serialize pipeline FillNull");
    let restored: Value = seaglass_config_nickel::evaluate_pipeline_strict_str(&emitted)
        .expect("pipeline FillNull must satisfy strict graph contracts");
    assert_eq!(
        restored["pipeline"][0]["transformations"][0]["params"],
        pipeline["pipeline"][0]["transformations"][0]["params"],
    );

    let mapping = json!({
        "metadata": {"name": "Fill", "version": "1.0"},
        "source": {"format": "csv"},
        "target": {"format": "csv"},
        "mappings": [{
            "source_field": "age",
            "target_field": "age",
            "transformation_type": "FillNull",
            "params": {"value": "unknown"},
        }],
    });
    let emitted = mapping_nickel(&mapping, "serialize mapping FillNull");
    let restored: Value = seaglass_config_nickel::evaluate_mapping_strict_str(&emitted)
        .expect("mapping FillNull must satisfy strict mapping contracts");
    assert_eq!(restored, mapping, "serializer changed FillNull value:\n{emitted}");

    let mut invalid = mapping;
    invalid["mappings"][0]["params"] = json!({"default": "unknown"});
    let emitted = mapping_nickel(&invalid, "serialize invalid FillNull parameter");
    let raw: Value = seaglass_config_nickel::evaluate_str(&emitted)
        .expect("serializer must not invent the registered value parameter");
    assert_eq!(raw, invalid, "serializer changed invalid input:\n{emitted}");
    assert!(
        seaglass_config_nickel::evaluate_mapping_strict_str::<Value>(&emitted).is_err(),
        "strict mapping must reject stale FillNull parameter",
    );
}

#[test]
fn numeric_serializers_preserve_pipeline_and_mapping_semantics() {
    let pipeline = json!({
        "version": "0.1.0",
        "metadata": {"description": "Numeric values"},
        "pipeline": [{
            "id": "numbers",
            "name": "Numbers",
            "transformations": [
                {
                    "type": "Round",
                    "column": "price",
                    "description": "Round price to 0 places",
                    "enabled": true,
                    "index": 0,
                    "params": {"decimals": "0"}
                },
                {
                    "type": "Add",
                    "column": "price",
                    "description": "Add 10 to price",
                    "enabled": true,
                    "index": 1,
                    "params": {"value": "10"}
                }
            ]
        }]
    });
    let nickel = pipeline_nickel(&pipeline, "serialize numeric pipeline");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_str(&nickel),
        "evaluate numeric pipeline",
    );
    assert_eq!(restored, pipeline, "numeric pipeline changed:\n{nickel}");

    let mut outside_round_domain = pipeline;
    outside_round_domain["pipeline"][0]["transformations"][0]["description"] =
        json!("Round price to 11 places");
    outside_round_domain["pipeline"][0]["transformations"][0]["params"]["decimals"] = json!("11");
    let nickel = pipeline_nickel(&outside_round_domain, "serialize invalid round record");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_str(&nickel),
        "preserve invalid round record without calling helper",
    );
    assert_eq!(restored, outside_round_domain);

    let mapping = json!({
        "metadata": {"name": "Numeric"},
        "source": {"name": "input"},
        "target": {"name": "output"},
        "mappings": [{
            "source_field": "price",
            "target_field": "rounded",
            "transformation_type": "Round",
            "params": {"decimals": "2"}
        }]
    });
    let nickel = mapping_nickel(&mapping, "serialize mapping round");
    let restored: Value = must_ok(
        seaglass_config_nickel::evaluate_str(&nickel),
        "evaluate mapping round",
    );
    assert_eq!(restored, mapping);
}

#[test]
fn public_mapping_serializer_keeps_round_and_split_parameter_types() {
    for (transform, numeric_params, string_params) in [
        ("Round", json!({"decimals": 2}), json!({"decimals": "2"})),
        (
            "Split",
            json!({"delimiter": " ", "index": 0}),
            json!({"delimiter": " ", "index": "0"}),
        ),
    ] {
        let mut mapping = json!({
            "metadata": {"name": "Numeric helper", "version": "1.0"},
            "source": {"format": "csv"},
            "target": {"format": "csv"},
            "mappings": [{
                "source_field": "Name",
                "target_field": "result",
                "transformation_type": transform,
                "params": numeric_params,
            }],
        });
        let emitted = mapping_nickel(&mapping, "serialize typed mapping integer");
        let restored: Value = must_ok(
            seaglass_config_nickel::evaluate_mapping_strict_str(&emitted),
            "evaluate typed mapping helper under strict contract",
        );
        assert_eq!(restored, mapping, "{transform} changed numeric params:\n{emitted}");

        mapping["mappings"][0]["params"] = string_params;
        let emitted = mapping_nickel(&mapping, "preserve string-valued mapping parameter");
        let restored: Value = must_ok(
            seaglass_config_nickel::evaluate_str(&emitted),
            "evaluate raw mapping with string-valued numeric parameter",
        );
        assert_eq!(restored, mapping, "{transform} changed string params:\n{emitted}");
    }
}
