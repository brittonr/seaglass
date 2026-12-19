#[cfg(feature = "registry-contracts")]
fn params_contract_output_cap(meta: &seaglass_registry_model::TransformationMetadata) -> usize {
    let max_parameter_count = max_parameters_per_transformation_usize();
    let max_name_bytes = max_transformation_name_bytes_usize();
    debug_assert!(meta.name.len() <= max_name_bytes);
    debug_assert!(meta.parameters.len() <= max_parameter_count);
    let parameter_count = meta.parameters.len().min(max_parameter_count);

    PARAMS_CONTRACT_LITERAL_BYTES
        .saturating_add(meta.name.len().min(max_name_bytes))
        .saturating_add(
            meta.parameters
                .iter()
                .take(max_parameter_count)
                .map(|param| param_contract_field_output_cap(param, max_name_bytes))
                .fold(0usize, |total_bytes, field_bytes| {
                    total_bytes.saturating_add(field_bytes)
                }),
        )
        .saturating_add(
            parameter_count
                .saturating_sub(1)
                .saturating_mul(PARAMS_CONTRACT_FIELD_SEPARATOR_BYTES),
        )
}

#[cfg(feature = "registry-contracts")]
fn all_contracts_output_cap(metadata_list: &[seaglass_registry_model::TransformationMetadata]) -> usize {
    debug_assert!(metadata_list.len() <= max_contract_output_entries_usize());
    let max_entry_count = max_contract_output_entries_usize();
    let max_parameter_count = max_parameters_per_transformation_usize();
    let max_name_bytes = max_transformation_name_bytes_usize();
    debug_assert!(
        metadata_list
            .iter()
            .all(|meta| meta.parameters.len() <= max_parameter_count),
        "metadata parameters should stay within registry limits"
    );
    let entry_count = metadata_list.len().min(max_entry_count);
    let name_parameter_bounds = NameParameterBounds {
        max_parameter_count,
        max_name_bytes,
    };

    ALL_CONTRACTS_LITERAL_BYTES
        .saturating_add(
            metadata_list
                .iter()
                .take(max_entry_count)
                .map(|meta| {
                    ALL_CONTRACT_ENTRY_LITERAL_BYTES
                        .saturating_add(escaped_field_name_len(&meta.name, max_name_bytes))
                        .saturating_add(params_block_output_cap(
                            &meta.parameters,
                            name_parameter_bounds,
                        ))
                })
                .fold(0usize, |total_bytes, entry_bytes| {
                    total_bytes.saturating_add(entry_bytes)
                }),
        )
        .saturating_add(
            entry_count
                .saturating_sub(1)
                .saturating_mul(ALL_CONTRACT_ENTRY_SEPARATOR_BYTES),
        )
}

#[cfg(feature = "registry-contracts")]
fn plugin_contract_output_cap(plugin_name: &str, parameters: &[seaglass_registry_model::ParameterDef]) -> usize {
    debug_assert!(
        !plugin_name.trim().is_empty(),
        "plugin name should not be empty"
    );
    debug_assert!(parameters.len() <= max_parameters_per_transformation_usize());
    let max_parameter_count = max_parameters_per_transformation_usize();
    let max_name_bytes = max_transformation_name_bytes_usize();
    debug_assert!(plugin_name.len() <= max_name_bytes);
    let parameter_count = parameters.len().min(max_parameter_count);
    let plugin_name_bytes = plugin_name.len().min(max_name_bytes);

    PLUGIN_CONTRACT_LITERAL_BYTES
        .saturating_add(plugin_name.len().min(plugin_name_bytes))
        .saturating_add(
            parameters
                .iter()
                .take(max_parameter_count)
                .map(|param| param_contract_field_output_cap(param, max_name_bytes))
                .fold(0usize, |total_bytes, field_bytes| {
                    total_bytes.saturating_add(field_bytes)
                }),
        )
        .saturating_add(
            parameter_count
                .saturating_sub(1)
                .saturating_mul(PLUGIN_CONTRACT_FIELD_SEPARATOR_BYTES),
        )
}

#[cfg(feature = "registry-contracts")]
fn transformation_validator_output_cap(metadata_list: &[seaglass_registry_model::TransformationMetadata]) -> usize {
    debug_assert!(metadata_list.len() <= max_contract_output_entries_usize());
    let max_entry_count = max_contract_output_entries_usize();
    let max_parameter_count = max_parameters_per_transformation_usize();
    let max_name_bytes = max_transformation_name_bytes_usize();
    debug_assert!(
        metadata_list
            .iter()
            .all(|meta| meta.parameters.len() <= max_parameter_count),
        "metadata parameters should stay within registry limits"
    );
    let name_parameter_bounds = NameParameterBounds {
        max_parameter_count,
        max_name_bytes,
    };

    let constrained_entry_count = metadata_list
        .iter()
        .take(max_entry_count)
        .filter(|meta| !meta.parameters.is_empty())
        .count();

    TRANSFORMATION_VALIDATOR_LITERAL_BYTES
        .saturating_add(
            metadata_list
                .iter()
                .take(max_entry_count)
                .filter(|meta| !meta.parameters.is_empty())
                .map(|meta| {
                    TRANSFORMATION_VALIDATOR_BRANCH_LITERAL_BYTES
                        .saturating_add(
                            seaglass_nickel_eval::nickel_utils::escape_nickel_string(&meta.name).len().min(
                                max_name_bytes.saturating_mul(ESCAPED_NAME_WORST_CASE_MULTIPLIER),
                            ),
                        )
                        .saturating_add(typed_params_fields_output_cap(
                            &meta.parameters,
                            name_parameter_bounds,
                        ))
                })
                .fold(0usize, |total_bytes, branch_bytes| {
                    total_bytes.saturating_add(branch_bytes)
                }),
        )
        .saturating_add(constrained_entry_count)
}

#[cfg(feature = "registry-contracts")]
fn dynamic_pipeline_contract_output_cap(
    static_contract: &str,
    metadata_list: &[seaglass_registry_model::TransformationMetadata],
) -> usize {
    DYNAMIC_PIPELINE_CONTRACT_LITERAL_BYTES
        .saturating_add(DYNAMIC_PIPELINE_ARRAY_REFERENCE_BYTES)
        .saturating_add(static_contract.len())
        .saturating_add(transformation_validator_output_cap(metadata_list))
}

/// Generate a Nickel contract string for a single transformation's `params` record.
///
/// Maps each `ParameterDef` to a typed Nickel field with optional/default annotations.
/// Transformations with no parameters produce `{ .. }` (open record, accepts anything).
/// The outer record is open so the contract applies to a whole transformation record.
#[cfg(feature = "registry-contracts")]
pub fn generate_params_contract(meta: &seaglass_registry_model::TransformationMetadata) -> String {
    debug_assert!(
        !meta.name.trim().is_empty(),
        "metadata name should not be empty"
    );
    debug_assert!(
        meta.parameters.len() <= max_parameters_per_transformation_usize(),
        "parameter count should stay within registry limits"
    );
    assert!(meta.name.len() <= max_transformation_name_bytes_usize());
    assert_parameter_list_within_bounds(&meta.parameters);

    let output = if meta.name == JOIN_TRANSFORMATION_NAME {
        format!("# Contract for {name}\n{block}", name = meta.name, block = join_params_block())
    } else if meta.parameters.is_empty() {
        format!(
            "# Contract for {name}\n{{ params | {{ .. }} | optional, .. }}",
            name = meta.name
        )
    } else {
        let mut fields = Vec::with_capacity(meta.parameters.len());
        for param in &meta.parameters {
            fields.push(param_to_nickel_field(param));
        }

        let fields_str = fields.join(",\n    ");
        format!(
            "# Contract for {name}\n{{\n  params | {{\n    {fields_str},\n  }},\n  ..\n}}",
            name = meta.name
        )
    };

    assert_contract_output_within_bound(&output, params_contract_output_cap(meta));
    output
}
