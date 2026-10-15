#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
pub const fn pipeline_contract_mode_diagnostic(mode: PipelineContractMode) -> &'static str {
    match mode {
        PipelineContractMode::StrictAuthored => {
            "strict authored pipeline contract selected: PipelineStrict"
        }
        PipelineContractMode::CompatibilityImport => {
            "compatibility import pipeline contract selected: Pipeline"
        }
    }
}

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
        source_label: Some(input.source_label.to_string()),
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
    match type_name {
        "Pipeline" => MODE_COMPATIBILITY_IMPORT,
        "MappingDocument" => MODE_MAPPING_COMPATIBILITY_IMPORT,
        other => other,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
const fn pipeline_mode_name(mode: PipelineContractMode) -> &'static str {
    match mode {
        PipelineContractMode::StrictAuthored => MODE_STRICT_AUTHORED,
        PipelineContractMode::CompatibilityImport => MODE_COMPATIBILITY_IMPORT,
    }
}

fn pipeline_source_context(
    mode: PipelineContractMode,
    source_label: &str,
) -> seaglass_nickel_eval::NickelDiagnosticContext {
    diagnostic_context(DiagnosticContextInput {
        mode: pipeline_mode_name(mode),
        type_name: pipeline_mode_name(mode),
        source_label,
        field_context: FIELD_CONTEXT_PIPELINE_GRAPH,
        remediation: pipeline_remediation(mode),
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
const fn pipeline_remediation(mode: PipelineContractMode) -> &'static str {
    match mode {
        PipelineContractMode::StrictAuthored => REMEDIATION_PIPELINE_STRICT,
        PipelineContractMode::CompatibilityImport => REMEDIATION_PIPELINE_COMPATIBILITY,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
const fn mapping_mode_name(mode: MappingContractMode) -> &'static str {
    match mode {
        MappingContractMode::StrictAuthored => MODE_MAPPING_STRICT_AUTHORED,
        MappingContractMode::CompatibilityImport => MODE_MAPPING_COMPATIBILITY_IMPORT,
    }
}

fn mapping_source_context(
    mode: MappingContractMode,
    source_label: &str,
) -> seaglass_nickel_eval::NickelDiagnosticContext {
    diagnostic_context(DiagnosticContextInput {
        mode: mapping_mode_name(mode),
        type_name: mapping_mode_name(mode),
        source_label,
        field_context: FIELD_CONTEXT_MAPPING_DOCUMENT,
        remediation: mapping_remediation(mode),
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
const fn mapping_remediation(mode: MappingContractMode) -> &'static str {
    match mode {
        MappingContractMode::StrictAuthored => REMEDIATION_MAPPING_STRICT,
        MappingContractMode::CompatibilityImport => REMEDIATION_MAPPING_COMPATIBILITY,
    }
}

/// Evaluate a legacy/compatibility mapping import.
pub fn evaluate_mapping_str<T: DeserializeOwned>(source: &str) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_str(ContractSource {
        source,
        contract: crate::contracts::MAPPING,
        type_name: "MappingDocument",
    })
}

/// Evaluate a legacy/compatibility mapping file import.
pub fn evaluate_mapping_file<T: DeserializeOwned>(path: &std::path::Path) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_file(ContractFile {
        path,
        contract: crate::contracts::MAPPING,
        type_name: "MappingDocument",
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

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
pub fn evaluate_mapping_with_mode_str<T: DeserializeOwned>(
    request: MappingContractSource<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.source.trim().is_empty(),
        "source should not be empty"
    );
    let context = mapping_source_context(request.mode, SOURCE_LABEL_COMPATIBILITY_MAPPING);
    match request.mode {
        MappingContractMode::StrictAuthored => {
            evaluate_mapping_strict_str_with_label(LabeledSource {
                source: request.source,
                source_label: SOURCE_LABEL_AUTHORED_MAPPING,
            })
        }
        MappingContractMode::CompatibilityImport => evaluate_mapping_str(request.source)
            .map_err(|error| error.with_diagnostic_context(context)),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
pub fn evaluate_mapping_with_mode_file<T: DeserializeOwned>(
    request: MappingContractFile<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.path.as_os_str().is_empty(),
        "path should not be empty"
    );
    let source_label = request.path.display().to_string();
    let context = mapping_source_context(request.mode, &source_label);
    match request.mode {
        MappingContractMode::StrictAuthored => {
            evaluate_mapping_strict_file_with_label(request.path, &source_label)
        }
        MappingContractMode::CompatibilityImport => evaluate_mapping_file(request.path)
            .map_err(|error| error.with_diagnostic_context(context)),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
pub const fn mapping_contract_mode_diagnostic(mode: MappingContractMode) -> &'static str {
    match mode {
        MappingContractMode::StrictAuthored => {
            "strict authored mapping contract selected: MappingStrict"
        }
        MappingContractMode::CompatibilityImport => {
            "compatibility import mapping contract selected: MappingDocument"
        }
    }
}

fn evaluate_mapping_strict_str_with_label<T: DeserializeOwned>(
    input: LabeledSource<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let context = mapping_source_context(MappingContractMode::StrictAuthored, input.source_label);
    let value: serde_json::Value = evaluate_with_contract(ContractSource {
        source: input.source,
        contract: crate::contracts::MAPPING,
        type_name: "MappingStrict",
    })
    .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    validate_strict_mapping_value(&value)
        .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    deserialize_value(value)
}

fn evaluate_mapping_strict_file_with_label<T: DeserializeOwned>(
    path: &std::path::Path,
    source_label: &str,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let context = mapping_source_context(MappingContractMode::StrictAuthored, source_label);
    let value: serde_json::Value = evaluate_file_with_contract(ContractFile {
        path,
        contract: crate::contracts::MAPPING,
        type_name: "MappingStrict",
    })
    .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    validate_strict_mapping_value(&value)
        .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    deserialize_value(value)
}
