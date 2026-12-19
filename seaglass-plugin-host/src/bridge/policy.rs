//! Pure capability, parameter-coercion, and schema validation helpers for `ProcessPortHost`.

const MAX_SOURCE_SCHEMA_FIELDS: usize = 256;
const MAX_ENDPOINT_PARAMETERS: usize = 256;

struct RawParamEntry<'a> {
    key: &'a str,
    value: &'a str,
}

pub(crate) fn clamp_abi_limits(
    requested: seaglass_registry_model::AbiLimits,
    host: seaglass_registry_model::AbiLimits,
) -> seaglass_registry_model::AbiLimits {
    seaglass_registry_model::AbiLimits {
        max_name_bytes: requested.max_name_bytes.min(host.max_name_bytes),
        max_parameters: requested.max_parameters.min(host.max_parameters),
        max_plan_depth: requested.max_plan_depth.min(host.max_plan_depth),
        max_plan_steps: requested.max_plan_steps.min(host.max_plan_steps),
        max_payload_bytes: requested.max_payload_bytes.min(host.max_payload_bytes),
        max_rows: requested.max_rows.min(host.max_rows),
        max_endpoint_bytes: requested.max_endpoint_bytes.min(host.max_endpoint_bytes),
    }
}

pub(crate) fn ensure_source_endpoint_capabilities(
    endpoint: &seaglass_registry_model::EndpointMetadata,
) -> Result<(), seaglass_registry_model::ProviderHostError> {
    if !endpoint
        .capabilities
        .contains(&seaglass_registry_model::ProviderCapability::SourceRead)
        || !endpoint
            .capabilities
            .contains(&seaglass_registry_model::ProviderCapability::ProcessSpawn)
    {
        return Err(seaglass_registry_model::ProviderHostError::BoundaryViolation(
            "process-port source endpoint must declare source_read and process_spawn capabilities"
                .to_string(),
        ));
    }
    Ok(())
}

pub(crate) fn ensure_transform_endpoint_capabilities(
    endpoint: &seaglass_registry_model::EndpointMetadata,
) -> Result<(), seaglass_registry_model::ProviderHostError> {
    if !endpoint
        .capabilities
        .contains(&seaglass_registry_model::ProviderCapability::TransformExecute)
        || !endpoint
            .capabilities
            .contains(&seaglass_registry_model::ProviderCapability::ProcessSpawn)
    {
        return Err(seaglass_registry_model::ProviderHostError::BoundaryViolation(
            "process-port transform endpoint must declare transform_execute and process_spawn capabilities"
                .to_string(),
        ));
    }
    Ok(())
}

pub(crate) fn validate_source_output_schema(
    schema: &seaglass_registry_model::TableSchema,
) -> Result<(), String> {
    debug_assert!(MAX_SOURCE_SCHEMA_FIELDS > 0);
    if schema.fields.len() > MAX_SOURCE_SCHEMA_FIELDS {
        return Err(
            "process-port invoke_source output_schema exceeds host width budget".to_string(),
        );
    }
    let mut seen = std::collections::BTreeSet::new();
    for field in &schema.fields {
        if field.name.trim().is_empty() {
            return Err(
                "process-port invoke_source output_schema contains empty field name".to_string(),
            );
        }
        if seen.len() >= MAX_SOURCE_SCHEMA_FIELDS {
            return Err(
                "process-port invoke_source output_schema exceeds host width budget".to_string(),
            );
        }
        if !seen.insert(field.name.as_str()) {
            return Err(format!(
                "process-port invoke_source output_schema contains duplicate field '{}'",
                field.name
            ));
        }
    }
    debug_assert_eq!(seen.len(), schema.fields.len());
    Ok(())
}

pub(crate) fn validate_sink_facts_idempotency(
    facts: &seaglass_registry_model::SharedSinkPolicyFacts,
    declaration: &seaglass_registry_model::PluginSinkDeclaration,
) -> Result<(), seaglass_registry_model::ProviderHostError> {
    let is_key_required = facts.require_idempotency
        || (declaration.requires_idempotency_key
            && facts.write_mode != seaglass_registry_model::SharedSinkWriteMode::DryRun);
    debug_assert!(is_key_required || !facts.require_idempotency);
    if is_key_required
        && (!facts.require_idempotency
            || facts
                .idempotency_key
                .as_deref()
                .is_none_or(|key| key.trim().is_empty()))
    {
        return Err(
            seaglass_registry_model::ProviderHostError::BoundaryViolation(
                "process-port sink facts require a non-empty idempotency_key".to_string(),
            ),
        );
    }
    if facts
        .idempotency_key
        .as_deref()
        .is_some_and(|key| key.trim().is_empty())
    {
        return Err(
            seaglass_registry_model::ProviderHostError::BoundaryViolation(
                "process-port sink facts idempotency_key must not be empty".to_string(),
            ),
        );
    }
    debug_assert!(!is_key_required || facts.idempotency_key.is_some());
    Ok(())
}

pub(crate) fn typed_endpoint_params(
    endpoint: &seaglass_registry_model::ProviderEndpointSpec,
    metadata: &seaglass_registry_model::EndpointMetadata,
    max_parameters: u32,
) -> Result<
    std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    seaglass_registry_model::ProviderHostError,
> {
    debug_assert!(!endpoint.endpoint().is_empty());
    let Ok(param_count) = u32::try_from(endpoint.params().len()) else {
        return Err(seaglass_registry_model::ProviderHostError::Configuration(
            "provider parameters exceed host limit".to_string(),
        ));
    };
    if param_count > max_parameters {
        return Err(seaglass_registry_model::ProviderHostError::Configuration(
            "provider parameters exceed host limit".to_string(),
        ));
    }
    let mut params = std::collections::BTreeMap::new();
    for (key, value) in endpoint.params() {
        let Ok(current_len) = u32::try_from(params.len()) else {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "provider parameters exceed host limit".to_string(),
            ));
        };
        if current_len >= max_parameters {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "provider parameters exceed host limit".to_string(),
            ));
        }
        if params.len() >= MAX_ENDPOINT_PARAMETERS {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "provider parameters exceed host limit".to_string(),
            ));
        }
        let entry = RawParamEntry { key, value };
        let converted = coerce_endpoint_param(entry, metadata)?;
        params.insert(key.clone(), converted);
    }
    for field in &metadata.parameter_schema.fields {
        if field.required && !params.contains_key(&field.name) && field.default_value.is_none() {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                format!("missing provider parameter: {}", field.name),
            ));
        }
    }
    debug_assert!(u32::try_from(params.len()).is_ok_and(|len| len <= max_parameters));
    Ok(params)
}

fn coerce_endpoint_param(
    entry: RawParamEntry<'_>,
    metadata: &seaglass_registry_model::EndpointMetadata,
) -> Result<seaglass_registry_model::AbiValue, seaglass_registry_model::ProviderHostError> {
    let key = entry.key;
    let value = entry.value;
    debug_assert!(!key.is_empty());
    let field = metadata
        .parameter_schema
        .fields
        .iter()
        .find(|item| item.name == key);
    if field.is_none() && !metadata.parameter_schema.allow_extra {
        return Err(seaglass_registry_model::ProviderHostError::Configuration(
            format!("unknown provider parameter: {key}"),
        ));
    }
    let converted = match field.map(|item| &item.value_type) {
        Some(seaglass_registry_model::ParameterValueType::Integer) => {
            seaglass_registry_model::AbiValue::I64(value.parse().map_err(|_| {
                seaglass_registry_model::ProviderHostError::Configuration(format!(
                    "invalid integer provider parameter: {key}"
                ))
            })?)
        }
        Some(seaglass_registry_model::ParameterValueType::Float) => {
            seaglass_registry_model::AbiValue::F64(value.parse().map_err(|_| {
                seaglass_registry_model::ProviderHostError::Configuration(format!(
                    "invalid float provider parameter: {key}"
                ))
            })?)
        }
        Some(seaglass_registry_model::ParameterValueType::Boolean) => {
            seaglass_registry_model::AbiValue::Bool(value.parse().map_err(|_| {
                seaglass_registry_model::ProviderHostError::Configuration(format!(
                    "invalid boolean provider parameter: {key}"
                ))
            })?)
        }
        Some(
            seaglass_registry_model::ParameterValueType::Array(_)
            | seaglass_registry_model::ParameterValueType::Object(_),
        ) => {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                format!("provider parameter requires a structured host binding: {key}"),
            ));
        }
        Some(seaglass_registry_model::ParameterValueType::Enum(allowed))
            if !allowed.contains(&value.to_string()) =>
        {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                format!("invalid enum provider parameter: {key}"),
            ));
        }
        Some(
            seaglass_registry_model::ParameterValueType::String
            | seaglass_registry_model::ParameterValueType::Column
            | seaglass_registry_model::ParameterValueType::Regex
            | seaglass_registry_model::ParameterValueType::Enum(_),
        )
        | None => seaglass_registry_model::AbiValue::String(value.to_string()),
    };
    debug_assert!(field.is_some() || metadata.parameter_schema.allow_extra);
    Ok(converted)
}
