/// Evaluate a legacy/compatibility pipeline import.
///
/// Authored, generated, saved, exported, and example pipelines should use
/// `evaluate_pipeline_strict_str` or `evaluate_pipeline_with_mode_str` with
/// `PipelineContractMode::StrictAuthored` so malformed authored data fails
/// before runtime execution.
pub fn evaluate_pipeline_str<T: DeserializeOwned>(source: &str) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_str(ContractSource {
        source,
        contract: crate::contracts::PIPELINE,
        type_name: "Pipeline",
    })
}

/// Evaluate a legacy/compatibility pipeline file import.
///
/// Use `evaluate_pipeline_strict_file` or `evaluate_pipeline_with_mode_file`
/// for authored/example files that must pass `PipelineStrict`.
pub fn evaluate_pipeline_file<T: DeserializeOwned>(path: &std::path::Path) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_file(ContractFile {
        path,
        contract: crate::contracts::PIPELINE,
        type_name: "Pipeline",
    })
}

pub fn evaluate_pipeline_file_with_paths<T: DeserializeOwned>(
    path: &std::path::Path,
    import_paths: &[std::path::PathBuf],
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_file_with_paths(ContractFileWithPaths {
        path,
        contract: crate::contracts::PIPELINE,
        type_name: "Pipeline",
        import_paths,
    })
}

/// Evaluate authored pipeline source with `PipelineStrict` and strict semantic invariants.
pub fn evaluate_pipeline_strict_str<T: DeserializeOwned>(source: &str) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_pipeline_strict_str_with_label(LabeledSource {
        source,
        source_label: SOURCE_LABEL_AUTHORED_PIPELINE,
    })
}

/// Evaluate an authored pipeline file with `PipelineStrict` and strict semantic invariants.
pub fn evaluate_pipeline_strict_file<T: DeserializeOwned>(path: &std::path::Path) -> Result<T, seaglass_nickel_eval::NickelError> {
    let source_label = path.display().to_string();
    evaluate_pipeline_strict_file_with_label(path, &source_label)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn evaluate_pipeline_strict_str_with_label<T: DeserializeOwned>(
    input: LabeledSource<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let context = pipeline_source_context(
        PipelineContractMode::StrictAuthored,
        input.source_label,
    );
    #[cfg(feature = "registry-contracts")]
    let value: serde_json::Value = {
        let contract =
            dynamic_pipeline_contract().unwrap_or_else(|| crate::contracts::PIPELINE.to_string());
        evaluate_with_contract(ContractSource {
            source: input.source,
            contract: &contract,
            type_name: "PipelineStrict",
        })
        .map_err(|error| error.with_diagnostic_context(context.clone()))?
    };
    #[cfg(not(feature = "registry-contracts"))]
    let value: serde_json::Value = evaluate_with_contract(ContractSource {
        source: input.source,
        contract: crate::contracts::PIPELINE,
        type_name: "PipelineStrict",
    })
    .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    validate_strict_pipeline_value(&value)
        .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    #[cfg(feature = "registry-contracts")]
    validate_registry_pipeline_value(&value)
        .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    deserialize_value(value)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn evaluate_pipeline_strict_file_with_label<T: DeserializeOwned>(
    path: &std::path::Path,
    source_label: &str,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let context = pipeline_source_context(PipelineContractMode::StrictAuthored, source_label);
    #[cfg(feature = "registry-contracts")]
    let value: serde_json::Value = {
        let contract =
            dynamic_pipeline_contract().unwrap_or_else(|| crate::contracts::PIPELINE.to_string());
        evaluate_file_with_contract(ContractFile {
            path,
            contract: &contract,
            type_name: "PipelineStrict",
        })
        .map_err(|error| error.with_diagnostic_context(context.clone()))?
    };
    #[cfg(not(feature = "registry-contracts"))]
    let value: serde_json::Value = evaluate_file_with_contract(ContractFile {
        path,
        contract: crate::contracts::PIPELINE,
        type_name: "PipelineStrict",
    })
    .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    validate_strict_pipeline_value(&value)
        .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    #[cfg(feature = "registry-contracts")]
    validate_registry_pipeline_value(&value)
        .map_err(|error| error.with_diagnostic_context(context.clone()))?;
    deserialize_value(value)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
pub fn evaluate_pipeline_with_mode_str<T: DeserializeOwned>(
    request: PipelineContractSource<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.source.trim().is_empty(),
        "source should not be empty"
    );
    let context = pipeline_source_context(request.mode, SOURCE_LABEL_COMPATIBILITY_PIPELINE);
    match request.mode {
        PipelineContractMode::StrictAuthored => {
            evaluate_pipeline_strict_str_with_label(LabeledSource {
                source: request.source,
                source_label: SOURCE_LABEL_AUTHORED_PIPELINE,
            })
        }
        PipelineContractMode::CompatibilityImport => evaluate_pipeline_str(request.source)
            .map_err(|error| error.with_diagnostic_context(context)),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
pub fn evaluate_pipeline_with_mode_file<T: DeserializeOwned>(
    request: PipelineContractFile<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.path.as_os_str().is_empty(),
        "path should not be empty"
    );
    let source_label = request.path.display().to_string();
    let context = pipeline_source_context(request.mode, &source_label);
    match request.mode {
        PipelineContractMode::StrictAuthored => {
            evaluate_pipeline_strict_file_with_label(request.path, &source_label)
        }
        PipelineContractMode::CompatibilityImport => evaluate_pipeline_file(request.path)
            .map_err(|error| error.with_diagnostic_context(context)),
    }
}
