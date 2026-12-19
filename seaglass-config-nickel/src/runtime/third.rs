struct DiagnosticContextInput<'a> {
    mode: &'a str,
    type_name: &'a str,
    source_label: &'a str,
    field_context: &'a str,
    remediation: &'a str,
}

struct TypedSourceContextInput<'a> {
    type_name: &'a str,
    source_label: &'a str,
}

struct LabeledSource<'a> {
    source: &'a str,
    source_label: &'a str,
}

fn diagnostic_context(input: DiagnosticContextInput<'_>) -> seaglass_nickel_eval::NickelDiagnosticContext {
    seaglass_nickel_eval::NickelDiagnosticContext {
        mode: Some(input.mode.to_string()),
        contract_family: Some(input.type_name.to_string()),
        type_name: Some(input.type_name.to_string()),
        source_label: Some(authored_source_label(input.source_label).to_string()),
        field_context: Some(input.field_context.to_string()),
        remediation: Some(input.remediation.to_string()),
    }
}

fn typed_source_context(input: TypedSourceContextInput<'_>) -> seaglass_nickel_eval::NickelDiagnosticContext {
    let mode = typed_mode_name(input.type_name);
    diagnostic_context(DiagnosticContextInput {
        mode,
        type_name: input.type_name,
        source_label: input.source_label,
        field_context: FIELD_CONTEXT_TYPED_CONTRACT,
        remediation: REMEDIATION_TYPED_CONTRACT,
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn typed_mode_name(type_name: &str) -> &str {
    type_name
}


fn authored_source_label(source_label: &str) -> &str {
    if seaglass_kernel::pipeline::ProviderEndpointSpec::value_contains_inline_credentials(source_label) {
        "authored source path omitted"
    } else {
        source_label
    }
}

fn pipeline_source_context(
    source_label: &str,
) -> seaglass_nickel_eval::NickelDiagnosticContext {
    diagnostic_context(DiagnosticContextInput {
        mode: MODE_STRICT_AUTHORED,
        type_name: MODE_STRICT_AUTHORED,
        source_label,
        field_context: FIELD_CONTEXT_PIPELINE_GRAPH,
        remediation: REMEDIATION_PIPELINE_STRICT,
    })
}


fn mapping_source_context(
    source_label: &str,
) -> seaglass_nickel_eval::NickelDiagnosticContext {
    diagnostic_context(DiagnosticContextInput {
        mode: MODE_MAPPING_STRICT_AUTHORED,
        type_name: MODE_MAPPING_STRICT_AUTHORED,
        source_label,
        field_context: FIELD_CONTEXT_MAPPING_DOCUMENT,
        remediation: REMEDIATION_MAPPING_STRICT,
    })
}

/// Evaluate authored mapping source with `MappingStrict` and semantic invariants.
pub fn evaluate_mapping_strict_str<T: DeserializeOwned>(source: &str) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_mapping_strict_str_with_label(LabeledSource {
        source,
        source_label: SOURCE_LABEL_AUTHORED_MAPPING,
    })
}

/// Evaluate an authored mapping file with `MappingStrict` and semantic invariants.
pub fn evaluate_mapping_strict_file<T: DeserializeOwned>(path: &std::path::Path) -> Result<T, seaglass_nickel_eval::NickelError> {
    let source_label = path.display().to_string();
    evaluate_mapping_strict_file_with_label(path, &source_label)
}

fn evaluate_mapping_strict_str_with_label<T: DeserializeOwned>(
    input: LabeledSource<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let context = mapping_source_context(input.source_label);
    let value: serde_json::Value = evaluate_with_contract(ContractSource {
        source: input.source,
        contract: crate::contracts::MAPPING,
        type_name: "MappingStrict",
    })
    .map_err(|error| redact_sensitive_mapping_error(error).with_diagnostic_context(context.clone()))?;
    validate_strict_mapping_value(&value)
        .map_err(|error| redact_sensitive_mapping_error(error).with_diagnostic_context(context.clone()))?;
    deserialize_value(value, "mapping")
}

fn evaluate_mapping_strict_file_with_label<T: DeserializeOwned>(
    path: &std::path::Path,
    source_label: &str,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let context = mapping_source_context(source_label);
    let value: serde_json::Value = evaluate_file_with_contract(ContractFile {
        path,
        contract: crate::contracts::MAPPING,
        type_name: "MappingStrict",
    })
    .map_err(|error| redact_sensitive_mapping_error(error).with_diagnostic_context(context.clone()))?;
    validate_strict_mapping_value(&value)
        .map_err(|error| redact_sensitive_mapping_error(error).with_diagnostic_context(context.clone()))?;
    deserialize_value(value, "mapping")
}
