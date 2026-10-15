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
    assert!(nickel.contains("M.parse_date \"date_col\" \"parsed\" \"%m/%d/%Y\""));
}

#[test]
fn export_nickel_value_map() {
    let t = make_transform(TransformDef {
        type_name: "ValueMap",
        column: "status",
        params: params(&[
            ("target_field", "status"),
            ("mappings", r#"{"a":"1"}"#),
            ("default", "0"),
        ]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains("M.value_map"));
}

#[test]
fn export_nickel_concatenate() {
    let t = make_transform(TransformDef {
        type_name: "Concatenate",
        column: "first,last",
        params: params(&[("target_field", "full_name"), ("separator", " ")]),
    });
    let nickel = generate_export_nickel("N".into(), &[t], &HashSet::new());
    assert!(nickel.contains("M.concat"));
    assert!(nickel.contains("\"first\""));
    assert!(nickel.contains("\"last\""));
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
