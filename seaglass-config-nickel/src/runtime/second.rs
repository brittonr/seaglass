/// Evaluate authored pipeline source with `PipelineStrict` and strict semantic invariants.
pub fn evaluate_pipeline_strict_str<T: DeserializeOwned>(source: &str) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_pipeline_strict_str_with_paths(source, &[])
}

/// Evaluate authored pipeline source with additional Nickel import directories.
/// Contract, graph, registry, and typed projection checks are identical to the
/// ordinary source evaluator.
pub fn evaluate_pipeline_strict_str_with_paths<T: DeserializeOwned>(
    source: &str,
    import_paths: &[std::path::PathBuf],
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_pipeline_strict_str_with_label(
        LabeledSource {
            source,
            source_label: SOURCE_LABEL_AUTHORED_PIPELINE,
        },
        import_paths,
    )
}

/// Evaluate admitted pipeline source using its logical origin for sibling imports.
/// The origin path is never opened and need not exist.
pub fn evaluate_pipeline_strict_source_at_path<T: DeserializeOwned>(
    source: &str,
    path: &std::path::Path,
    import_paths: &[std::path::PathBuf],
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let source_label = path.display().to_string();
    evaluate_pipeline_strict_with_label(&source_label, |contract| {
        evaluate_source_with_contract_at_path(ContractSourceAtPath {
            source,
            path,
            contract,
            type_name: "PipelineStrict",
            import_paths,
        })
    })
}

/// Evaluate an authored pipeline file with `PipelineStrict` and strict semantic invariants.
pub fn evaluate_pipeline_strict_file<T: DeserializeOwned>(
    path: &std::path::Path,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_pipeline_strict_file_with_paths(path, &[])
}

/// Evaluate an authored pipeline file with additional Nickel import directories.
/// Contract, graph, registry, and typed projection checks are identical to the
/// source and ordinary file evaluators.
pub fn evaluate_pipeline_strict_file_with_paths<T: DeserializeOwned>(
    path: &std::path::Path,
    import_paths: &[std::path::PathBuf],
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let source_label = path.display().to_string();
    evaluate_pipeline_strict_file_with_label(path, import_paths, &source_label)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn evaluate_pipeline_strict_str_with_label<T: DeserializeOwned>(
    input: LabeledSource<'_>,
    import_paths: &[std::path::PathBuf],
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_pipeline_strict_with_label(input.source_label, |contract| {
        evaluate_with_contract_and_paths(ContractSourceWithPaths {
            source: input.source,
            contract,
            type_name: "PipelineStrict",
            import_paths,
        })
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn evaluate_pipeline_strict_file_with_label<T: DeserializeOwned>(
    path: &std::path::Path,
    import_paths: &[std::path::PathBuf],
    source_label: &str,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_pipeline_strict_with_label(source_label, |contract| {
        evaluate_file_with_contract_and_paths(ContractFileWithPaths {
            path,
            contract,
            type_name: "PipelineStrict",
            import_paths,
        })
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn evaluate_pipeline_strict_with_label<T: DeserializeOwned>(
    source_label: &str,
    evaluate: impl FnOnce(&str) -> Result<serde_json::Value, seaglass_nickel_eval::NickelError>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    let context = pipeline_source_context(source_label);
    #[cfg(feature = "registry-contracts")]
    let contract =
        dynamic_pipeline_contract().unwrap_or_else(|| crate::contracts::PIPELINE.to_string());
    #[cfg(not(feature = "registry-contracts"))]
    let contract = crate::contracts::PIPELINE;
    #[cfg(feature = "registry-contracts")]
    let contract = contract.as_str();
    let value = evaluate(contract)
        .map_err(|error| redact_sensitive_pipeline_error(error).with_diagnostic_context(context.clone()))?;
    validate_strict_pipeline_value(&value)
        .map_err(|error| redact_sensitive_pipeline_error(error).with_diagnostic_context(context.clone()))?;
    #[cfg(feature = "registry-contracts")]
    validate_registry_pipeline_value(&value)
        .map_err(|error| redact_sensitive_pipeline_error(error).with_diagnostic_context(context.clone()))?;
    deserialize_value(value, "pipeline")
}

