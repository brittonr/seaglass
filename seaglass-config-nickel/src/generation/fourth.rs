/// Build a complete dynamic pipeline contract that includes per-transformation
/// parameter validation.
///
/// Takes the static pipeline contract source and transformation metadata, then
/// adds wrapper contracts that first apply the static `Transformation` and
/// `_TransformationStrict` contracts before dispatching to registry-backed
/// params validation. Unknown transformation names pass through this dynamic
/// params layer so compatibility imports can preserve legacy payloads; strict
/// authored semantic validation separately requires registry facts or declared
/// `plugin:`/`custom:` extension markers.
#[cfg(feature = "registry-contracts")]
pub fn build_dynamic_pipeline_contract(
    static_contract: &str,
    metadata_list: &[seaglass_registry_model::TransformationMetadata],
) -> String {
    debug_assert!(
        !static_contract.trim().is_empty(),
        "static contract should not be empty"
    );
    debug_assert!(metadata_list.len() <= max_contract_output_entries_usize());
    assert_metadata_list_within_bounds(metadata_list);

    let validator = generate_transformation_validator(metadata_list);
    let strict_dynamic_definitions = format!(
        r#"

  _TransformationParamsValidator = {validator},

  _TransformationStrictDynamic = fun label value =>
    let checked = value | _TransformationStrict in
    _TransformationParamsValidator label checked,"#
    );
    let compatibility_dynamic_definition = r#"

  _TransformationDynamic = fun label value =>
    let checked = value | Transformation in
    _TransformationParamsValidator label checked,"#;

    let with_strict_dynamic = insert_after_record_definition(RecordInsertion {
        contract: static_contract,
        marker: TRANSFORMATION_STRICT_DEFINITION_MARKER,
        prefix: TRANSFORMATION_STRICT_DEFINITION_PREFIX,
        insertion: &strict_dynamic_definitions,
    });
    let with_strict_reference = with_strict_dynamic.replace(
        TRANSFORMATION_STRICT_ARRAY_REFERENCE,
        TRANSFORMATION_STRICT_DYNAMIC_ARRAY_REFERENCE,
    );
    let with_compatibility_dynamic = insert_after_record_definition(RecordInsertion {
        contract: &with_strict_reference,
        marker: TRANSFORMATION_DEFINITION_MARKER,
        prefix: TRANSFORMATION_DEFINITION_PREFIX,
        insertion: compatibility_dynamic_definition,
    });
    let output = with_compatibility_dynamic.replace(
        TRANSFORMATION_ARRAY_REFERENCE,
        TRANSFORMATION_DYNAMIC_ARRAY_REFERENCE,
    );

    assert_contract_output_within_bound(
        &output,
        dynamic_pipeline_contract_output_cap(static_contract, metadata_list),
    );
    output
}

/// Build a dynamic pipeline contract from backend-neutral ABI operation metadata.
#[cfg(feature = "registry-contracts")]
pub fn build_dynamic_pipeline_contract_from_operations(
    static_contract: &str,
    operations: &[seaglass_registry_model::OperationMetadata],
) -> String {
    let metadata = metadata_from_operations(operations);
    build_dynamic_pipeline_contract(static_contract, &metadata)
}

struct RecordInsertion<'a> {
    contract: &'a str,
    marker: &'a str,
    prefix: &'a str,
    insertion: &'a str,
}

/// Insert generated definitions immediately after an existing record contract.
#[cfg(feature = "registry-contracts")]
fn insert_after_record_definition(input: RecordInsertion<'_>) -> String {
    let RecordInsertion {
        contract,
        marker,
        prefix,
        insertion,
    } = input;
    debug_assert!(!contract.trim().is_empty(), "contract should not be empty");
    debug_assert!(!marker.trim().is_empty(), "marker should not be empty");
    debug_assert!(!prefix.trim().is_empty(), "prefix should not be empty");
    debug_assert!(
        !insertion.trim().is_empty(),
        "insertion should not be empty"
    );

    let definition_start_byte = match contract.find(marker) {
        Some(byte_offset) => byte_offset,
        None => return contract.to_string(),
    };
    let body_start_byte = definition_start_byte.saturating_add(prefix.len());
    let rest = &contract[body_start_byte..];
    debug_assert!(
        rest.starts_with('{'),
        "record definition body should start with a brace"
    );

    let Some(end_index_bytes) = record_definition_end_byte(rest) else {
        return contract.to_string();
    };
    let definition_end_byte = body_start_byte.saturating_add(end_index_bytes);
    let insertion_byte = if contract[definition_end_byte..].starts_with(DEFINITION_SEPARATOR) {
        definition_end_byte.saturating_add(DEFINITION_SEPARATOR.len())
    } else {
        definition_end_byte
    };

    format!(
        "{}{}{}",
        &contract[..insertion_byte],
        insertion,
        &contract[insertion_byte..]
    )
}

#[cfg(feature = "registry-contracts")]
fn record_definition_end_byte(rest: &str) -> Option<usize> {
    let mut brace_nesting_depth_count = 0usize;
    for (char_index_bytes, ch) in rest.char_indices() {
        match ch {
            '{' => brace_nesting_depth_count = brace_nesting_depth_count.saturating_add(1),
            '}' => {
                brace_nesting_depth_count = brace_nesting_depth_count.saturating_sub(1);
                if brace_nesting_depth_count == 0 {
                    return Some(char_index_bytes.saturating_add(ch.len_utf8()));
                }
            }
            _ => {}
        }
    }
    None
}

// --- Internal helpers ---

#[cfg(feature = "registry-contracts")]
fn escaped_field_name_len(name: &str, max_name_bytes: usize) -> usize {
    seaglass_nickel_eval::nickel_utils::escape_field_name(name).len().min(
        max_name_bytes
            .saturating_mul(ESCAPED_NAME_WORST_CASE_MULTIPLIER)
            .saturating_add(QUOTED_FIELD_DELIMITER_BYTES),
    )
}

#[cfg(feature = "registry-contracts")]
fn param_contract_field_output_cap(param: &seaglass_registry_model::ParameterDef, max_name_bytes: usize) -> usize {
    let mut field_byte_count =
        escaped_field_name_len(&param.name, max_name_bytes).saturating_add(" | String".len());

    if !param.required {
        field_byte_count = field_byte_count.saturating_add(" | optional".len());
    }

    if let Some(default) = &param.default_value {
        field_byte_count = field_byte_count
            .saturating_add(" | default = \"\"".len())
            .saturating_add(seaglass_nickel_eval::nickel_utils::escape_nickel_string(default).len());
    }

    field_byte_count
}

#[cfg(feature = "registry-contracts")]
fn params_block_output_cap(parameters: &[seaglass_registry_model::ParameterDef], bounds: NameParameterBounds) -> usize {
    debug_assert!(parameters.len() <= bounds.max_parameter_count);
    let parameter_count = parameters.len().min(bounds.max_parameter_count);

    PARAMS_BLOCK_LITERAL_BYTES
        .saturating_add(
            parameters
                .iter()
                .take(bounds.max_parameter_count)
                .map(|param| param_contract_field_output_cap(param, bounds.max_name_bytes))
                .fold(0usize, |total_bytes, field_bytes| {
                    total_bytes.saturating_add(field_bytes)
                }),
        )
        .saturating_add(
            parameter_count
                .saturating_sub(1)
                .saturating_mul(PARAMS_BLOCK_FIELD_SEPARATOR_BYTES),
        )
}
