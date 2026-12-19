#[cfg(feature = "registry-contracts")]
pub fn set_transformation_metadata(metadata: Vec<seaglass_registry_model::TransformationMetadata>) {
    if let Err(_returned_metadata) = TRANSFORMATION_METADATA.set(metadata) {
        eprintln!(
            "ignoring transformation metadata update because metadata was already initialized"
        );
    }
}

/// Set dynamic pipeline validation metadata from backend-neutral ABI operations.
#[cfg(feature = "registry-contracts")]
pub fn set_provider_operation_metadata(metadata: Vec<seaglass_registry_model::OperationMetadata>) {
    if let Err(_returned_metadata) = PROVIDER_OPERATION_METADATA.set(metadata) {
        eprintln!(
            "ignoring provider operation metadata update because metadata was already initialized"
        );
    }
}

#[cfg(feature = "registry-contracts")]
static TRANSFORMATION_METADATA: std::sync::OnceLock<
    Vec<seaglass_registry_model::TransformationMetadata>,
> = std::sync::OnceLock::new();

#[cfg(feature = "registry-contracts")]
static PROVIDER_OPERATION_METADATA: std::sync::OnceLock<
    Vec<seaglass_registry_model::OperationMetadata>,
> = std::sync::OnceLock::new();

#[cfg(feature = "registry-contracts")]
fn dynamic_pipeline_contract() -> Option<String> {
    if let Some(metadata) = PROVIDER_OPERATION_METADATA.get() {
        return Some(
            crate::contract_gen::build_dynamic_pipeline_contract_from_operations(
                crate::contracts::PIPELINE,
                metadata,
            ),
        );
    }

    let metadata = TRANSFORMATION_METADATA.get()?;
    Some(crate::contract_gen::build_dynamic_pipeline_contract(
        crate::contracts::PIPELINE,
        metadata,
    ))
}

fn endpoint_json_contains_inline_credentials(endpoint: &serde_json::Value) -> bool {
    ["provider", "endpoint"].into_iter().any(|key| {
        endpoint
            .get(key)
            .and_then(serde_json::Value::as_str)
            .is_some_and(
                seaglass_kernel::pipeline::ProviderEndpointSpec::value_contains_inline_credentials,
            )
    }) || endpoint
        .get("params")
        .and_then(serde_json::Value::as_object)
        .is_some_and(params_object_contains_inline_credentials)
}

fn params_object_contains_inline_credentials(
    params: &serde_json::Map<String, serde_json::Value>,
) -> bool {
    params.iter().any(|(key, param)| {
        seaglass_kernel::pipeline::ProviderEndpointSpec::param_contains_inline_credentials(
            seaglass_kernel::pipeline::ProviderParameterRef {
                key,
                value: param.as_str().unwrap_or_default(),
            },
        )
    })
}

fn endpoint_credential_violation(message: String) -> seaglass_nickel_eval::NickelError {
    seaglass_nickel_eval::NickelError::ContractViolation {
        message,
        contract: "PipelineEndpointCredentials".to_string(),
        location: None,
        diagnostic_context: None,
    }
}

fn validate_pipeline_endpoint_credentials(
    value: &serde_json::Value,
) -> Result<(), seaglass_nickel_eval::NickelError> {
    if let Some(io) = value.get("io") {
        validate_io_endpoint_credentials(io)?;
    }
    validate_node_transform_credentials(value)
}

fn validate_io_endpoint_credentials(
    io: &serde_json::Value,
) -> Result<(), seaglass_nickel_eval::NickelError> {
    for field in ["source_endpoint", "sink_endpoint"] {
        if io
            .get(field)
            .is_some_and(endpoint_json_contains_inline_credentials)
        {
            return Err(endpoint_credential_violation(format!(
                "pipeline io.{field} contains an inline credential"
            )));
        }
    }
    validate_io_endpoint_map_credentials(io)
}

fn validate_io_endpoint_map_credentials(
    io: &serde_json::Value,
) -> Result<(), seaglass_nickel_eval::NickelError> {
    for map_field in ["source_endpoints", "sink_endpoints"] {
        let Some(endpoints) = io.get(map_field).and_then(serde_json::Value::as_object) else {
            continue;
        };
        for (alias, endpoint) in endpoints {
            if seaglass_kernel::pipeline::ProviderEndpointSpec::param_is_sensitive(alias)
                || seaglass_kernel::pipeline::ProviderEndpointSpec::value_contains_inline_credentials(alias)
                || endpoint_json_contains_inline_credentials(endpoint)
            {
                return Err(endpoint_credential_violation(format!(
                    "pipeline io.{map_field}.{alias} contains an inline credential"
                )));
            }
        }
    }
    Ok(())
}

fn validate_node_transform_credentials(
    value: &serde_json::Value,
) -> Result<(), seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME.is_empty(),
        "provider transform type name must not be empty"
    );
    let Some(nodes) = value.get("pipeline").and_then(serde_json::Value::as_array) else {
        return Ok(());
    };
    debug_assert!(
        value.get("pipeline").is_some(),
        "extracted pipeline array must exist on value"
    );
    for node in nodes {
        let Some(transforms) = node
            .get("transformations")
            .and_then(serde_json::Value::as_array)
        else {
            continue;
        };
        for transform in transforms {
            let is_provider_transform = transform.get("type").and_then(serde_json::Value::as_str)
                == Some(seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME);
            if !is_provider_transform {
                continue;
            }
            if transform
                .get("params")
                .and_then(serde_json::Value::as_object)
                .is_some_and(params_object_contains_inline_credentials)
            {
                return Err(endpoint_credential_violation(
                    "pipeline ProviderTransform step contains an inline credential".to_string(),
                ));
            }
        }
    }
    Ok(())
}

fn validate_strict_pipeline_value(
    value: &serde_json::Value,
) -> Result<(), seaglass_nickel_eval::NickelError> {
    validate_pipeline_endpoint_credentials(value)?;
    let name_policy = strict_transform_name_policy();
    let validation = crate::pipeline_contract_invariants::validate_pipeline_graph_value_with_policy(
        value,
        &name_policy,
    );
    if validation.violations.is_empty() {
        return Ok(());
    }

    Err(seaglass_nickel_eval::NickelError::ContractViolation {
        message: crate::pipeline_contract_invariants::format_pipeline_graph_violations(
            &validation.violations,
        ),
        contract: "PipelineStrictGraph".to_string(),
        location: None,
        diagnostic_context: None,
    })
}

fn validate_strict_mapping_value(
    value: &serde_json::Value,
) -> Result<(), seaglass_nickel_eval::NickelError> {
    let validation = crate::mapping_contract_invariants::validate_mapping_contract_value(value);
    if validation.violations.is_empty() {
        return Ok(());
    }

    Err(seaglass_nickel_eval::NickelError::ContractViolation {
        message: crate::mapping_contract_invariants::format_mapping_contract_violations(
            &validation.violations,
        ),
        contract: "MappingStrictSemantics".to_string(),
        location: None,
        diagnostic_context: None,
    })
}

fn strict_transform_name_policy() -> crate::pipeline_contract_invariants::TransformNamePolicy {
    let mut policy = crate::pipeline_contract_invariants::TransformNamePolicy::strict_builtin();
    extend_strict_transform_name_policy_from_registry(&mut policy);
    policy
}

#[cfg(feature = "registry-contracts")]
fn extend_strict_transform_name_policy_from_registry(
    policy: &mut crate::pipeline_contract_invariants::TransformNamePolicy,
) {
    if let Some(metadata) = TRANSFORMATION_METADATA.get() {
        policy.extend_known_names(metadata.iter().map(|meta| meta.name.as_str()));
    }
    if let Some(metadata) = PROVIDER_OPERATION_METADATA.get() {
        policy.extend_known_names(metadata.iter().map(|operation| operation.name.as_str()));
    }
}

#[cfg(not(feature = "registry-contracts"))]
fn extend_strict_transform_name_policy_from_registry(
    _policy: &mut crate::pipeline_contract_invariants::TransformNamePolicy,
) {
}

fn deserialize_value<T: DeserializeOwned>(
    value: serde_json::Value,
    projection: &'static str,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    serde_json::from_value(value).map_err(|_| {
        seaglass_nickel_eval::NickelError::Deserialization(format!(
            "invalid typed {projection} projection"
        ))
    })
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional core returns diagnostics while caller-owned tests assert outcomes"
    )
)]
fn validate_registry_pipeline_value(
    value: &serde_json::Value,
) -> Result<(), seaglass_nickel_eval::NickelError> {
    let mut violations = Vec::new();
    if let Some(metadata) = TRANSFORMATION_METADATA.get() {
        violations.extend(crate::contract_validation::validate_pipeline_contracts(
            value, metadata,
        ));
    }
    if let Some(metadata) = PROVIDER_OPERATION_METADATA.get() {
        violations.extend(
            crate::contract_validation::validate_pipeline_contracts_from_operations(
                value, metadata,
            ),
        );
    }
    if violations.is_empty() {
        return Ok(());
    }

    Err(seaglass_nickel_eval::NickelError::ContractViolation {
        message: violations
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
            .join("; "),
        contract: "RegistryBackedPipelineParameters".to_string(),
        location: None,
        diagnostic_context: None,
    })
}
