#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg(feature = "registry-contracts")]

const PIPELINE_VERSION: &str = "0.1.0";
const TEST_NODE_ID: &str = "node_1";
const TEST_NODE_NAME: &str = "Test Node";
const RENAME_COLUMN_TRANSFORM: &str = "RenameColumn";
const TYPE_CHECK_TRANSFORM: &str = "TypeChecked";
const NEW_NAME_PARAM: &str = "new_name";
const AGE_PARAM: &str = "age";
const ENABLED_PARAM: &str = "enabled";
const MODE_PARAM: &str = "mode";
const DEFAULT_MODE: &str = "default";
const STRICT_MODE: &str = "strict";
const UNSUPPORTED_MODE: &str = "legacy";
const INVALID_INTEGER_VALUE: &str = "old";
const INVALID_BOOLEAN_VALUE: &str = "maybe";
const PATTERN_PARAM: &str = "pattern";
const RATIO_PARAM: &str = "ratio";
const COLUMNS_PARAM: &str = "columns";
const OPTIONS_PARAM: &str = "options";
const WHERE_CLAUSE_PARAM: &str = "where_clause";
const FILTER_TRANSFORM: &str = "Filter";
const EVALUATOR_TRANSFORM: &str = "EvaluatorChecked";
const MIN_AGE: i64 = 0;
const MAX_AGE: i64 = 120;
const MIN_RATIO: f64 = 0.0;
const MAX_RATIO: f64 = 1.0;
const EXPECTED_SINGLE_VIOLATION_COUNT: usize = 1;
const EXPECTED_TYPE_VIOLATION_COUNT: usize = 3;
const EXPECTED_ABI_VIOLATION_COUNT: usize = 2;
const DECLARED_PLUGIN_TRANSFORM: &str = "plugin:tests.PluginOwned";
const LEGACY_UNKNOWN_PLUGIN_TRANSFORM: &str = "PluginOwned";

fn metadata(
    name: &str,
    parameters: Vec<seaglass_registry_model::ParameterDef>,
) -> seaglass_registry_model::TransformationMetadata {
    seaglass_registry_model::TransformationMetadata::new(name, parameters)
}

fn required_string(name: &str) -> seaglass_registry_model::ParameterDef {
    seaglass_registry_model::ParameterDef::required(
        name,
        seaglass_registry_model::ParameterType::String,
    )
}

fn required_integer(name: &str) -> seaglass_registry_model::ParameterDef {
    seaglass_registry_model::ParameterDef::required(
        name,
        seaglass_registry_model::ParameterType::Integer {
            min: Some(MIN_AGE),
            max: Some(MAX_AGE),
        },
    )
}

fn required_boolean(name: &str) -> seaglass_registry_model::ParameterDef {
    seaglass_registry_model::ParameterDef::required(
        name,
        seaglass_registry_model::ParameterType::Boolean,
    )
}

fn required_enum(name: &str) -> seaglass_registry_model::ParameterDef {
    seaglass_registry_model::ParameterDef::required(
        name,
        seaglass_registry_model::ParameterType::Enum {
            options: vec![DEFAULT_MODE.to_string(), STRICT_MODE.to_string()],
        },
    )
}

fn required_number(name: &str) -> seaglass_registry_model::ParameterDef {
    seaglass_registry_model::ParameterDef::required(
        name,
        seaglass_registry_model::ParameterType::Number {
            min: Some(MIN_RATIO),
            max: Some(MAX_RATIO),
        },
    )
}

fn required_regex(name: &str) -> seaglass_registry_model::ParameterDef {
    seaglass_registry_model::ParameterDef::required(
        name,
        seaglass_registry_model::ParameterType::Regex,
    )
}

fn operation_metadata(
    name: &str,
    fields: Vec<seaglass_registry_model::ParameterField>,
) -> seaglass_registry_model::OperationMetadata {
    seaglass_registry_model::OperationMetadata {
        name: name.to_string(),
        display_name: name.to_string(),
        description: "test operation".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields,
            allow_extra: false,
        },
        input_schema: seaglass_registry_model::TableSchemaRef::Any,
        output_schema: seaglass_registry_model::TableSchemaRef::SameAsInput,
        capabilities: vec![seaglass_registry_model::ProviderCapability::PureTransformPlan],
        deterministic: true,
    }
}

fn parameter_field(
    name: &str,
    value_type: seaglass_registry_model::ParameterValueType,
    required: bool,
) -> seaglass_registry_model::ParameterField {
    seaglass_registry_model::ParameterField {
        name: name.to_string(),
        value_type,
        required,
        description: "test parameter".to_string(),
        default_value: None,
    }
}

fn pipeline_with_transform(type_name: &str, params: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "version": PIPELINE_VERSION,
        "pipeline": [{
            "id": TEST_NODE_ID,
            "name": TEST_NODE_NAME,
            "transformations": [{"type": type_name, "params": params}]
        }]
    })
}

fn pipeline_with_params(params: serde_json::Value) -> serde_json::Value {
    pipeline_with_transform(RENAME_COLUMN_TRANSFORM, params)
}

include!("support/mod.rs");
include!("registrycontracts/first.rs");
include!("registrycontracts/second.rs");
include!("registrycontracts/third.rs");
