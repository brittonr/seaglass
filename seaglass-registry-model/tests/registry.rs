#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        tigerstyle::numeric_units,
        reason = "registry-model integration tests import concrete owner and compatibility API values"
    )
)]
use seaglass_registry_model::{
    metadata::{
        errors as error_owner, parameters as parameter_owner, transform as transform_owner,
    },
    sorted_transformation_metadata, sorted_transformation_metadata_by_category,
    validate_parameter_def, validate_unique_transformation_names,
    validated_transformation_metadata_inventory, Example, MemoryHints, ParameterDef, ParameterType,
    PerformanceHints, RegistryColumnType, RegistryModelError, RegistryOutputMode as OutputMode,
    TransformationCategory, TransformationMetadata, UiHint, ValidationRule,
};

fn string_parameter(name: &str) -> ParameterDef {
    ParameterDef {
        name: name.to_string(),
        param_type: ParameterType::String,
        required: false,
        default_value: None,
        description: "String parameter".to_string(),
        validation: None,
        ui_hint: UiHint::TextField,
    }
}

fn metadata_named(name: &str) -> TransformationMetadata {
    metadata_named_with_category(name, TransformationCategory::String)
}

fn metadata_named_with_category(
    name: &str,
    category: TransformationCategory,
) -> TransformationMetadata {
    TransformationMetadata {
        name: name.to_string(),
        category,
        description: "String transformation".to_string(),
        parameters: vec![string_parameter("input")],
        output_modes: vec![OutputMode::Replace],
        examples: vec![Example {
            input: "hello".to_string(),
            params: std::collections::HashMap::new(),
            output: "hello".to_string(),
            description: Some("identity example".to_string()),
        }],
        validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
        performance_hints: PerformanceHints::fast_simple(),
        memory_hints: MemoryHints::low_memory(),
    }
}

#[test]
fn string_parameter_definition_is_valid() {
    let parameter = string_parameter("name");

    assert_eq!(parameter.param_type, ParameterType::String);
    assert_eq!(parameter.ui_hint, UiHint::TextField);
    assert!(validate_parameter_def(&parameter).is_ok());
}

#[test]
fn owner_modules_preserve_selected_cli_metadata_compatibility() {
    let owner_metadata = transform_owner::TransformationMetadata::new("trim", Vec::new());
    let compatibility_metadata = TransformationMetadata::new("trim", Vec::new());

    assert_eq!(owner_metadata.name, compatibility_metadata.name);
    assert_eq!(
        transform_owner::TransformationCategory::String,
        TransformationCategory::String
    );
    assert_eq!(
        parameter_owner::ParameterType::Column,
        ParameterType::Column
    );
}

#[test]
fn owner_parameter_validation_rejects_empty_parameter_name() {
    let parameter = transform_owner::ParameterDef {
        name: " ".to_string(),
        param_type: parameter_owner::ParameterType::String,
        required: false,
        default_value: None,
        description: String::new(),
        validation: None,
        ui_hint: parameter_owner::UiHint::TextField,
    };

    let error = error_owner::validate_parameter_def(&parameter).unwrap_err();

    assert_eq!(error, RegistryModelError::EmptyParameterName);
}

#[test]
fn string_metadata_is_valid() {
    let metadata = metadata_named("trim");

    assert_eq!(metadata.category, TransformationCategory::String);
    assert_eq!(metadata.output_modes, vec![OutputMode::Replace]);
    assert!(validate_unique_transformation_names(&[metadata]).is_ok());
}

#[test]
fn sorted_transformation_metadata_is_name_ordered() {
    let metadata = vec![metadata_named("zulu"), metadata_named("alpha")];

    let names: Vec<String> = sorted_transformation_metadata(&metadata)
        .into_iter()
        .map(|entry| entry.name)
        .collect();

    assert_eq!(names, vec!["alpha", "zulu"]);
}

#[test]
fn category_inventory_filters_before_sorting() {
    let metadata = vec![
        metadata_named_with_category("zulu", TransformationCategory::Data),
        metadata_named_with_category("alpha", TransformationCategory::Numeric),
        metadata_named_with_category("bravo", TransformationCategory::Numeric),
    ];

    let names: Vec<String> =
        sorted_transformation_metadata_by_category(&metadata, &TransformationCategory::Numeric)
            .into_iter()
            .map(|entry| entry.name)
            .collect();

    assert_eq!(names, vec!["alpha", "bravo"]);
}

#[test]
fn missing_category_inventory_returns_empty_list() {
    let metadata = vec![metadata_named("trim")];

    let matches =
        sorted_transformation_metadata_by_category(&metadata, &TransformationCategory::Data);

    assert_eq!(matches.len(), 0);
}

#[test]
fn validated_inventory_rejects_duplicate_metadata_names() {
    let metadata = vec![metadata_named("trim"), metadata_named("trim")];

    let error = validated_transformation_metadata_inventory(&metadata).unwrap_err();

    assert_eq!(
        error,
        RegistryModelError::DuplicateTransformationName {
            name: "trim".to_string()
        }
    );
}

#[test]
fn unique_transformation_names_are_accepted() {
    let metadata = vec![metadata_named("trim"), metadata_named("lowercase")];

    assert!(validate_unique_transformation_names(&metadata).is_ok());
}

#[test]
fn duplicate_transformation_names_are_rejected() {
    let metadata = vec![metadata_named("trim"), metadata_named("trim")];

    let error = validate_unique_transformation_names(&metadata).unwrap_err();
    assert_eq!(
        error,
        RegistryModelError::DuplicateTransformationName {
            name: "trim".to_string()
        }
    );
}

#[test]
fn empty_parameter_name_is_rejected() {
    let parameter = string_parameter("");
    let error = validate_parameter_def(&parameter).unwrap_err();

    assert_eq!(error, RegistryModelError::EmptyParameterName);
}

#[test]
fn invalid_ui_hint_json_is_rejected() {
    let json = serde_json::json!({
        "name": "column",
        "param_type": "Column",
        "required": true,
        "default_value": null,
        "description": "Column to read",
        "validation": null,
        "ui_hint": "UnknownWidget"
    });

    assert!(serde_json::from_value::<ParameterDef>(json).is_err());
}

#[test]
fn validation_rule_column_type_uses_polars_free_vocab() {
    let rule = ValidationRule::ColumnType(RegistryColumnType::String);
    let json_result = serde_json::to_value(&rule);

    assert!(json_result.is_ok());
    if let Ok(json) = json_result {
        assert_eq!(json, serde_json::json!({ "ColumnType": "String" }));
    }
}

#[test]
fn invalid_registry_column_type_json_is_rejected() {
    let json = serde_json::json!({ "ColumnType": { "NotAType": true } });

    assert!(serde_json::from_value::<ValidationRule>(json).is_err());
}
