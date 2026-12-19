#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for bridge::nickel_export — pure Nickel generation from transformations

use seaglass_mapping::bridge::nickel_export::generate_export_nickel;
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::{OutputMode, Transformation};
use std::collections::{HashMap, HashSet};
use std::sync::Once;

struct TransformDef<'a> {
    type_name: &'a str,
    column: &'a str,
    params: Option<HashMap<String, String>>,
}

fn make_transform(def: TransformDef<'_>) -> (usize, Transformation) {
    (
        0,
        Transformation {
            type_name: def
                .type_name
                .parse::<TransformationType>()
                .unwrap_or(TransformationType::UpperCase),
            column: def.column.to_string(),
            description: String::new(),
            enabled: true,
            params: def.params,
            where_clause: None,
            validate: None,
            index: 0,
            output_mode: OutputMode::Replace,
        },
    )
}

fn params(pairs: &[(&str, &str)]) -> Option<HashMap<String, String>> {
    Some(
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    )
}

fn initialize_mapping_registry() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        seaglass_transformations::init::try_init_builtin_transformations()
            .expect("built-in transformations should initialize");
        seaglass_mapping::bridge::register_mapping_transformations()
            .expect("mapping transformations should initialize");
    });
}

// --- Nickel structure ---

#[test]
fn export_nickel_has_stdlib_import() {
    let nickel = generate_export_nickel("TestNode".into(), &[], &HashSet::new());
    assert!(nickel.contains("let M ="), "should import mappings stdlib");
}

#[test]
fn export_nickel_has_metadata() {
    let nickel = generate_export_nickel("MyNode".into(), &[], &HashSet::new());
    assert!(nickel.contains("metadata ="));
    assert!(nickel.contains("MyNode Mappings"));
}

#[test]
fn export_nickel_empty_transformations() {
    let nickel = generate_export_nickel("Empty".into(), &[], &HashSet::new());
    assert!(nickel.contains("# No mappings selected"));
}

// --- Transformation types ---

#[test]
fn export_nickel_rename() {
    let t = make_transform(TransformDef {
        type_name: "RenameColumn",
        column: "old_col",
        params: params(&[("new_name", "new_col")]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains("M.rename \"old_col\" \"new_col\""));
}

#[test]
fn export_nickel_uppercase() {
    let t = make_transform(TransformDef {
        type_name: "UpperCase",
        column: "name",
        params: params(&[("target_field", "NAME")]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains("M.upper \"name\" \"NAME\""));
}

#[test]
fn export_nickel_lowercase() {
    let t = make_transform(TransformDef {
        type_name: "LowerCase",
        column: "email",
        params: params(&[("target_field", "email_lower")]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains("M.lower \"email\" \"email_lower\""));
}

#[test]
fn export_nickel_trim() {
    let t = make_transform(TransformDef {
        type_name: "Trim",
        column: "name",
        params: params(&[("target_field", "name_trimmed")]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains("M.trim \"name\" \"name_trimmed\""));
}

#[test]
fn export_nickel_length() {
    let t = make_transform(TransformDef {
        type_name: "Length",
        column: "desc",
        params: params(&[("target_field", "desc_len")]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains("M.length \"desc\" \"desc_len\""));
}

#[test]
fn export_nickel_split() {
    let t = make_transform(TransformDef {
        type_name: "Split",
        column: "full_name",
        params: params(&[
            ("target_field", "first"),
            ("delimiter", " "),
            ("index", "0"),
        ]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains("M.split \"full_name\" \"first\" \" \" 0"));
}

#[test]
fn export_nickel_regex_replace() {
    let t = make_transform(TransformDef {
        type_name: "RegexReplace",
        column: "phone",
        params: params(&[
            ("target_field", "phone"),
            ("pattern", "\\d"),
            ("replacement", "X"),
        ]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains("M.regex_replace"));
    assert!(nickel.contains("phone"));
}

#[test]
fn export_nickel_parse_date() {
    let t = make_transform(TransformDef {
        type_name: "ParseDate",
        column: "date_col",
        params: params(&[("target_field", "parsed"), ("format", "%m/%d/%Y")]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    let doc: serde_json::Value = seaglass_config_nickel::evaluate_mapping_strict_str(&nickel)
        .expect("date-format export should satisfy the strict mapping contract");
    assert_eq!(doc["mappings"][0]["target_field"], "parsed");
    assert_eq!(doc["mappings"][0]["params"]["format"], "%m/%d/%Y");
}

#[test]
fn export_nickel_value_map_preserves_typed_keys_and_destination() {
    let t = make_transform(TransformDef {
        type_name: "ValueMap",
        column: "status",
        params: params(&[
            ("target_field", "status_label"),
            ("mappings", r#"{"a b":"one","quo\"te":"%{unbound}","line\nkey":"value\nnext"}"#),
            ("default", "unknown"),
        ]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    let doc: serde_json::Value = seaglass_config_nickel::evaluate_mapping_strict_str(&nickel)
        .expect("typed export should evaluate as a strict MappingDocument");
    let field = &doc["mappings"][0];
    assert_eq!(field["target_field"], "status_label");
    assert_eq!(field["params"]["default"], "unknown");
    let mappings = field["params"]["mappings"]
        .as_str()
        .expect("mappings JSON string");
    let map: serde_json::Value =
        serde_json::from_str(mappings).expect("typed mappings should be valid JSON");
    assert_eq!(map["a b"], "one");
    assert_eq!(map["quo\"te"], "%{unbound}");
    assert_eq!(map["line\nkey"], "value\nnext");
}

#[test]
fn export_nickel_value_map_fallback_preserves_original_wire_parameters() {
    for params in [
        params(&[("target_field", "status_label"), ("mappings", r#"{"one":1,"flag":true}"#), ("default", "unknown")]),
        params(&[("target_field", "status_label"), ("mappings", "{broken%{missing}"), ("default", "unknown")]),
        params(&[("target_field", "status_label"), ("mappings", r#"{"one":"mapped"}"#)]),
    ] {
        let expected = params.clone().expect("case must include parameters");
        let t = make_transform(TransformDef {
            type_name: "ValueMap",
            column: "status",
            params,
        });
        let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
        let doc: serde_json::Value = seaglass_config_nickel::evaluate_mapping_strict_str(&nickel)
            .expect("raw export should evaluate as a strict MappingDocument");
        let field = &doc["mappings"][0];
        assert_eq!(field["target_field"], "status_label");
        for (key, value) in &expected {
            if key != "target_field" {
                assert_eq!(field["params"][key.as_str()], value.as_str());
            }
        }
        assert!(field["params"].get("target_field").is_none());
        assert_eq!(field["params"].as_object().expect("params record").len(), expected.len() - 1);
    }
    let missing = make_transform(TransformDef {
        type_name: "ValueMap",
        column: "status",
        params: params(&[("target_field", "status_label"), ("default", "unknown")]),
    });
    let nickel = generate_export_nickel("N".into(), &[missing], &HashSet::new());
    let raw: serde_json::Value = seaglass_config_nickel::evaluate_str(&nickel)
        .expect("raw document should not invent missing mappings");
    assert_eq!(raw["mappings"][0]["target_field"], "status_label");
    assert!(raw["mappings"][0]["params"].get("mappings").is_none());
    assert!(
        seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(&nickel)
            .is_err(),
        "strict mapping must reject missing mappings"
    );
    let extra = make_transform(TransformDef {
        type_name: "ValueMap",
        column: "status",
        params: params(&[
            ("target_field", "status_label"),
            ("mappings", "{}"),
            ("default", "unknown"),
            ("odd key", "opaque"),
        ]),
    });
    let nickel = generate_export_nickel("N".into(), &[extra], &HashSet::new());
    let raw: serde_json::Value = seaglass_config_nickel::evaluate_str(&nickel)
        .expect("unsupported parameters should remain raw Nickel");
    assert_eq!(raw["mappings"][0]["params"]["odd key"], "opaque");
    assert!(
        seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(&nickel)
            .is_err(),
        "strict MappingDocument must reject unsupported parameters"
    );
}

#[test]
fn exported_raw_value_map_executes_numeric_values_without_inventing_a_default() {
    initialize_mapping_registry();
    let transformation = make_transform(TransformDef {
        type_name: "ValueMap",
        column: "status",
        params: params(&[
            ("target_field", "status_label"),
            ("mappings", r#"{"active":1}"#),
        ]),
    });
    let source = generate_export_nickel("N".into(), &[transformation], &HashSet::new());
    let evaluated: serde_json::Value = seaglass_config_nickel::evaluate_mapping_strict_str(&source)
        .expect("raw numeric ValueMap should pass MappingDocument contracts");
    let document: seaglass_types::mapping_schema::MappingDocument =
        serde_json::from_value(evaluated).expect("raw mapping should deserialize");
    let input = polars::df! { "status" => &["active", "unmapped"] }
        .expect("create ValueMap rows");
    let result = seaglass_mapping::executor::MappingExecutor::new(document)
        .execute(input)
        .expect("execute raw ValueMap rows");
    let values: Vec<_> = result
        .column("status_label")
        .expect("mapped target field")
        .str()
        .expect("mapped target strings")
        .iter()
        .collect();
    assert_eq!(values, vec![Some("1"), Some("unmapped")]);

    let malformed = make_transform(TransformDef {
        type_name: "ValueMap",
        column: "status",
        params: params(&[
            ("target_field", "status_label"),
            ("mappings", "{broken%{missing}"),
        ]),
    });
    let source = generate_export_nickel("N".into(), &[malformed], &HashSet::new());
    let evaluated: serde_json::Value = seaglass_config_nickel::evaluate_mapping_strict_str(&source)
        .expect("raw malformed JSON should remain a strict document string");
    let document: seaglass_types::mapping_schema::MappingDocument =
        serde_json::from_value(evaluated).expect("strict document should deserialize");
    let input = polars::df! { "status" => &["active"] }.expect("create malformed map source row");
    assert!(
        seaglass_mapping::executor::MappingExecutor::new(document)
            .execute(input)
            .is_err(),
        "malformed mappings must fail at execution instead of becoming an empty mapping"
    );
}

#[test]
fn exported_binary_concatenate_preserves_comma_in_source_name_and_executes() {
    initialize_mapping_registry();
    let transformation = make_transform(TransformDef {
        type_name: "Concatenate",
        column: "first,name",
        params: params(&[
            ("other_column", "last"),
            ("target_field", "full_name"),
            ("separator", " "),
        ]),
    });
    let nickel = generate_export_nickel("N".into(), &[transformation], &HashSet::new());
    seaglass_config_nickel::evaluate_mapping_strict_str::<
        seaglass_types::mapping_schema::MappingDocument,
    >(&nickel)
    .expect("exported binary concatenate must satisfy strict mapping");
    let document = seaglass_mapping::parser::MappingParser::parse(&nickel)
        .expect("exported mapping must satisfy registry metadata");
    let input = polars::df! {
        "first,name" => &["Ada", "Grace"],
        "last" => &["Lovelace", "Hopper"],
    }.expect("create binary concatenate rows");
    let output = seaglass_mapping::executor::MappingExecutor::new(document)
        .execute(input)
        .expect("execute exported binary concatenate");
    let names = output.column("full_name")
        .expect("mapping output")
        .str()
        .expect("UTF-8 names");
    assert_eq!([names.get(0), names.get(1)], [Some("Ada Lovelace"), Some("Grace Hopper")]);
}

#[test]
fn export_nickel_unknown_type_fallback() {
    let t = make_transform(TransformDef {
        type_name: "UnknownType999",
        column: "col",
        params: params(&[("key", "val")]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    // Fallback produces a plain Nickel record
    assert!(nickel.contains("source_field = \"col\""));
    assert!(nickel.contains("key = \"val\""));
}

// --- Selection filtering ---

#[test]
fn export_nickel_respects_selection() {
    let t0 = (
        0,
        make_transform(TransformDef {
            type_name: "UpperCase",
            column: "a",
            params: None,
        })
        .1,
    );
    let t1 = (
        1,
        make_transform(TransformDef {
            type_name: "LowerCase",
            column: "b",
            params: None,
        })
        .1,
    );
    let selected: HashSet<usize> = [1].into_iter().collect();
    let nickel = generate_export_nickel("N".into(), &[t0, t1], &selected);
    assert!(nickel.contains("M.lower"));
    assert!(!nickel.contains("M.upper"));
}

#[test]
fn export_nickel_empty_selection_exports_all() {
    let t0 = (
        0,
        make_transform(TransformDef {
            type_name: "UpperCase",
            column: "a",
            params: None,
        })
        .1,
    );
    let t1 = (
        1,
        make_transform(TransformDef {
            type_name: "LowerCase",
            column: "b",
            params: None,
        })
        .1,
    );
    let nickel = generate_export_nickel("N".into(), &[t0, t1], &HashSet::new());
    assert!(nickel.contains("M.upper"));
    assert!(nickel.contains("M.lower"));
}

// --- Escaping ---

#[test]
fn export_nickel_escapes_quotes_in_node_name() {
    let nickel = generate_export_nickel("Node \"quoted\"".into(), &[], &HashSet::new());
    assert!(nickel.contains("Node \\\"quoted\\\""));
}

#[test]
fn export_nickel_escapes_backslashes_in_column() {
    let t = make_transform(TransformDef {
        type_name: "UpperCase",
        column: r"path\to\col",
        params: None,
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains(r"path\\to\\col"));
}

#[test]
fn serialized_mapping_fill_null_preserves_literal_fields_through_parser_and_executor() {
    initialize_mapping_registry();
    let mapping = serde_json::json!({
        "metadata": {"name": "Literal %{1 + 1}", "version": "1.0"},
        "source": {"format": "csv"},
        "target": {"format": "csv"},
        "mappings": [{
            "source_field": "Name%{1 + 1}",
            "target_field": "display",
            "transformation_type": "FillNull",
            "params": {"value": "unknown%{1 + 1}"},
        }],
    });
    let nickel = seaglass_config_nickel::mapping_to_nickel_with_stdlib(&mapping)
        .expect("serialize mapping with literal interpolation");
    let document = seaglass_mapping::parser::MappingParser::parse(&nickel)
        .expect("serialized Nickel must satisfy strict contract and registered metadata");
    let input = polars::df! {
        "Name%{1 + 1}" => &[Some("Ada"), None],
    }.expect("create literal-column rows");
    let output = seaglass_mapping::executor::MappingExecutor::new(document).execute(input)
        .expect("execute serialized mapping");
    let names = output.column("display").expect("mapped output column")
        .str().expect("UTF-8 strings");
    assert_eq!(
        [names.get(0), names.get(1)],
        [Some("Ada"), Some("unknown%{1 + 1}")],
    );
}
