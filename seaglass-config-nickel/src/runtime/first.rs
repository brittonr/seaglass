const BUNDLED_STDLIB_PATH_COUNT: usize = 1;
const SOURCE_LABEL_INLINE: &str = "inline Nickel source";
const SOURCE_LABEL_AUTHORED_PIPELINE: &str = "authored pipeline source";
const SOURCE_LABEL_AUTHORED_MAPPING: &str = "authored mapping source";
const FIELD_CONTEXT_TYPED_CONTRACT: &str = "typed contract root";
const FIELD_CONTEXT_PIPELINE_GRAPH: &str = "pipeline graph";
const FIELD_CONTEXT_MAPPING_DOCUMENT: &str = "mapping document";
const MODE_GENERIC_CONTRACT: &str = "GenericContract";
const MODE_STRICT_AUTHORED: &str = "PipelineStrict";
const MODE_MAPPING_STRICT_AUTHORED: &str = "MappingStrict";
const REMEDIATION_TYPED_CONTRACT: &str =
    "Fix the Nickel source so it satisfies the named Seaglass contract.";
const REMEDIATION_PIPELINE_STRICT: &str =
    "Fix the authored pipeline so it satisfies PipelineStrict and graph semantic invariants.";
const REMEDIATION_MAPPING_STRICT: &str =
    "Fix the authored mapping so it satisfies MappingStrict and mapping semantic invariants.";

#[derive(Clone, Copy)]
pub struct ContractSource<'a> {
    pub source: &'a str,
    pub contract: &'a str,
    pub type_name: &'a str,
}

#[derive(Clone, Copy)]
pub struct ContractSourceWithPaths<'a> {
    pub source: &'a str,
    pub contract: &'a str,
    pub type_name: &'a str,
    pub import_paths: &'a [std::path::PathBuf],
}

/// Admitted Nickel source with a logical origin, never opened by evaluation.
#[derive(Clone, Copy)]
pub struct ContractSourceAtPath<'a> {
    pub source: &'a str,
    pub path: &'a std::path::Path,
    pub contract: &'a str,
    pub type_name: &'a str,
    pub import_paths: &'a [std::path::PathBuf],
}

#[derive(Clone, Copy)]
pub struct ContractFile<'a> {
    pub path: &'a std::path::Path,
    pub contract: &'a str,
    pub type_name: &'a str,
}

#[derive(Clone, Copy)]
pub struct ContractFileWithPaths<'a> {
    pub path: &'a std::path::Path,
    pub contract: &'a str,
    pub type_name: &'a str,
    pub import_paths: &'a [std::path::PathBuf],
}

#[derive(Clone, Copy)]
struct EmptyFieldMessage(&'static str);

const EMPTY_SOURCE_MESSAGE: EmptyFieldMessage = EmptyFieldMessage("source is empty");
const EMPTY_CONTRACT_MESSAGE: EmptyFieldMessage = EmptyFieldMessage("contract is empty");
const EMPTY_TYPE_NAME_MESSAGE: EmptyFieldMessage = EmptyFieldMessage("type name is empty");

#[derive(Clone, Copy)]
struct ContractHeader<'a> {
    contract: &'a str,
    type_name: &'a str,
}

fn validate_text_argument(
    value: &str,
    message: EmptyFieldMessage,
) -> Result<(), seaglass_nickel_eval::NickelError> {
    if value.trim_start().is_empty() {
        return Err(seaglass_nickel_eval::NickelError::InvalidRequest(
            message.0.to_owned(),
        ));
    }
    Ok(())
}

fn validate_contract_arguments(
    header: ContractHeader<'_>,
) -> Result<(), seaglass_nickel_eval::NickelError> {
    validate_text_argument(header.contract, EMPTY_CONTRACT_MESSAGE)?;
    validate_text_argument(header.type_name, EMPTY_TYPE_NAME_MESSAGE)
}

fn validate_file_path(path: &std::path::Path) -> Result<(), seaglass_nickel_eval::NickelError> {
    if path.as_os_str().is_empty() {
        return Err(seaglass_nickel_eval::NickelError::InvalidRequest(
            "path is empty".to_owned(),
        ));
    }
    Ok(())
}

pub fn evaluate_str<T: DeserializeOwned>(
    source: &str,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    validate_text_argument(source, EMPTY_SOURCE_MESSAGE)?;
    crate::validate_nickel_source_depth(source)?;
    let prepared = preprocess_source(source);
    seaglass_nickel_eval::evaluate_str_with_paths(&prepared, &stdlib_import_paths(&[])?)
        .map_err(|error| redact_sensitive_authored_error(error, "source"))
}

pub fn evaluate_with_contract<T: DeserializeOwned>(
    request: ContractSource<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_with_contract_and_paths(ContractSourceWithPaths {
        source: request.source,
        contract: request.contract,
        type_name: request.type_name,
        import_paths: &[],
    })
}

/// Evaluate inline Nickel against a named contract with additional import directories.
pub fn evaluate_with_contract_and_paths<T: DeserializeOwned>(
    request: ContractSourceWithPaths<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    validate_text_argument(request.source, EMPTY_SOURCE_MESSAGE)?;
    validate_contract_arguments(ContractHeader {
        contract: request.contract,
        type_name: request.type_name,
    })?;
    crate::validate_nickel_source_depth(request.source)?;
    let import_paths = stdlib_import_paths(request.import_paths)?;
    evaluate_contract_source(
        ContractSourceWithPaths {
            import_paths: &import_paths,
            ..request
        },
        None,
    )
}

/// Evaluate admitted source with sibling imports resolved relative to its logical origin.
/// The origin need not exist and is never opened or inspected.
pub fn evaluate_source_with_contract_at_path<T: DeserializeOwned>(
    request: ContractSourceAtPath<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    validate_file_path(request.path)?;
    validate_text_argument(request.source, EMPTY_SOURCE_MESSAGE)?;
    validate_contract_arguments(ContractHeader {
        contract: request.contract,
        type_name: request.type_name,
    })?;
    crate::validate_nickel_source_depth(request.source)?;
    let import_paths = stdlib_import_paths(request.import_paths)?;
    evaluate_contract_source(
        ContractSourceWithPaths {
            source: request.source,
            contract: request.contract,
            type_name: request.type_name,
            import_paths: &import_paths,
        },
        Some(request.path),
    )
}

// Import directories are already resolved so file shells retain validation/IO precedence.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn evaluate_contract_source<T: DeserializeOwned>(
    request: ContractSourceWithPaths<'_>,
    path: Option<&std::path::Path>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.contract.trim_start().is_empty(),
        "contract should be validated non-empty"
    );
    debug_assert!(
        !request.type_name.trim_start().is_empty(),
        "type name should be validated non-empty"
    );
    let prepared = preprocess_source(request.source);
    #[cfg(target_arch = "wasm32")]
    let prepared_contract_source = preprocess_source(request.contract);
    #[cfg(target_arch = "wasm32")]
    let prepared_contract = prepared_contract_source.as_ref();
    #[cfg(not(target_arch = "wasm32"))]
    let prepared_contract = request.contract;
    let source_label = path.map(|path| path.display().to_string());
    let context = diagnostic_context(DiagnosticContextInput {
        mode: MODE_GENERIC_CONTRACT,
        type_name: request.type_name,
        source_label: source_label.as_deref().unwrap_or(SOURCE_LABEL_INLINE),
        field_context: FIELD_CONTEXT_TYPED_CONTRACT,
        remediation: REMEDIATION_TYPED_CONTRACT,
    });
    let result = match path {
        Some(path) => seaglass_nickel_eval::evaluate_source_with_contract_at_path(
            seaglass_nickel_eval::ContractSourceAtPath {
                source: &prepared,
                path,
                contract: prepared_contract,
                type_name: request.type_name,
                import_paths: request.import_paths,
            },
        ),
        None => seaglass_nickel_eval::evaluate_with_contract_and_paths(
            seaglass_nickel_eval::ContractSourceWithPaths {
                source: &prepared,
                contract: prepared_contract,
                type_name: request.type_name,
                import_paths: request.import_paths,
            },
        ),
    };
    result.map_err(|error| {
        let error = redact_sensitive_authored_error(error, "contract");
        explain_extra_field(error, ContractText(prepared_contract)).with_diagnostic_context(context)
    })
}

pub fn evaluate_to_json_str(
    source: &str,
) -> Result<serde_json::Value, seaglass_nickel_eval::NickelError> {
    evaluate_str::<serde_json::Value>(source)
}

pub fn evaluate_file<T: DeserializeOwned>(
    path: &std::path::Path,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    validate_file_path(path)?;
    let source = std::fs::read_to_string(path)?;
    crate::validate_nickel_source_depth(&source)?;
    let prepared = preprocess_source(&source);
    seaglass_nickel_eval::evaluate_source_at_path(&prepared, path, &stdlib_import_paths(&[])?)
        .map_err(|error| redact_sensitive_authored_error(error, "source"))
}

pub fn evaluate_file_with_contract<T: DeserializeOwned>(
    request: ContractFile<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_file_with_contract_and_paths(ContractFileWithPaths {
        path: request.path,
        contract: request.contract,
        type_name: request.type_name,
        import_paths: &[],
    })
}

pub fn evaluate_file_with_contract_and_paths<T: DeserializeOwned>(
    request: ContractFileWithPaths<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    validate_file_path(request.path)?;
    validate_contract_arguments(ContractHeader {
        contract: request.contract,
        type_name: request.type_name,
    })?;
    let import_paths = stdlib_import_paths(request.import_paths)?;
    let source = std::fs::read_to_string(request.path)?;
    crate::validate_nickel_source_depth(&source)?;
    evaluate_contract_source(
        ContractSourceWithPaths {
            source: &source,
            contract: request.contract,
            type_name: request.type_name,
            import_paths: &import_paths,
        },
        Some(request.path),
    )
}

pub fn evaluate_to_json(
    path: &std::path::Path,
) -> Result<serde_json::Value, seaglass_nickel_eval::NickelError> {
    evaluate_file::<serde_json::Value>(path)
}
