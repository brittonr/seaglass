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

fn validate_strict_pipeline_value(value: &serde_json::Value) -> Result<(), seaglass_nickel_eval::NickelError> {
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

fn validate_strict_mapping_value(value: &serde_json::Value) -> Result<(), seaglass_nickel_eval::NickelError> {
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

fn deserialize_value<T: DeserializeOwned>(value: serde_json::Value) -> Result<T, seaglass_nickel_eval::NickelError> {
    serde_json::from_value(value).map_err(|error| seaglass_nickel_eval::NickelError::Deserialization(error.to_string()))
}

#[cfg(feature = "registry-contracts")]
fn evaluate_pipeline_compatibility_str<T: DeserializeOwned>(
    request: ContractSource<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let contract = dynamic_pipeline_contract().unwrap_or_else(|| request.contract.to_string());
    let value: serde_json::Value = evaluate_with_contract(ContractSource {
        source: request.source,
        contract: &contract,
        type_name: request.type_name,
    })?;
    validate_registry_pipeline_value(&value)?;
    deserialize_value(value)
}

#[cfg(feature = "registry-contracts")]
fn evaluate_pipeline_compatibility_file<T: DeserializeOwned>(
    request: ContractFile<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let contract = dynamic_pipeline_contract().unwrap_or_else(|| request.contract.to_string());
    let value: serde_json::Value = evaluate_file_with_contract(ContractFile {
        path: request.path,
        contract: &contract,
        type_name: request.type_name,
    })?;
    validate_registry_pipeline_value(&value)?;
    deserialize_value(value)
}

#[cfg(feature = "registry-contracts")]
fn evaluate_pipeline_compatibility_file_with_paths<T: DeserializeOwned>(
    request: ContractFileWithPaths<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let contract = dynamic_pipeline_contract().unwrap_or_else(|| request.contract.to_string());
    let value: serde_json::Value = evaluate_file_with_contract_and_paths(ContractFileWithPaths {
        path: request.path,
        contract: &contract,
        type_name: request.type_name,
        import_paths: request.import_paths,
    })?;
    validate_registry_pipeline_value(&value)?;
    deserialize_value(value)
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_registry_pipeline_value(value: &serde_json::Value) -> Result<(), seaglass_nickel_eval::NickelError> {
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
