/// Convert existing registry metadata into backend-neutral ABI operation metadata.
///
/// This keeps compatibility consumers inside `seaglass-registry-model` and does
/// not depend on transformation execution crates or backend adapters.
pub fn operation_metadata_from_registry_metadata(
    metadata: &crate::TransformationMetadata,
) -> OperationMetadata {
    OperationMetadata {
        name: metadata.name.clone(),
        display_name: metadata.name.clone(),
        description: metadata.description.clone(),
        parameter_schema: parameter_schema_from_registry_parameters(&metadata.parameters),
        input_schema: TableSchemaRef::Any,
        output_schema: TableSchemaRef::SameAsInput,
        capabilities: vec![ProviderCapability::PureTransformPlan],
        deterministic: true,
    }
}

/// Convert existing registry parameter definitions into an ABI parameter schema.
pub fn parameter_schema_from_registry_parameters(
    parameters: &[crate::ParameterDef],
) -> ParameterSchema {
    ParameterSchema {
        fields: parameters
            .iter()
            .map(parameter_field_from_registry_parameter)
            .collect(),
        allow_extra: false,
    }
}

/// Convert one existing registry parameter definition into an ABI parameter field.
pub fn parameter_field_from_registry_parameter(parameter: &crate::ParameterDef) -> ParameterField {
    ParameterField {
        name: parameter.name.clone(),
        value_type: parameter_value_type_from_registry_parameter(&parameter.param_type),
        required: parameter.required,
        description: parameter.description.clone(),
        default_value: parameter
            .default_value
            .as_ref()
            .map(|value| AbiValue::String(value.clone())),
    }
}

/// Convert one existing registry parameter type into the ABI type vocabulary.
pub fn parameter_value_type_from_registry_parameter(
    parameter_type: &crate::ParameterType,
) -> ParameterValueType {
    match parameter_type {
        crate::ParameterType::String => ParameterValueType::String,
        crate::ParameterType::Number { .. } => ParameterValueType::Float,
        crate::ParameterType::Integer { .. } => ParameterValueType::Integer,
        crate::ParameterType::Boolean => ParameterValueType::Boolean,
        crate::ParameterType::Column => ParameterValueType::Column,
        crate::ParameterType::Regex => ParameterValueType::Regex,
        crate::ParameterType::DateFormat => ParameterValueType::String,
        crate::ParameterType::Enum { options } => ParameterValueType::Enum(options.clone()),
    }
}
