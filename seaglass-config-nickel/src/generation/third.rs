/// Generate a combined contract record covering all transformations.
///
/// Produces a Nickel record keyed by transformation type name:
/// ```nickel
/// {
///   Trim = { params | { .. } | optional, .. },
///   Round = { params | { decimals | String | optional | default = "2" } | optional, .. },
///   ...
/// }
/// ```
#[cfg(feature = "registry-contracts")]
pub fn generate_all_contracts(metadata_list: &[seaglass_registry_model::TransformationMetadata]) -> String {
    assert_metadata_list_within_bounds(metadata_list);

    let output = if metadata_list.is_empty() {
        "{}".to_string()
    } else {
        let mut entries = Vec::with_capacity(metadata_list.len());
        for meta in metadata_list {
            let params_block = generate_params_block(&meta.name, &meta.parameters);
            entries.push(format!(
                "  {name} = {params_block}",
                name = seaglass_nickel_eval::nickel_utils::escape_field_name(&meta.name)
            ));
        }

        let entries_str = entries.join(",\n");
        format!("{{\n{entries_str},\n}}")
    };

    assert_contract_output_within_bound(&output, all_contracts_output_cap(metadata_list));
    output
}

/// Look up a single transformation's contract source by type name.
///
/// Returns `None` for unknown types. The returned string can be passed
/// to `evaluate_with_contract`.
#[cfg(feature = "registry-contracts")]
pub fn transformation_contract_source(
    transform_type: &str,
    metadata_list: &[seaglass_registry_model::TransformationMetadata],
) -> Option<String> {
    // A name longer than the registry bound cannot match any metadata; the CLI passes user input
    // here, so treat it as unknown instead of panicking.
    if transform_type.len() > max_transformation_name_bytes_usize() {
        return None;
    }
    assert_metadata_list_within_bounds(metadata_list);

    metadata_list
        .iter()
        .find(|m| m.name == transform_type)
        .map(|meta| generate_params_contract(meta))
}

/// Generate a Nickel contract string for a provider ABI operation's `params` record.
///
/// This is the backend-neutral ABI/provider-metadata entry point for Nickel
/// consumers. It preserves the legacy contract shape while accepting
/// `OperationMetadata` directly.
#[cfg(feature = "registry-contracts")]
pub fn generate_operation_params_contract(operation: &seaglass_registry_model::OperationMetadata) -> String {
    let metadata = metadata_from_operation(operation);
    generate_params_contract(&metadata)
}

/// Generate a combined contract record from ABI operation metadata.
#[cfg(feature = "registry-contracts")]
pub fn generate_operation_contracts(operations: &[seaglass_registry_model::OperationMetadata]) -> String {
    let metadata = metadata_from_operations(operations);
    generate_all_contracts(&metadata)
}

/// Generate combined contracts for every transformation operation in a provider manifest.
#[cfg(feature = "registry-contracts")]
pub fn generate_provider_contracts(manifest: &seaglass_registry_model::PluginManifest) -> String {
    generate_operation_contracts(&manifest.operations)
}

/// Look up a single ABI operation's contract source by operation name.
#[cfg(feature = "registry-contracts")]
pub fn operation_contract_source(
    operation_name: &str,
    operations: &[seaglass_registry_model::OperationMetadata],
) -> Option<String> {
    assert!(operation_name.len() <= max_transformation_name_bytes_usize());
    let metadata = metadata_from_operations(operations);
    transformation_contract_source(operation_name, &metadata)
}

/// Generate a Nickel contract for a plugin's parameter schema.
///
/// Reuses the same `ParameterDef → Nickel field` mapping as transformation contracts.
/// Produces a standalone contract record:
/// ```nickel
/// { param1 | String, param2 | Number | optional, ... }
/// ```
#[cfg(feature = "registry-contracts")]
pub fn generate_plugin_contract(plugin_name: &str, parameters: &[seaglass_registry_model::ParameterDef]) -> String {
    assert!(plugin_name.len() <= max_transformation_name_bytes_usize());
    assert_parameter_list_within_bounds(parameters);

    let output = if parameters.is_empty() {
        format!("# Contract for plugin {plugin_name}\n{{ .. }}")
    } else {
        let mut fields = Vec::with_capacity(parameters.len());
        for param in parameters {
            fields.push(param_to_nickel_field(param));
        }

        let fields_str = fields.join(",\n  ");
        format!("# Contract for plugin {plugin_name}\n{{\n  {fields_str},\n}}")
    };

    assert_contract_output_within_bound(
        &output,
        plugin_contract_output_cap(plugin_name, parameters),
    );
    output
}

/// Generate a Nickel validator function that matches on `type` and applies
/// the correct params contract for each known transformation.
///
/// Produces a Nickel `fun label value =>` contract that can replace the
/// open `params | { .. }` in the pipeline's Transformation contract.
/// Unknown transformation types pass through this params validator; strict
/// authored evaluation separately rejects unqualified unknown names unless the
/// name is a registry fact or declared extension marker.
///
/// Example output:
/// ```nickel
/// fun label value =>
///   let t = value."type" in
///   if t == "RegexReplace" then
///     value | { params | { pattern | String, replacement | String } }
///   else if t == "Split" then
///     value | { params | { delimiter | String } }
///   else
///     value
/// ```
#[cfg(feature = "registry-contracts")]
pub fn generate_transformation_validator(metadata_list: &[seaglass_registry_model::TransformationMetadata]) -> String {
    debug_assert!(metadata_list.len() <= max_contract_output_entries_usize());
    debug_assert!(
        metadata_list
            .iter()
            .all(|meta| meta.parameters.len() <= max_parameters_per_transformation_usize()),
        "metadata parameters should stay within registry limits"
    );
    assert_metadata_list_within_bounds(metadata_list);

    // Only generate branches for transformations with actual parameter constraints.
    // No-param transforms use `{ .. }` which adds no value over the base contract.
    let constrained: Vec<_> = metadata_list
        .iter()
        .filter(|m| !m.parameters.is_empty())
        .collect();

    let output = if constrained.is_empty() {
        "fun label value => value".to_string()
    } else {
        let validator_line_count = constrained
            .len()
            .saturating_add(TRANSFORMATION_VALIDATOR_FIXED_LINE_COUNT);
        let mut lines = Vec::with_capacity(validator_line_count);
        lines.push("fun label value =>".to_string());
        lines.push("  let t = value.\"type\" in".to_string());
        // Guard: params may be absent (contract marks it optional).
        // When absent, skip per-type param validation entirely.
        lines.push("  let has_params = std.record.has_field \"params\" value in".to_string());
        lines.push("  let p = if has_params then value.params else {} in".to_string());

        for (branch_index, meta) in constrained.iter().enumerate() {
            let name = seaglass_nickel_eval::nickel_utils::escape_nickel_string(&meta.name);
            let params_fields = generate_typed_params_fields(&meta.parameters);
            let keyword = if branch_index == 0 { "if" } else { "else if" };
            lines.push(format!("  {keyword} t == \"{name}\" then"));
            // Only validate params if present — transforms can get their config
            // from top-level fields (e.g., where_clause) instead of params.
            lines.push(format!(
                "    if has_params then value & {{ params = p | {{ {params_fields}, .. }} }} else value"
            ));
        }

        lines.push("  else".to_string());
        lines.push("    value".to_string());
        lines.join("\n")
    };

    assert_contract_output_within_bound(
        &output,
        transformation_validator_output_cap(metadata_list),
    );
    output
}
