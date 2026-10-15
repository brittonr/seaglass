//! Nickel evaluation wrapper.
//!
//! Functional core: evaluation is a pure transform from source string → Result.
//! The only I/O is file reading, pushed to the public API boundary.

use crate::errors::NickelError;
use nickel_lang::{Context, ErrorFormat};
use serde::de::DeserializeOwned;
use std::ffi::OsString;
use std::path::Path;

// ---------------------------------------------------------------------------
// Shared evaluation core
// ---------------------------------------------------------------------------

/// Options for a single Nickel evaluation.
///
/// Collects source name, import paths, and the source text into one struct
/// so the actual eval logic lives in exactly one place.
struct EvalOptions {
    /// Display name for error messages (e.g., file path).
    source_name: Option<String>,
    /// Directories to search for `import` statements.
    import_paths: Vec<OsString>,
}

impl EvalOptions {
    fn new() -> Self {
        Self {
            source_name: None,
            import_paths: Vec::new(),
        }
    }

    fn with_source_name(mut self, name: String) -> Self {
        self.source_name = Some(name);
        self
    }

    /// Build import paths from a file path: parent dir first, then stdlib.
    fn with_file_paths(mut self, path: &Path) -> Self {
        if let Some(parent) = path.parent() {
            self.import_paths.push(parent.as_os_str().to_owned());
        }
        self
    }

    /// Append additional user-provided import paths.
    fn with_extra_paths(mut self, paths: &[std::path::PathBuf]) -> Self {
        for p in paths {
            self.import_paths.push(p.as_os_str().to_owned());
        }
        self
    }
}

/// The single evaluation path. All public functions funnel through here.
///
/// 1. Preprocess imports (WASM inlining or native stdlib path)
/// 2. Build Nickel Context with source name + import paths
/// 3. Evaluate deeply
/// 4. Convert to serde_json::Value
/// 5. Coerce integer-valued floats
/// 6. Deserialize into target type
fn eval_core<T: DeserializeOwned>(source: &str, opts: EvalOptions) -> Result<T, NickelError> {
    // WASM: inline stdlib imports since there's no filesystem.
    #[cfg(target_arch = "wasm32")]
    let source = &crate::stdlib_resolver::preprocess_stdlib_imports(source);

    let mut context = Context::new();

    if let Some(name) = &opts.source_name {
        context = context.with_source_name(name.clone());
    }

    // On native, add the stdlib directory so `import "transforms.ncl"` resolves.
    #[cfg(not(target_arch = "wasm32"))]
    let all_paths = {
        let mut paths = opts.import_paths;
        let stdlib_dir = crate::stdlib_resolver::try_stdlib_dir().map_err(|error| {
            NickelError::StdlibResolution {
                import_name: "bundled stdlib".to_string(),
                message: error.to_string(),
            }
        })?;
        paths.push(stdlib_dir.as_os_str().to_owned());
        paths
    };
    #[cfg(target_arch = "wasm32")]
    let all_paths = opts.import_paths;

    if !all_paths.is_empty() {
        context = context.with_added_import_paths(all_paths);
    }

    let expr = context
        .eval_deep_for_export(source)
        .map_err(|e| nickel_error_to_ours(&context, e))?;

    let json_value = expr
        .to_serde::<serde_json::Value>()
        .map_err(|e| NickelError::Deserialization(e.to_string()))?;

    serde_json::from_value(coerce_floats_to_ints(json_value))
        .map_err(|e| NickelError::Deserialization(e.to_string()))
}

// ---------------------------------------------------------------------------
// Public API — string-based evaluation
// ---------------------------------------------------------------------------

/// Evaluate a Nickel source string and deserialize into any serde-compatible type.
///
/// On native: adds the bundled stdlib directory to import paths so
/// `import "transforms.ncl"` works without `--lib-path`.
/// On WASM: preprocesses import statements to inline stdlib content.
pub fn evaluate_str<T: DeserializeOwned>(source: &str) -> Result<T, NickelError> {
    debug_assert!(!source.trim().is_empty(), "source should not be empty");
    debug_assert!(
        source.len() <= 1_000_000,
        "source should not be excessively long"
    );

    eval_core(source, EvalOptions::new())
}

/// Evaluate a Nickel source string with contract enforcement.
///
/// Wraps the user source with the given contract before evaluation:
///   `let __sg_c__ = {contract} in ({source}) | __sg_c__.{type_name}`
///
/// Contract violations produce `NickelError::ContractViolation` with
/// Nickel's blame error messages pointing at the offending field.
pub fn evaluate_with_contract<T: DeserializeOwned>(
    source: &str,
    contract: &str,
    type_name: &str,
) -> Result<T, NickelError> {
    debug_assert!(!source.trim().is_empty(), "source should not be empty");
    debug_assert!(!contract.trim().is_empty(), "contract should not be empty");

    // Preprocess before wrapping — the import statements are in the user
    // source, not in the contract wrapper.
    #[cfg(target_arch = "wasm32")]
    let source = &crate::stdlib_resolver::preprocess_stdlib_imports(source);

    let wrapped = wrap_with_contract(source, contract, type_name);

    // On WASM, source is already preprocessed — eval_core will preprocess
    // again but find no remaining stdlib imports (idempotent).
    eval_core(&wrapped, EvalOptions::new())
}

/// Evaluate a Nickel source string to a `serde_json::Value`.
pub fn evaluate_to_json_str(source: &str) -> Result<serde_json::Value, NickelError> {
    debug_assert!(!source.trim().is_empty(), "source should not be empty");
    debug_assert!(
        source.len() <= 1_000_000,
        "source should not be excessively long"
    );

    evaluate_str::<serde_json::Value>(source)
}

// ---------------------------------------------------------------------------
// Public API — file-based evaluation
// ---------------------------------------------------------------------------

/// Evaluate a Nickel file and deserialize into any serde-compatible type.
///
/// Import path resolution order:
/// 1. File's parent directory (so sibling files resolve)
/// 2. Bundled stdlib directory (so `import "transforms.ncl"` works)
pub fn evaluate_file<T: DeserializeOwned>(path: &Path) -> Result<T, NickelError> {
    debug_assert!(!path.as_os_str().is_empty(), "path should not be empty");

    let source = std::fs::read_to_string(path)?;
    let opts = EvalOptions::new()
        .with_source_name(path.display().to_string())
        .with_file_paths(path);

    eval_core(&source, opts)
}

/// Evaluate a Nickel file with contract enforcement.
pub fn evaluate_file_with_contract<T: DeserializeOwned>(
    path: &Path,
    contract: &str,
    type_name: &str,
) -> Result<T, NickelError> {
    let source = std::fs::read_to_string(path)?;
    let wrapped = wrap_with_contract(&source, contract, type_name);

    let opts = EvalOptions::new()
        .with_source_name(path.display().to_string())
        .with_file_paths(path);

    eval_core(&wrapped, opts)
}

/// Evaluate a Nickel file with contract enforcement and additional import paths.
///
/// Import path resolution order:
/// 1. File's parent directory
/// 2. Bundled stdlib directory
/// 3. User-provided import paths (--lib-path, SEAGLASS_LIB_PATH)
pub fn evaluate_file_with_contract_and_paths<T: DeserializeOwned>(
    path: &Path,
    contract: &str,
    type_name: &str,
    import_paths: &[std::path::PathBuf],
) -> Result<T, NickelError> {
    let source = std::fs::read_to_string(path)?;
    let wrapped = wrap_with_contract(&source, contract, type_name);

    let opts = EvalOptions::new()
        .with_source_name(path.display().to_string())
        .with_file_paths(path)
        .with_extra_paths(import_paths);

    eval_core(&wrapped, opts)
}

/// Evaluate a Nickel file to a `serde_json::Value`.
pub fn evaluate_to_json(path: &Path) -> Result<serde_json::Value, NickelError> {
    debug_assert!(!path.as_os_str().is_empty(), "path should not be empty");

    evaluate_file::<serde_json::Value>(path)
}

// ---------------------------------------------------------------------------
// Public API — typed evaluators (Pipeline, Mapping, KeyBindings, Theme)
// ---------------------------------------------------------------------------

/// Evaluate a Nickel source string as a Pipeline with contract enforcement.
///
/// When the `registry-contracts` feature is enabled and transformation metadata
/// is provided via [`set_transformation_metadata`], uses a dynamic pipeline
/// contract that validates each transformation's params against its typed
/// contract. Otherwise falls back to the static contract (open params record).
pub fn evaluate_pipeline_str<T: DeserializeOwned>(source: &str) -> Result<T, NickelError> {
    evaluate_typed_str(source, crate::contracts::PIPELINE, "Pipeline")
}

/// Evaluate a Nickel file as a Pipeline with contract enforcement.
pub fn evaluate_pipeline_file<T: DeserializeOwned>(path: &Path) -> Result<T, NickelError> {
    evaluate_typed_file(path, crate::contracts::PIPELINE, "Pipeline")
}

/// Evaluate a Nickel file as a Pipeline with additional import paths.
///
/// This is the entrypoint for CLI `--lib-path` support.
pub fn evaluate_pipeline_file_with_paths<T: DeserializeOwned>(
    path: &Path,
    import_paths: &[std::path::PathBuf],
) -> Result<T, NickelError> {
    evaluate_typed_file_with_paths(path, crate::contracts::PIPELINE, "Pipeline", import_paths)
}

/// Evaluate a Nickel source string as a MappingDocument with contract enforcement.
pub fn evaluate_mapping_str<T: DeserializeOwned>(source: &str) -> Result<T, NickelError> {
    evaluate_typed_str(source, crate::contracts::MAPPING, "MappingDocument")
}

/// Evaluate a Nickel file as a MappingDocument with contract enforcement.
pub fn evaluate_mapping_file<T: DeserializeOwned>(path: &Path) -> Result<T, NickelError> {
    evaluate_typed_file(path, crate::contracts::MAPPING, "MappingDocument")
}

/// Evaluate a Nickel source string as KeyBindings with contract enforcement.
pub fn evaluate_keybindings_str<T: DeserializeOwned>(source: &str) -> Result<T, NickelError> {
    evaluate_typed_str(source, crate::contracts::KEYBINDINGS, "KeyBindings")
}

/// Evaluate a Nickel file as KeyBindings with contract enforcement.
pub fn evaluate_keybindings_file<T: DeserializeOwned>(path: &Path) -> Result<T, NickelError> {
    evaluate_typed_file(path, crate::contracts::KEYBINDINGS, "KeyBindings")
}

/// Evaluate a Nickel source string as ThemeConfig with contract enforcement.
pub fn evaluate_theme_str<T: DeserializeOwned>(source: &str) -> Result<T, NickelError> {
    evaluate_typed_str(source, crate::contracts::THEME, "ThemeConfig")
}

/// Evaluate a Nickel file as ThemeConfig with contract enforcement.
pub fn evaluate_theme_file<T: DeserializeOwned>(path: &Path) -> Result<T, NickelError> {
    evaluate_typed_file(path, crate::contracts::THEME, "ThemeConfig")
}

// ---------------------------------------------------------------------------
// Typed evaluation helpers (contract + dynamic dispatch in one place)
// ---------------------------------------------------------------------------

/// Evaluate source string with contract, checking dynamic contracts first for Pipeline.
fn evaluate_typed_str<T: DeserializeOwned>(
    source: &str,
    static_contract: &str,
    type_name: &str,
) -> Result<T, NickelError> {
    #[cfg(feature = "registry-contracts")]
    if type_name == "Pipeline" {
        if let Some(contract) = dynamic_pipeline_contract() {
            return evaluate_with_contract(source, &contract, type_name);
        }
    }
    evaluate_with_contract(source, static_contract, type_name)
}

/// Evaluate file with contract, checking dynamic contracts first for Pipeline.
fn evaluate_typed_file<T: DeserializeOwned>(
    path: &Path,
    static_contract: &str,
    type_name: &str,
) -> Result<T, NickelError> {
    #[cfg(feature = "registry-contracts")]
    if type_name == "Pipeline" {
        if let Some(contract) = dynamic_pipeline_contract() {
            return evaluate_file_with_contract(path, &contract, type_name);
        }
    }
    evaluate_file_with_contract(path, static_contract, type_name)
}

/// Evaluate file with contract + extra import paths, checking dynamic contracts first.
fn evaluate_typed_file_with_paths<T: DeserializeOwned>(
    path: &Path,
    static_contract: &str,
    type_name: &str,
    import_paths: &[std::path::PathBuf],
) -> Result<T, NickelError> {
    #[cfg(feature = "registry-contracts")]
    if type_name == "Pipeline" {
        if let Some(contract) = dynamic_pipeline_contract() {
            return evaluate_file_with_contract_and_paths(path, &contract, type_name, import_paths);
        }
    }
    evaluate_file_with_contract_and_paths(path, static_contract, type_name, import_paths)
}

// ---------------------------------------------------------------------------
// Dynamic contract support (registry-contracts feature)
// ---------------------------------------------------------------------------

/// Set transformation metadata for dynamic per-transformation contract validation.
///
/// Call this after the transformation registry is initialized. Once set,
/// all subsequent `evaluate_pipeline_*` calls will use a dynamic pipeline
/// contract that validates each transformation's `params` against its
/// typed contract instead of accepting any record.
///
/// Thread-safe: uses a global `OnceLock`.
#[cfg(feature = "registry-contracts")]
pub fn set_transformation_metadata(metadata: Vec<seaglass_registry_model::TransformationMetadata>) {
    if let Err(_returned_metadata) = TRANSFORMATION_METADATA.set(metadata) {
        eprintln!(
            "ignoring transformation metadata update because metadata was already initialized"
        );
    }
}

#[cfg(feature = "registry-contracts")]
static TRANSFORMATION_METADATA: std::sync::OnceLock<
    Vec<seaglass_registry_model::TransformationMetadata>,
> = std::sync::OnceLock::new();

#[cfg(feature = "registry-contracts")]
fn dynamic_pipeline_contract() -> Option<String> {
    let metadata = TRANSFORMATION_METADATA.get()?;
    Some(crate::contract_gen::build_dynamic_pipeline_contract(
        crate::contracts::PIPELINE,
        metadata,
    ))
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Wrap user source with a contract application.
///
/// Produces:
///   `let __sg_c__ = {contract} in ({source}) | __sg_c__.{type_name}`
fn wrap_with_contract(source: &str, contract: &str, type_name: &str) -> String {
    debug_assert!(!source.trim().is_empty(), "source should not be empty");
    debug_assert!(
        !type_name.trim().is_empty(),
        "type_name should not be empty"
    );

    format!("let __sg_c__ = {contract} in\n({source}) | __sg_c__.{type_name}")
}

/// Coerce integer-valued f64 numbers to JSON integers.
///
/// Nickel represents all numbers as f64 internally. When serialized to JSON,
/// `0` becomes `0.0` which fails deserialization into u32/i32 fields.
/// This walks the JSON tree and converts any f64 that is a whole number
/// into a JSON integer.
fn coerce_floats_to_ints(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
                    return serde_json::Value::Number(serde_json::Number::from(f as i64));
                }
            }
            serde_json::Value::Number(n)
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.into_iter().map(coerce_floats_to_ints).collect())
        }
        serde_json::Value::Object(obj) => serde_json::Value::Object(
            obj.into_iter()
                .map(|(k, v)| (k, coerce_floats_to_ints(v)))
                .collect(),
        ),
        other => other,
    }
}

/// Convert a `nickel_lang::Error` into our `NickelError`.
///
/// The nickel_lang Error is `!Send` and `!Sync`, so we extract the message
/// eagerly before dropping it.
fn nickel_error_to_ours(_ctx: &Context, err: nickel_lang::Error) -> NickelError {
    let mut buf = Vec::new();
    let message = match err.format(&mut buf, ErrorFormat::Text) {
        Ok(()) => String::from_utf8_lossy(&buf).to_string(),
        Err(_) => format!("{err:?}"),
    };

    if message.contains("blame error") || message.contains("contract broken") {
        NickelError::ContractViolation {
            message: message.clone(),
            contract: String::new(),
            location: None,
        }
    } else {
        NickelError::Evaluation {
            message,
            location: None,
        }
    }
}
