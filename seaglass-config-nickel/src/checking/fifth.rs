#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_unknown_transform_params(
    input: &TransformParamsValidation<'_>,
    params: Option<&serde_json::Value>,
    violations: &mut Vec<ContractViolation>,
) {
    debug_assert!(!input.node_id.is_empty(), "node id should not be empty");
    debug_assert!(!input.type_name.is_empty(), "type name should not be empty");

    // A misspelled parameter is silently ignored by every transform, so flag
    // keys the metadata does not declare.
    let Some(params) = params.and_then(serde_json::Value::as_object) else {
        return;
    };
    for key in params.keys() {
        if input
            .metadata
            .parameters
            .iter()
            .any(|param_def| param_def.name == *key)
        {
            continue;
        }
        // A declared parameter may also be supplied through a compatibility alias.
        if input.metadata.parameters.iter().any(|param_def| {
            PARAMETER_ALIASES.iter().any(|alias| {
                alias.parameter == param_def.name
                    && (alias.transformation == input.type_name
                        || alias.transformation == WILDCARD_TRANSFORMATION)
                    && alias.param_fields.iter().any(|field| field == key)
            })
        }) {
            continue;
        }
        let context = ValidationContext {
            node_id: input.node_id,
            type_name: input.type_name,
            param_name: key,
        };
        // These are fields of the transformation itself; inside `params` nothing reads them.
        let message = if matches!(
            key.as_str(),
            "column" | "where_clause" | "output_mode" | "description"
        ) {
            format!(
                "unknown parameter '{key}'; '{key}' is a transformation field: write it next to `type`, not inside `params`"
            )
        } else {
            format!("unknown parameter '{key}'")
        };
        push_violation(violations, &context, message);
    }
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn validate_abi_param_type(
    context: &ValidationContext<'_>,
    value: &serde_json::Value,
    expected_type: &seaglass_registry_model::ParameterValueType,
    violations: &mut Vec<ContractViolation>,
) {
    match expected_type {
        seaglass_registry_model::ParameterValueType::String
        | seaglass_registry_model::ParameterValueType::Column => {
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
        seaglass_registry_model::ParameterValueType::Boolean => {
            validate_boolean_param_type(context, value, violations);
        }
        seaglass_registry_model::ParameterValueType::Regex => {
            validate_regex_param_type(context, value, violations);
        }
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

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional core returns diagnostics while caller-owned tests assert outcomes"
    )
)]
fn validate_object_param_type(
    context: &ValidationContext<'_>,
    value: &serde_json::Value,
    fields: &[seaglass_registry_model::ParameterField],
    violations: &mut Vec<ContractViolation>,
) {
    let Some(object) = value.as_object() else {
        push_violation(
            violations,
            context,
            format!("expected an object, got {}", value_type_name(value)),
        );
        return;
    };

    for field in fields {
        let field_context = ValidationContext {
            node_id: context.node_id,
            type_name: context.type_name,
            param_name: &field.name,
        };
        match object.get(&field.name) {
            Some(field_value) => {
                validate_abi_param_type(&field_context, field_value, &field.value_type, violations);
            }
            None if field.required => push_violation(
                violations,
                &field_context,
                format!("required object field '{}' is missing", field.name),
            ),
            None => {}
        }
    }
}

#[cfg(feature = "registry-contracts")]
fn numeric_value(value: &serde_json::Value) -> Option<f64> {
    if let Some(number) = value.as_f64() {
        return Some(number);
    }
    value.as_str().and_then(|text| text.parse::<f64>().ok())
}

#[cfg(feature = "registry-contracts")]
fn integer_value(value: &serde_json::Value) -> Option<i64> {
    if let Some(number) = value.as_i64() {
        return Some(number);
    }
    value.as_str().and_then(|text| text.parse::<i64>().ok())
}

#[cfg(feature = "registry-contracts")]
const fn value_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}
