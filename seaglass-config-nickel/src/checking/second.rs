/// Validate all transformations in a pipeline JSON against registry metadata.
///
/// Returns a list of violations. Empty list means all parameters are valid.
/// Unknown transformation types are silently skipped (they may be plugins).
#[cfg(feature = "registry-contracts")]
pub fn validate_pipeline_contracts(
    pipeline_json: &serde_json::Value,
    metadata: &[seaglass_registry_model::TransformationMetadata],
) -> Vec<ContractViolation> {
    debug_assert!(
        pipeline_json.is_object(),
        "pipeline JSON should be an object"
    );
    debug_assert!(
        metadata
            .iter()
            .all(|meta| meta.parameters.len() <= max_parameters_per_transformation_usize()),
        "metadata parameters should stay within registry limits"
    );
    assert!(metadata.len() <= max_contract_output_entries_usize());

    let mut violations = Vec::new();
    let nodes = match pipeline_json
        .get("pipeline")
        .and_then(|pipeline| pipeline.as_array())
    {
        Some(nodes) => nodes,
        None => return violations,
    };

    for node in nodes {
        let node_id = node
            .get("id")
            .and_then(|id| id.as_str())
            .unwrap_or("unknown");
        let transforms = match node
            .get("transformations")
            .and_then(|transformations| transformations.as_array())
        {
            Some(transforms) => transforms,
            None => continue,
        };

        for transform in transforms {
            let type_name = match transform.get("type").and_then(|kind| kind.as_str()) {
                Some(type_name) => type_name,
                None => continue,
            };
            // The executor skips a disabled transformation, so its parameter record is not
            // part of the running configuration; required-parameter checks already followed
            // this rule, and unknown parameters must not fail validate or warn on a run.
            if transform.get("enabled").and_then(serde_json::Value::as_bool) == Some(false) {
                continue;
            }

            let Some(meta) = metadata.iter().find(|meta| meta.name == type_name) else {
                continue;
            };
            validate_transform_params(
                TransformParamsValidation {
                    node_id,
                    type_name,
                    transform,
                    metadata: meta,
                },
                &mut violations,
            );
        }
    }

    violations
}

/// Validate all transformations in a pipeline JSON against ABI provider operation metadata.
#[cfg(feature = "registry-contracts")]
pub fn validate_pipeline_contracts_from_operations(
    pipeline_json: &serde_json::Value,
    operations: &[seaglass_registry_model::OperationMetadata],
) -> Vec<ContractViolation> {
    debug_assert!(operations.len() <= max_contract_output_entries_usize());
    let mut violations = Vec::new();
    let nodes = match pipeline_json
        .get("pipeline")
        .and_then(|pipeline| pipeline.as_array())
    {
        Some(nodes) => nodes,
        None => return violations,
    };

    for node in nodes {
        let node_id = node
            .get("id")
            .and_then(|id| id.as_str())
            .unwrap_or("unknown");
        let transforms = match node
            .get("transformations")
            .and_then(|transformations| transformations.as_array())
        {
            Some(transforms) => transforms,
            None => continue,
        };

        for transform in transforms {
            let type_name = match transform.get("type").and_then(|kind| kind.as_str()) {
                Some(type_name) => type_name,
                None => continue,
            };
            if transform.get("enabled").and_then(serde_json::Value::as_bool) == Some(false) {
                continue;
            }
            let Some(operation) = operations
                .iter()
                .find(|operation| operation.name.as_str() == type_name)
            else {
                continue;
            };
            validate_operation_params(
                OperationParamsValidation {
                    node_id,
                    type_name,
                    transform,
                    operation,
                },
                &mut violations,
            );
        }
    }

    violations
}
