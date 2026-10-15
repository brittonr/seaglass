
/// Explicit owner exports for registry-backed contract validation.
///
/// The parent module path remains a compatibility surface. New internal callers
/// that need to name this responsibility can import through this owner module.
#[cfg(feature = "registry-contracts")]
pub mod validation_owner {
    pub use super::{
        validate_pipeline_contracts, validate_pipeline_contracts_from_operations, ContractViolation,
    };
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_transform_params(
    input: TransformParamsValidation<'_>,
    violations: &mut Vec<ContractViolation>,
) {
    debug_assert!(!input.node_id.is_empty(), "node id should not be empty");
    debug_assert!(!input.type_name.is_empty(), "type name should not be empty");
    debug_assert!(input.transform.is_object(), "transform should be an object");
    debug_assert_eq!(
        input.metadata.name, input.type_name,
        "metadata must match transform type"
    );
    assert!(input.metadata.parameters.len() <= max_parameters_per_transformation_usize());

    let params = input.transform.get("params");
    for param_def in &input.metadata.parameters {
        let identity = ParameterIdentity {
            type_name: input.type_name,
            parameter: &param_def.name,
        };
        let value = parameter_value(params, identity);
        let context = ValidationContext {
            node_id: input.node_id,
            type_name: input.type_name,
            param_name: &param_def.name,
        };

        if param_def.required && value.is_none() {
            if has_declared_top_level_fallback(input.transform, identity) {
                continue;
            }
            push_violation(
                violations,
                &context,
                format!("required parameter '{}' is missing", param_def.name),
            );
            continue;
        }

        if let Some(value) = value {
            validate_param_type(&context, value, &param_def.param_type, violations);
        }
    }
}

#[derive(Clone, Copy)]
struct ParameterIdentity<'a> {
    type_name: &'a str,
    parameter: &'a str,
}

struct OperationParamsValidation<'a> {
    node_id: &'a str,
    type_name: &'a str,
    transform: &'a serde_json::Value,
    operation: &'a seaglass_registry_model::OperationMetadata,
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_operation_params(
    input: OperationParamsValidation<'_>,
    violations: &mut Vec<ContractViolation>,
) {
    debug_assert!(!input.node_id.is_empty(), "node id should not be empty");
    debug_assert!(!input.type_name.is_empty(), "type name should not be empty");
    debug_assert_eq!(input.operation.name.as_str(), input.type_name);

    let params = input.transform.get("params");
    for field in &input.operation.parameter_schema.fields {
        let identity = ParameterIdentity {
            type_name: input.type_name,
            parameter: &field.name,
        };
        let value = parameter_value(params, identity);
        let context = ValidationContext {
            node_id: input.node_id,
            type_name: input.type_name,
            param_name: &field.name,
        };

        if field.required && value.is_none() {
            if has_declared_top_level_fallback(input.transform, identity) {
                continue;
            }
            push_violation(
                violations,
                &context,
                format!("required parameter '{}' is missing", field.name),
            );
            continue;
        }

        if let Some(value) = value {
            validate_abi_param_type(&context, value, &field.value_type, violations);
        }
    }
}

#[cfg(feature = "registry-contracts")]
fn parameter_value<'a>(
    params: Option<&'a serde_json::Value>,
    identity: ParameterIdentity<'_>,
) -> Option<&'a serde_json::Value> {
    let exact_value = params.and_then(|params| params.get(identity.parameter));
    if exact_value.is_some() {
        return exact_value;
    }
    let alias = PARAMETER_ALIASES.iter().find(|alias| {
        (alias.transformation == identity.type_name
            || alias.transformation == WILDCARD_TRANSFORMATION)
            && alias.parameter == identity.parameter
    })?;
    alias
        .param_fields
        .iter()
        .find_map(|field| params.and_then(|params| params.get(*field)))
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn has_declared_top_level_fallback(
    transform: &serde_json::Value,
    identity: ParameterIdentity<'_>,
) -> bool {
    REQUIRED_PARAM_FALLBACKS.iter().any(|fallback| {
        (fallback.transformation == identity.type_name
            || fallback.transformation == WILDCARD_TRANSFORMATION)
            && fallback.parameter == identity.parameter
            && fallback
                .top_level_fields
                .iter()
                .any(|field| transform.get(*field).is_some())
    })
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn validate_param_type(
    context: &ValidationContext<'_>,
    value: &serde_json::Value,
    expected_type: &seaglass_registry_model::ParameterType,
    violations: &mut Vec<ContractViolation>,
) {
    match expected_type {
        seaglass_registry_model::ParameterType::Number { min, max } => validate_number_param_type(
            &NumberValidation {
                context: clone_context(context),
                value,
                min: *min,
                max: *max,
            },
            violations,
        ),
        seaglass_registry_model::ParameterType::Integer { min, max } => validate_integer_param_type(
            &IntegerValidation {
                context: clone_context(context),
                value,
                min: *min,
                max: *max,
            },
            violations,
        ),
        seaglass_registry_model::ParameterType::Boolean => validate_boolean_param_type(context, value, violations),
        seaglass_registry_model::ParameterType::Regex => validate_regex_param_type(context, value, violations),
        seaglass_registry_model::ParameterType::Enum { options } => {
            validate_enum_param_type(context, value, options, violations);
        }
        seaglass_registry_model::ParameterType::String | seaglass_registry_model::ParameterType::Column | seaglass_registry_model::ParameterType::DateFormat => {
            validate_string_param_type(context, value, violations);
        }
    }
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn validate_abi_param_type(
    context: &ValidationContext<'_>,
    value: &serde_json::Value,
    expected_type: &seaglass_registry_model::ParameterValueType,
    violations: &mut Vec<ContractViolation>,
) {
    match expected_type {
        seaglass_registry_model::ParameterValueType::String | seaglass_registry_model::ParameterValueType::Column => {
            validate_string_param_type(context, value, violations);
        }
        seaglass_registry_model::ParameterValueType::Integer => validate_integer_param_type(
            &IntegerValidation {
                context: clone_context(context),
                value,
                min: None,
                max: None,
            },
            violations,
        ),
        seaglass_registry_model::ParameterValueType::Float => validate_number_param_type(
            &NumberValidation {
                context: clone_context(context),
                value,
                min: None,
                max: None,
            },
            violations,
        ),
        seaglass_registry_model::ParameterValueType::Boolean => validate_boolean_param_type(context, value, violations),
        seaglass_registry_model::ParameterValueType::Regex => validate_regex_param_type(context, value, violations),
        seaglass_registry_model::ParameterValueType::Enum(options) => {
            validate_enum_param_type(context, value, options, violations);
        }
        seaglass_registry_model::ParameterValueType::Array(item_type) => {
            validate_array_param_type(context, value, item_type, violations);
        }
        seaglass_registry_model::ParameterValueType::Object(fields) => {
            validate_object_param_type(context, value, fields, violations);
        }
    }
}
