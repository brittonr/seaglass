#[cfg(feature = "registry-contracts")]
fn typed_params_fields_output_cap(
    parameters: &[seaglass_registry_model::ParameterDef],
    bounds: NameParameterBounds,
) -> usize {
    debug_assert!(parameters.len() <= bounds.max_parameter_count);
    let parameter_count = parameters.len().min(bounds.max_parameter_count);

    parameters
        .iter()
        .take(bounds.max_parameter_count)
        .map(|param| {
            escaped_field_name_len(&param.name, bounds.max_name_bytes)
                .saturating_add(" | String | optional".len())
        })
        .fold(0usize, |total_bytes, field_bytes| {
            total_bytes.saturating_add(field_bytes)
        })
        .saturating_add(
            parameter_count
                .saturating_sub(1)
                .saturating_mul(TYPED_PARAMS_FIELD_SEPARATOR_BYTES),
        )
}

#[cfg(feature = "registry-contracts")]
fn metadata_from_operations(
    operations: &[seaglass_registry_model::OperationMetadata],
) -> Vec<seaglass_registry_model::TransformationMetadata> {
    operations.iter().map(metadata_from_operation).collect()
}

#[cfg(feature = "registry-contracts")]
fn metadata_from_operation(
    operation: &seaglass_registry_model::OperationMetadata,
) -> seaglass_registry_model::TransformationMetadata {
    seaglass_registry_model::TransformationMetadata::new(
        &operation.name,
        operation
            .parameter_schema
            .fields
            .iter()
            .map(parameter_def_from_abi_field)
            .collect(),
    )
}

#[cfg(feature = "registry-contracts")]
fn parameter_def_from_abi_field(
    field: &seaglass_registry_model::ParameterField,
) -> seaglass_registry_model::ParameterDef {
    let mut parameter = seaglass_registry_model::ParameterDef::required(
        &field.name,
        parameter_type_from_abi_value_type(&field.value_type),
    );
    parameter.required = field.required;
    parameter.description = field.description.clone();
    parameter.default_value = field
        .default_value
        .as_ref()
        .map(abi_value_default_to_string);
    parameter
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn parameter_type_from_abi_value_type(
    value_type: &seaglass_registry_model::ParameterValueType,
) -> seaglass_registry_model::ParameterType {
    match value_type {
        seaglass_registry_model::ParameterValueType::String => {
            seaglass_registry_model::ParameterType::String
        }
        seaglass_registry_model::ParameterValueType::Integer => {
            seaglass_registry_model::ParameterType::Integer {
                min: None,
                max: None,
            }
        }
        seaglass_registry_model::ParameterValueType::Float => {
            seaglass_registry_model::ParameterType::Number {
                min: None,
                max: None,
            }
        }
        seaglass_registry_model::ParameterValueType::Boolean => {
            seaglass_registry_model::ParameterType::Boolean
        }
        seaglass_registry_model::ParameterValueType::Column => {
            seaglass_registry_model::ParameterType::Column
        }
        seaglass_registry_model::ParameterValueType::Regex => {
            seaglass_registry_model::ParameterType::Regex
        }
        seaglass_registry_model::ParameterValueType::Enum(options) => {
            seaglass_registry_model::ParameterType::Enum {
                options: options.clone(),
            }
        }
        seaglass_registry_model::ParameterValueType::Array(_)
        | seaglass_registry_model::ParameterValueType::Object(_) => {
            seaglass_registry_model::ParameterType::String
        }
    }
}

#[cfg(feature = "registry-contracts")]
fn abi_value_default_to_string(value: &seaglass_registry_model::AbiValue) -> String {
    match value {
        seaglass_registry_model::AbiValue::Null => String::new(),
        seaglass_registry_model::AbiValue::Bool(value) => value.to_string(),
        seaglass_registry_model::AbiValue::I64(value) => value.to_string(),
        seaglass_registry_model::AbiValue::F64(value) => value.to_string(),
        seaglass_registry_model::AbiValue::String(value) => value.clone(),
        seaglass_registry_model::AbiValue::Array(_)
        | seaglass_registry_model::AbiValue::Object(_) => {
            serde_json::to_string(value).unwrap_or_default()
        }
    }
}

/// Convert a `ParameterDef` to a Nickel field declaration string.
///
/// Examples:
///   `pattern | String`
///   `flags | String | optional | default = ""`
///   `count | Number | optional`
#[cfg(feature = "registry-contracts")]
fn param_to_nickel_field(param: &seaglass_registry_model::ParameterDef) -> String {
    assert!(param.name.len() <= max_transformation_name_bytes_usize());

    let name = seaglass_nickel_eval::nickel_utils::escape_field_name(&param.name);
    let type_str = param_type_to_nickel(&param.param_type);

    let mut field = format!("{name} | {type_str}");

    if !param.required {
        field.push_str(" | optional");
    }

    // A required parameter cannot be defaulted: a Nickel default would silently
    // substitute a value the runtime still demands from the caller.
    if let Some(default) = param.default_value.as_ref().filter(|_| !param.required) {
        let escaped = seaglass_nickel_eval::nickel_utils::escape_nickel_string(default);
        // Default values are always strings in ParameterDef, emit as Nickel strings
        field.push_str(&format!(" | default = \"{escaped}\""));
    }

    field
}

/// Map `ParameterType` to Nickel type annotation.
///
/// In pipeline context, ALL param values are serialized as strings
/// (Rust `HashMap<String, String>`). Number/Integer/Boolean params
/// are string-encoded and validated at execution time. The Nickel
/// contract uses `String` for all types — the Rust-side
/// `contract_validation` module handles format checks (numeric ranges,
/// valid regex, allowed enum values, etc.).
#[cfg(feature = "registry-contracts")]
const fn param_type_to_nickel(pt: &seaglass_registry_model::ParameterType) -> &'static str {
    match pt {
        seaglass_registry_model::ParameterType::String => "String",
        seaglass_registry_model::ParameterType::Number { .. } => "String",
        seaglass_registry_model::ParameterType::Integer { .. } => "String",
        seaglass_registry_model::ParameterType::Boolean => "String",
        seaglass_registry_model::ParameterType::Column => "String",
        seaglass_registry_model::ParameterType::Regex => "String",
        seaglass_registry_model::ParameterType::DateFormat => "String",
        seaglass_registry_model::ParameterType::Enum { .. } => "String",
    }
}

/// Generate typed field declarations for params in the dynamic validator.
///
/// All fields are emitted as optional — the Nickel contract validates types,
/// while the Rust executor validates required-ness at runtime. This avoids
/// false rejections when config uses alternative locations (e.g., `where_clause`
/// at the transform level instead of `params.condition`).
///
/// Example output: `pattern | String | optional, replacement | String | optional`
#[cfg(feature = "registry-contracts")]
fn generate_typed_params_fields(parameters: &[seaglass_registry_model::ParameterDef]) -> String {
    parameters
        .iter()
        .map(|p| {
            let name = seaglass_nickel_eval::nickel_utils::escape_field_name(&p.name);
            let type_str = param_type_to_nickel(&p.param_type);
            // Always optional in the validator — Rust checks required-ness.
            format!("{name} | {type_str} | optional")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Generate an evaluable contract for a transformation's parameters.
///
/// A Nickel record field annotated without `| optional` has no definition, so
/// `{ params | { ... } }` cannot be exported and made the generated contract
/// file unusable. Annotate `params` as optional (its fields stay type-checked
/// when it is present) and keep presence enforcement only where the registry
/// marks a parameter required (`std.contract.custom` rejects a missing
/// `params`). The record is open (`..`) so the contract applies to a whole
/// transformation record, whose `type`, `column`, and other fields it leaves alone.
#[cfg(feature = "registry-contracts")]
/// `Join` takes keys only for non-cross joins.
///
/// A record contract cannot require `left_on`/`right_on` conditionally, and requiring them
/// unconditionally rejected a valid cross join. The pipeline validator refuses their absence for
/// every other join type, so the standalone contract marks both optional.
const JOIN_TRANSFORMATION_NAME: &str = "Join";

fn join_params_block() -> &'static str {
    "{ params | { join_type | String | optional | default = \"inner\", left_on | String | optional, right_on | String | optional, suffix | String | optional | default = \"_right\" }, .. }"
}

fn generate_params_block(
    name: &str,
    parameters: &[seaglass_registry_model::ParameterDef],
) -> String {
    if name == JOIN_TRANSFORMATION_NAME {
        return join_params_block().to_string();
    }
    if parameters.is_empty() {
        return "{ params | { .. } | optional, .. }".to_string();
    }

    let mut fields = Vec::with_capacity(parameters.len());
    for param in parameters {
        fields.push(param_to_nickel_field(param));
    }
    debug_assert_eq!(
        fields.len(),
        parameters.len(),
        "each parameter emits one Nickel field"
    );
    let fields_str = fields.join(", ");
    let base = format!("{{ params | {{ {fields_str} }} | optional, .. }}");
    debug_assert!(
        !base.is_empty(),
        "generated params contract block must not be empty"
    );

    if !parameters.iter().any(|param| param.required) {
        return base;
    }
    format!(
        "std.contract.custom (fun label value => if std.record.has_field \"params\" value then 'Ok (value | {base}) else 'Error {{ message = \"params are required\" }})"
    )
}

#[cfg(all(test, feature = "registry-contracts"))]
fn worst_case_text(char_count: usize) -> String {
    "\"".repeat(char_count)
}

#[cfg(all(test, feature = "registry-contracts"))]
fn worst_case_param(max_name_bytes: usize) -> seaglass_registry_model::ParameterDef {
    seaglass_registry_model::ParameterDef {
        name: worst_case_text(max_name_bytes),
        param_type: seaglass_registry_model::ParameterType::String,
        required: false,
        default_value: Some(worst_case_text(max_name_bytes)),
        description: String::new(),
        validation: None,
        ui_hint: seaglass_registry_model::UiHint::TextField,
    }
}

#[cfg(all(test, feature = "registry-contracts"))]
fn worst_case_metadata(
    name: String,
    parameters: Vec<seaglass_registry_model::ParameterDef>,
) -> seaglass_registry_model::TransformationMetadata {
    seaglass_registry_model::TransformationMetadata {
        name,
        category: seaglass_registry_model::TransformationCategory::String,
        description: String::new(),
        parameters,
        output_modes: Vec::new(),
        examples: Vec::new(),
        validation_rules: Vec::new(),
        performance_hints: seaglass_registry_model::PerformanceHints::default(),
        memory_hints: seaglass_registry_model::MemoryHints::default(),
    }
}
