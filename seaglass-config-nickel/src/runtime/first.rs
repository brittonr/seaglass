const BUNDLED_STDLIB_PATH_COUNT: usize = 1;
const SOURCE_LABEL_INLINE: &str = "inline Nickel source";
const SOURCE_LABEL_AUTHORED_PIPELINE: &str = "authored pipeline source";
const SOURCE_LABEL_COMPATIBILITY_PIPELINE: &str = "compatibility pipeline source";
const SOURCE_LABEL_AUTHORED_MAPPING: &str = "authored mapping source";
const SOURCE_LABEL_COMPATIBILITY_MAPPING: &str = "compatibility mapping source";
const FIELD_CONTEXT_TYPED_CONTRACT: &str = "typed contract root";
const FIELD_CONTEXT_PIPELINE_GRAPH: &str = "pipeline graph";
const FIELD_CONTEXT_MAPPING_DOCUMENT: &str = "mapping document";
const MODE_GENERIC_CONTRACT: &str = "GenericContract";
const MODE_STRICT_AUTHORED: &str = "PipelineStrict";
const MODE_COMPATIBILITY_IMPORT: &str = "PipelineCompatibilityImport";
const MODE_MAPPING_STRICT_AUTHORED: &str = "MappingStrict";
const MODE_MAPPING_COMPATIBILITY_IMPORT: &str = "MappingCompatibilityImport";
const REMEDIATION_TYPED_CONTRACT: &str =
    "Fix the Nickel source so it satisfies the named Seaglass contract.";
const REMEDIATION_PIPELINE_STRICT: &str =
    "Fix the authored pipeline so it satisfies PipelineStrict and graph semantic invariants.";
const REMEDIATION_PIPELINE_COMPATIBILITY: &str =
    "Fix the imported pipeline so it satisfies the compatibility Pipeline contract.";
const REMEDIATION_MAPPING_STRICT: &str =
    "Fix the authored mapping so it satisfies MappingStrict and mapping semantic invariants.";
const REMEDIATION_MAPPING_COMPATIBILITY: &str =
    "Fix the imported mapping so it satisfies the compatibility MappingDocument contract.";

#[derive(Clone, Copy)]
pub struct ContractSource<'a> {
    pub source: &'a str,
    pub contract: &'a str,
    pub type_name: &'a str,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineContractMode {
    StrictAuthored,
    CompatibilityImport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingContractMode {
    StrictAuthored,
    CompatibilityImport,
}

#[derive(Clone, Copy)]
pub struct PipelineContractSource<'a> {
    pub source: &'a str,
    pub mode: PipelineContractMode,
}

#[derive(Clone, Copy)]
pub struct PipelineContractFile<'a> {
    pub path: &'a std::path::Path,
    pub mode: PipelineContractMode,
}

#[derive(Clone, Copy)]
pub struct MappingContractSource<'a> {
    pub source: &'a str,
    pub mode: MappingContractMode,
}

#[derive(Clone, Copy)]
pub struct MappingContractFile<'a> {
    pub path: &'a std::path::Path,
    pub mode: MappingContractMode,
}

#[cfg(not(target_arch = "wasm32"))]
fn stdlib_import_paths(
    extra: &[std::path::PathBuf],
) -> Result<Vec<std::path::PathBuf>, seaglass_nickel_eval::NickelError> {
    let path_count = extra.len().saturating_add(BUNDLED_STDLIB_PATH_COUNT);
    let mut paths = Vec::with_capacity(path_count);
    let stdlib_dir = crate::stdlib_resolver::try_stdlib_dir().map_err(|error| {
        seaglass_nickel_eval::NickelError::StdlibResolution {
            import_name: "bundled stdlib".to_string(),
            message: error.to_string(),
        }
    })?;
    paths.push(stdlib_dir);
    paths.extend(extra.iter().cloned());
    Ok(paths)
}

#[cfg(target_arch = "wasm32")]
fn stdlib_import_paths(
    extra: &[std::path::PathBuf],
) -> Result<Vec<std::path::PathBuf>, seaglass_nickel_eval::NickelError> {
    Ok(extra.to_vec())
}

#[cfg(target_arch = "wasm32")]
fn preprocess_source(source: &str) -> String {
    crate::stdlib_resolver::preprocess_stdlib_imports(source)
}

#[cfg(not(target_arch = "wasm32"))]
fn preprocess_source(source: &str) -> String {
    source.to_string()
}

pub fn evaluate_str<T: DeserializeOwned>(
    source: &str,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(!source.trim().is_empty(), "source should not be empty");
    crate::validate_nickel_source_depth(source)?;
    let prepared = preprocess_source(source);
    seaglass_nickel_eval::evaluate_str_with_paths(&prepared, &stdlib_import_paths(&[])?)
}

pub fn evaluate_with_contract<T: DeserializeOwned>(
    request: ContractSource<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.source.trim().is_empty(),
        "source should not be empty"
    );
    debug_assert!(
        !request.contract.trim().is_empty(),
        "contract should not be empty"
    );
    debug_assert!(
        !request.type_name.trim().is_empty(),
        "type name should not be empty"
    );
    crate::validate_nickel_source_depth(request.source)?;
    let prepared = preprocess_source(request.source);
    let import_paths = stdlib_import_paths(&[])?;
    let context = diagnostic_context(DiagnosticContextInput {
        mode: MODE_GENERIC_CONTRACT,
        type_name: request.type_name,
        source_label: SOURCE_LABEL_INLINE,
        field_context: FIELD_CONTEXT_TYPED_CONTRACT,
        remediation: REMEDIATION_TYPED_CONTRACT,
    });
    seaglass_nickel_eval::evaluate_with_contract_and_paths(
        seaglass_nickel_eval::ContractSourceWithPaths {
            source: &prepared,
            contract: request.contract,
            type_name: request.type_name,
            import_paths: &import_paths,
        },
    )
    .map_err(|error| error.with_diagnostic_context(context))
}

pub fn evaluate_to_json_str(
    source: &str,
) -> Result<serde_json::Value, seaglass_nickel_eval::NickelError> {
    evaluate_str::<serde_json::Value>(source)
}

pub fn evaluate_file<T: DeserializeOwned>(
    path: &std::path::Path,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(!path.as_os_str().is_empty(), "path should not be empty");
    let source = std::fs::read_to_string(path)?;
    crate::validate_nickel_source_depth(&source)?;
    seaglass_nickel_eval::evaluate_file_with_paths(path, &stdlib_import_paths(&[])?)
}

pub fn evaluate_file_with_contract<T: DeserializeOwned>(
    request: ContractFile<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.path.as_os_str().is_empty(),
        "path should not be empty"
    );
    debug_assert!(
        !request.contract.trim().is_empty(),
        "contract should not be empty"
    );
    debug_assert!(
        !request.type_name.trim().is_empty(),
        "type name should not be empty"
    );
    let import_paths = stdlib_import_paths(&[])?;
    let source_label = request.path.display().to_string();
    let source = std::fs::read_to_string(request.path)?;
    crate::validate_nickel_source_depth(&source)?;
    let context = diagnostic_context(DiagnosticContextInput {
        mode: MODE_GENERIC_CONTRACT,
        type_name: request.type_name,
        source_label: &source_label,
        field_context: FIELD_CONTEXT_TYPED_CONTRACT,
        remediation: REMEDIATION_TYPED_CONTRACT,
    });
    seaglass_nickel_eval::evaluate_file_with_contract_and_paths(
        seaglass_nickel_eval::ContractFileWithPaths {
            path: request.path,
            contract: request.contract,
            type_name: request.type_name,
            import_paths: &import_paths,
        },
    )
    .map_err(|error| error.with_diagnostic_context(context))
}

pub fn evaluate_file_with_contract_and_paths<T: DeserializeOwned>(
    request: ContractFileWithPaths<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.path.as_os_str().is_empty(),
        "path should not be empty"
    );
    debug_assert!(
        !request.contract.trim().is_empty(),
        "contract should not be empty"
    );
    debug_assert!(
        !request.type_name.trim().is_empty(),
        "type name should not be empty"
    );
    let import_paths = stdlib_import_paths(request.import_paths)?;
    let source_label = request.path.display().to_string();
    let source = std::fs::read_to_string(request.path)?;
    crate::validate_nickel_source_depth(&source)?;
    let context = diagnostic_context(DiagnosticContextInput {
        mode: MODE_GENERIC_CONTRACT,
        type_name: request.type_name,
        source_label: &source_label,
        field_context: FIELD_CONTEXT_TYPED_CONTRACT,
        remediation: REMEDIATION_TYPED_CONTRACT,
    });
    seaglass_nickel_eval::evaluate_file_with_contract_and_paths(
        seaglass_nickel_eval::ContractFileWithPaths {
            path: request.path,
            contract: request.contract,
            type_name: request.type_name,
            import_paths: &import_paths,
        },
    )
    .map_err(|error| error.with_diagnostic_context(context))
}

pub fn evaluate_to_json(
    path: &std::path::Path,
) -> Result<serde_json::Value, seaglass_nickel_eval::NickelError> {
    evaluate_file::<serde_json::Value>(path)
}
