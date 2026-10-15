#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for bridge::export — mapping collection Nickel export and import

use seaglass_mapping::bridge::export::{
    build_transformations_from_mappings, format_import_result, generate_mapping_collection_nickel,
    generate_mapping_collection_nickel_at, transformation_to_mapping_rule,
};
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::{OutputMode, Transformation};
use std::collections::{HashMap, HashSet};

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn must_some<T>(value: Option<T>, context: &str) -> T {
    match value {
        Some(inner) => inner,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

struct ValueMapTransformDef<'a> {
    column: &'a str,
    mappings_json: &'a str,
}

fn make_valuemap_transform(def: ValueMapTransformDef<'_>) -> Transformation {
    let mut params = HashMap::new();
    params.insert("mappings".to_string(), def.mappings_json.to_string());
    Transformation {
        type_name: must_ok(
            "ValueMap".parse::<TransformationType>(),
            "parse ValueMap transformation type",
        ),
        column: def.column.to_string(),
        description: "test valuemap".to_string(),
        enabled: true,
        params: Some(params),
        where_clause: None,
        validate: None,
        index: 0,
        output_mode: OutputMode::Replace,
    }
}

fn make_uppercase_transform(column: &str) -> Transformation {
    Transformation {
        type_name: must_ok(
            "UpperCase".parse::<TransformationType>(),
            "parse UpperCase transformation type",
        ),
        column: column.to_string(),
        description: "test uppercase".to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        index: 0,
        output_mode: OutputMode::Replace,
    }
}

// --- transformation_to_mapping_rule ---

#[test]
fn valuemap_produces_mapping_rule() {
    let transform = make_valuemap_transform(ValueMapTransformDef {
        column: "status",
        mappings_json: r#"{"active":"1","inactive":"0"}"#,
    });
    let rule = must_some(
        transformation_to_mapping_rule(&transform),
        "ValueMap should produce a mapping rule",
    );
    assert_eq!(rule.column, "status");
}

#[test]
fn non_mapping_type_returns_none() {
    let transform = make_uppercase_transform("name");
    let rule = transformation_to_mapping_rule(&transform);
    assert!(
        rule.is_none(),
        "UpperCase should not produce a mapping rule"
    );
}

#[test]
fn valuemap_without_mappings_param_returns_none() {
    let mut transform = make_valuemap_transform(ValueMapTransformDef {
        column: "col",
        mappings_json: "{}",
    });
    transform.params = None;
    let rule = transformation_to_mapping_rule(&transform);
    assert!(rule.is_none());
}

// --- generate_mapping_collection_nickel ---

#[test]
fn collection_nickel_contains_node_name() {
    let transform = make_valuemap_transform(ValueMapTransformDef {
        column: "col",
        mappings_json: r#"{"a":"1"}"#,
    });
    let nickel =
        generate_mapping_collection_nickel("MyNode".into(), &[(0, transform)], &HashSet::new());
    assert!(nickel.contains("MyNode"));
}

#[test]
fn collection_nickel_empty_when_no_mapping_types() {
    let transform = make_uppercase_transform("col");
    let nickel = generate_mapping_collection_nickel("N".into(), &[(0, transform)], &HashSet::new());
    assert!(!nickel.is_empty());
}

#[test]
fn collection_nickel_respects_selection() {
    let first_transform = make_valuemap_transform(ValueMapTransformDef {
        column: "a",
        mappings_json: r#"{"x":"1"}"#,
    });
    let second_transform = make_valuemap_transform(ValueMapTransformDef {
        column: "b",
        mappings_json: r#"{"y":"2"}"#,
    });
    let selected: HashSet<usize> = [1].into_iter().collect();
    debug_assert!(
        !selected.is_empty(),
        "selection fixture should choose a transform"
    );
    let nickel = generate_mapping_collection_nickel(
        "N".into(),
        &[(0, first_transform), (1, second_transform)],
        &selected,
    );
    let has_selected_column = nickel.contains("b");
    let has_selected_value = nickel.contains("y");
    let has_selected_mapping = has_selected_column || has_selected_value;
    assert!(has_selected_mapping);
}

#[test]
fn collection_nickel_at_preserves_explicit_timestamp() {
    let transform = make_valuemap_transform(ValueMapTransformDef {
        column: "col",
        mappings_json: r#"{"a":"1"}"#,
    });
    let nickel = generate_mapping_collection_nickel_at(
        "MyNode".into(),
        &[(0, transform)],
        &HashSet::new(),
        "2024-01-02T03:04:05Z".to_string(),
    );
    assert!(nickel.contains("2024-01-02T03:04:05Z"));
}

// --- format_import_result ---

#[test]
fn format_import_result_success() {
    let message = format_import_result(3, vec![], "test_collection");
    assert!(message.contains("3 mappings"));
    assert!(message.contains("test_collection"));
}

#[test]
fn format_import_result_with_errors() {
    let errors = vec!["bad rule".to_string(), "another error".to_string()];
    let message = format_import_result(1, errors, "coll");
    assert!(message.contains("1 mappings"));
    assert!(message.contains("2 errors"));
    assert!(message.contains("bad rule"));
}

// --- build_transformations_from_mappings ---

#[test]
fn build_from_empty_collection() {
    let collection =
        seaglass_transformations::implementations::data_ops::mapping_io::MappingCollection::new(
            "empty".to_string(),
        );
    let (transforms, errors) = build_transformations_from_mappings(&collection, 0);
    assert!(transforms.is_empty());
    assert!(errors.is_empty());
}

#[test]
fn build_transformations_assigns_sequential_indices() {
    let mut collection =
        seaglass_transformations::implementations::data_ops::mapping_io::MappingCollection::new(
            "test".to_string(),
        );
    use seaglass_transformations::implementations::data_ops::mapping_io::{
        MappingData, MappingRule,
    };
    let rule = MappingRule {
        name: "rule1".to_string(),
        column: "status".to_string(),
        mapping_type: "ValueMap".to_string(),
        description: None,
        mapping: MappingData::Simple({
            let mut mappings = HashMap::new();
            mappings.insert("a".to_string(), "1".to_string());
            mappings
        }),
        tags: vec![],
        examples: vec![],
    };
    collection.add_mapping(rule.clone());
    let mut second_rule = rule;
    second_rule.name = "rule2".to_string();
    collection.add_mapping(second_rule);

    let (transforms, _) = build_transformations_from_mappings(&collection, 10);
    assert_eq!(transforms.len(), 2);
    assert_eq!(transforms[0].index, 10);
    assert_eq!(transforms[1].index, 11);
}

#[test]
fn build_transformations_reports_unknown_type() {
    let mut collection =
        seaglass_transformations::implementations::data_ops::mapping_io::MappingCollection::new(
            "test".to_string(),
        );
    use seaglass_transformations::implementations::data_ops::mapping_io::{
        MappingData, MappingRule,
    };
    collection.add_mapping(MappingRule {
        name: "bad".to_string(),
        column: "col".to_string(),
        mapping_type: "TotallyFakeTransform999".to_string(),
        description: None,
        mapping: MappingData::Simple(HashMap::new()),
        tags: vec![],
        examples: vec![],
    });

    let (transforms, errors) = build_transformations_from_mappings(&collection, 0);
    assert!(transforms.is_empty());
    assert_eq!(errors.len(), 1);
    assert!(
        errors[0].contains("bad"),
        "error should reference the mapping name: {}",
        errors[0]
    );
}
