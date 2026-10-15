use super::*;

const FIRST_SELECTION_INDEX: usize = 0;
const SECOND_SELECTION_INDEX: usize = 1;
const EXPECTED_TRANSFORMATION_COUNT: usize = 2;
const EXPECTED_ERROR_COUNT: usize = 1;
const FIRST_TRANSFORMATION_INDEX: u32 = 10;
const SECOND_TRANSFORMATION_INDEX: u32 = 11;
const TEST_TIMESTAMP: &str = "2026-01-02T03:04:05Z";

struct ValueMapTransformDef<'a> {
    column: &'a str,
    mappings_json: &'a str,
}

fn transformation_type(name: &str) -> seaglass_types::parsed::TransformationType {
    match name.parse::<seaglass_types::parsed::TransformationType>() {
        Ok(type_name) => type_name,
        Err(never) => match never {},
    }
}

fn value_map_transform(def: ValueMapTransformDef<'_>) -> seaglass_types::pipeline::Transformation {
    let mut params = std::collections::HashMap::new();
    params.insert("mappings".to_string(), def.mappings_json.to_string());
    seaglass_types::pipeline::Transformation {
        type_name: transformation_type("ValueMap"),
        column: def.column.to_string(),
        description: "owner ValueMap export".to_string(),
        enabled: true,
        params: Some(params),
        where_clause: None,
        validate: None,
        index: FIRST_TRANSFORMATION_INDEX,
        output_mode: seaglass_types::pipeline::OutputMode::Replace,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
    )
)]
fn value_map_rule(name: &str, column: &str) -> MappingRule {
    let mut mappings = std::collections::HashMap::new();
    mappings.insert("active".to_string(), "enabled".to_string());
    MappingRule {
        name: name.to_string(),
        description: None,
        column: column.to_string(),
        mapping_type: "ValueMap".to_string(),
        mapping: MappingData::Simple(mappings),
        tags: Vec::new(),
        examples: Vec::new(),
    }
}

#[test]
fn owner_transformation_to_mapping_rule_accepts_valuemap() {
    let transform = value_map_transform(ValueMapTransformDef {
        column: "owner_status",
        mappings_json: r#"{"active":"enabled"}"#,
    });

    let rule = transformation_to_mapping_rule(&transform);

    match rule {
        Some(rule) => assert_eq!(rule.column, "owner_status"),
        None => panic!("ValueMap transformation should export to a mapping rule"),
    }
}

#[test]
fn owner_collection_nickel_respects_selected_indexes() {
    let skipped = value_map_transform(ValueMapTransformDef {
        column: "owner_skipped_status",
        mappings_json: r#"{"skipped":"hidden"}"#,
    });
    let selected = value_map_transform(ValueMapTransformDef {
        column: "owner_selected_status",
        mappings_json: r#"{"selected":"visible"}"#,
    });
    let selected_indexes = std::collections::HashSet::from([SECOND_SELECTION_INDEX]);

    let nickel = generate_mapping_collection_nickel_at(
        "OwnerNode".to_string(),
        &[
            (FIRST_SELECTION_INDEX, skipped),
            (SECOND_SELECTION_INDEX, selected),
        ],
        &selected_indexes,
        TEST_TIMESTAMP.to_string(),
    );

    assert!(nickel.contains("owner_selected_status"));
    assert!(nickel.contains(TEST_TIMESTAMP));
    assert!(!nickel.contains("owner_skipped_status"));
}

#[test]
fn owner_builds_transformations_from_mapping_collection() {
    let mut collection =
        MappingCollection::new_at("owner collection".to_string(), TEST_TIMESTAMP.to_string());
    collection.add_mapping_at(
        value_map_rule("first owner rule", "owner_status"),
        TEST_TIMESTAMP.to_string(),
    );
    collection.add_mapping_at(
        value_map_rule("second owner rule", "owner_state"),
        TEST_TIMESTAMP.to_string(),
    );

    let (transformations, errors) =
        build_transformations_from_mappings(&collection, FIRST_TRANSFORMATION_INDEX);

    assert!(errors.is_empty());
    assert_eq!(transformations.len(), EXPECTED_TRANSFORMATION_COUNT);
    assert_eq!(
        transformations[FIRST_SELECTION_INDEX].index,
        FIRST_TRANSFORMATION_INDEX
    );
    assert_eq!(
        transformations[SECOND_SELECTION_INDEX].index,
        SECOND_TRANSFORMATION_INDEX
    );
}

#[test]
fn owner_reports_invalid_mapping_data_without_partial_success() {
    let mut collection = MappingCollection::new_at(
        "owner bad collection".to_string(),
        TEST_TIMESTAMP.to_string(),
    );
    collection.add_mapping_at(
        MappingRule {
            name: "bad owner rule".to_string(),
            description: None,
            column: "owner_status".to_string(),
            mapping_type: "ValueMap".to_string(),
            mapping: MappingData::Expression("status == active".to_string()),
            tags: Vec::new(),
            examples: Vec::new(),
        },
        TEST_TIMESTAMP.to_string(),
    );

    let (transformations, errors) =
        build_transformations_from_mappings(&collection, FIRST_TRANSFORMATION_INDEX);

    assert!(transformations.is_empty());
    assert_eq!(errors.len(), EXPECTED_ERROR_COUNT);
    assert!(errors[FIRST_SELECTION_INDEX].contains("bad owner rule"));
    assert!(errors[FIRST_SELECTION_INDEX].contains("Invalid format"));
}

#[test]
fn owner_rejects_malformed_valuemap_json() {
    let transform = value_map_transform(ValueMapTransformDef {
        column: "owner_status",
        mappings_json: "{",
    });

    let rule = transformation_to_mapping_rule(&transform);

    assert!(rule.is_none());
}
