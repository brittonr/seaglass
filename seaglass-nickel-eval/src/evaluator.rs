//! Nickel evaluation through Radicle's source, contract, import, and diagnostic setup.
//! Export a JSON string inside Nickel before Radicle's generic `Value` deserializer
//! can round exact integers to `f64`.

pub use radicle_nickel_eval::{
    ContractFile, ContractFileWithPaths, ContractSource, ContractSourceAtPath, ContractSourceWithPaths,
};
use serde::de::DeserializeOwned;

pub(crate) const EXPORT_TYPE: &str = "__SeaglassExactJson";
const EXPORT_CONTRACT: &str =
    "{ __SeaglassExactJson = fun _label value => std.serialize 'Json value }";
// Match the default serde_json parser's nesting bound before typed projection.
const MAX_JSON_NESTING_DEPTH: usize = 128;

enum JsonChildren<'a> {
    Array(std::slice::IterMut<'a, serde_json::Value>),
    Object(serde_json::map::ValuesMut<'a>),
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "serde_json::Number inspection and replacement use non-const APIs."
    )
)]
fn coerce_number(number: &mut serde_json::Number) {
    if number.is_i64() || number.is_u64() {
        return;
    }
    let Some(float) = number.as_f64() else {
        return;
    };
    if float.fract() == 0.0 && float >= i64::MIN as f64 && float < i64::MAX as f64 {
        *number = serde_json::Number::from(float as i64);
    }
}

fn coerce_floats_to_ints(value: &mut serde_json::Value, visit_budget: usize) -> bool {
    debug_assert!(
        visit_budget > 0,
        "A parsed JSON value occupies at least one byte"
    );
    let mut parents: [Option<JsonChildren<'_>>; MAX_JSON_NESTING_DEPTH] =
        [const { None }; MAX_JSON_NESTING_DEPTH];
    let mut depth = 0_usize;
    let mut pending = Some(value);
    // Every value consumes at least one serialized byte, so this bounds all visits.
    for _ in 0..visit_budget {
        let Some(value) = pending.take() else {
            return true;
        };
        let children = match value {
            serde_json::Value::Number(number) => {
                coerce_number(number);
                None
            }
            serde_json::Value::Array(items) => Some(JsonChildren::Array(items.iter_mut())),
            serde_json::Value::Object(fields) => Some(JsonChildren::Object(fields.values_mut())),
            _ => None,
        };
        if let Some(children) = children {
            let Some(parent) = parents.get_mut(depth) else {
                return false;
            };
            *parent = Some(children);
            depth = depth.saturating_add(1);
        }
        debug_assert!(depth <= parents.len());
        // Popping parents lowers depth; retain this walk's initial probe bound.
        let ancestor_bound = depth;
        for _ in 0..=ancestor_bound {
            let Some(index) = depth.checked_sub(1) else {
                return true;
            };
            let Some(parent) = parents[index].as_mut() else {
                return false;
            };
            let child = match parent {
                JsonChildren::Array(items) => items.next(),
                JsonChildren::Object(fields) => fields.next(),
            };
            if let Some(child) = child {
                pending = Some(child);
                break;
            }
            parents[index] = None;
            depth = index;
        }
        debug_assert!(
            pending.is_some(),
            "Continuing traversal requires a child value"
        );
    }
    false
}

fn decode_export<T: DeserializeOwned>(
    serialized: String,
) -> Result<T, radicle_nickel_eval::NickelError> {
    // Serde type errors can quote arbitrary evaluated values, including credentials.
    let invalid_projection = || {
        radicle_nickel_eval::NickelError::Deserialization(
            "invalid typed Nickel projection".to_string(),
        )
    };
    let mut value: serde_json::Value =
        serde_json::from_str(&serialized).map_err(|_| invalid_projection())?;
    if !coerce_floats_to_ints(&mut value, serialized.len()) {
        return Err(invalid_projection());
    }
    serde_json::from_value(value).map_err(|_| invalid_projection())
}

pub fn evaluate_str<T: DeserializeOwned>(
    source: &str,
) -> Result<T, radicle_nickel_eval::NickelError> {
    evaluate_str_with_paths(source, &[])
}

pub fn evaluate_str_with_paths<T: DeserializeOwned>(
    source: &str,
    import_paths: &[std::path::PathBuf],
) -> Result<T, radicle_nickel_eval::NickelError> {
    let serialized: String =
        radicle_nickel_eval::evaluate_with_contract_and_paths(ContractSourceWithPaths {
            source,
            contract: EXPORT_CONTRACT,
            type_name: EXPORT_TYPE,
            import_paths,
        })?;
    decode_export(serialized)
}

/// Evaluate admitted source using a logical origin for diagnostics and relative imports.
/// The origin path is never opened.
pub fn evaluate_source_at_path<T: DeserializeOwned>(
    source: &str,
    path: &std::path::Path,
    import_paths: &[std::path::PathBuf],
) -> Result<T, radicle_nickel_eval::NickelError> {
    let serialized: String =
        radicle_nickel_eval::evaluate_source_with_contract_at_path(ContractSourceAtPath {
            source,
            path,
            contract: EXPORT_CONTRACT,
            type_name: EXPORT_TYPE,
            import_paths,
        })
        .map_err(|error| crate::sourcemap::authored_error(error, &crate::sourcemap::WrapperLayout { label: &path.display().to_string(), lead_lines: crate::sourcemap::lead_lines(EXPORT_CONTRACT) }))?;
    decode_export(serialized)
}

pub fn evaluate_with_contract<T: DeserializeOwned>(
    request: ContractSource<'_>,
) -> Result<T, radicle_nickel_eval::NickelError> {
    evaluate_with_contract_and_paths(ContractSourceWithPaths {
        source: request.source,
        contract: request.contract,
        type_name: request.type_name,
        import_paths: &[],
    })
}

pub fn evaluate_with_contract_and_paths<T: DeserializeOwned>(
    request: ContractSourceWithPaths<'_>,
) -> Result<T, radicle_nickel_eval::NickelError> {
    let contract = crate::wrapper::named_export_contract(crate::wrapper::NamedExportContract {
        contract: request.contract,
        type_name: request.type_name,
    })?;
    debug_assert!(contract.contains(EXPORT_TYPE));
    debug_assert!(contract.contains(request.type_name));
    let first =
        radicle_nickel_eval::evaluate_with_contract_and_paths::<String>(ContractSourceWithPaths {
            contract: &contract,
            type_name: EXPORT_TYPE,
            ..request
        });
    evaluate_checked(
        first,
        crate::wrapper::ExportedShapeCheck::new(&contract, request.import_paths),
        || evaluate_str_with_paths::<serde_json::Value>(request.source, request.import_paths),
    )
}

/// Evaluate admitted source against a named contract without opening its logical origin.
pub fn evaluate_source_with_contract_at_path<T: DeserializeOwned>(
    request: ContractSourceAtPath<'_>,
) -> Result<T, radicle_nickel_eval::NickelError> {
    let contract = crate::wrapper::named_export_contract(crate::wrapper::NamedExportContract {
        contract: request.contract,
        type_name: request.type_name,
    })?;
    debug_assert!(contract.contains(EXPORT_TYPE));
    debug_assert!(contract.contains(request.type_name));
    let first = radicle_nickel_eval::evaluate_source_with_contract_at_path::<String>(
        ContractSourceAtPath {
            contract: &contract,
            type_name: EXPORT_TYPE,
            ..request
        },
    )
    .map_err(|error| crate::sourcemap::authored_error(error, &crate::sourcemap::WrapperLayout { label: &request.path.display().to_string(), lead_lines: crate::sourcemap::lead_lines(&contract) }));
    evaluate_checked(
        first,
        crate::wrapper::ExportedShapeCheck::new(&contract, request.import_paths),
        || {
            evaluate_source_at_path::<serde_json::Value>(
                request.source,
                request.path,
                request.import_paths,
            )
        },
    )
}

pub fn evaluate_file<T: DeserializeOwned>(
    path: &std::path::Path,
) -> Result<T, radicle_nickel_eval::NickelError> {
    evaluate_file_with_paths(path, &[])
}

pub fn evaluate_file_with_paths<T: DeserializeOwned>(
    path: &std::path::Path,
    import_paths: &[std::path::PathBuf],
) -> Result<T, radicle_nickel_eval::NickelError> {
    let serialized: String =
        radicle_nickel_eval::evaluate_file_with_contract_and_paths(ContractFileWithPaths {
            path,
            contract: EXPORT_CONTRACT,
            type_name: EXPORT_TYPE,
            import_paths,
        })
        .map_err(|error| crate::sourcemap::authored_error(error, &crate::sourcemap::WrapperLayout { label: &path.display().to_string(), lead_lines: crate::sourcemap::lead_lines(EXPORT_CONTRACT) }))?;
    decode_export(serialized)
}

pub fn evaluate_file_with_contract<T: DeserializeOwned>(
    request: ContractFile<'_>,
) -> Result<T, radicle_nickel_eval::NickelError> {
    evaluate_file_with_contract_and_paths(ContractFileWithPaths {
        path: request.path,
        contract: request.contract,
        type_name: request.type_name,
        import_paths: &[],
    })
}

pub fn evaluate_file_with_contract_and_paths<T: DeserializeOwned>(
    request: ContractFileWithPaths<'_>,
) -> Result<T, radicle_nickel_eval::NickelError> {
    let contract = crate::wrapper::named_export_contract(crate::wrapper::NamedExportContract {
        contract: request.contract,
        type_name: request.type_name,
    })?;
    debug_assert!(contract.contains(EXPORT_TYPE));
    debug_assert!(contract.contains(request.type_name));
    let first = radicle_nickel_eval::evaluate_file_with_contract_and_paths::<String>(
        ContractFileWithPaths {
            contract: &contract,
            type_name: EXPORT_TYPE,
            ..request
        },
    )
    .map_err(|error| crate::sourcemap::authored_error(error, &crate::sourcemap::WrapperLayout { label: &request.path.display().to_string(), lead_lines: crate::sourcemap::lead_lines(&contract) }));
    evaluate_checked(
        first,
        crate::wrapper::ExportedShapeCheck::new(&contract, request.import_paths),
        || evaluate_file_with_paths::<serde_json::Value>(request.path, request.import_paths),
    )
}

/// Apply the exported-shape fallback to a first attempt, then decode the export.
fn evaluate_checked<T: DeserializeOwned>(
    first: Result<String, radicle_nickel_eval::NickelError>,
    check: crate::wrapper::ExportedShapeCheck<'_>,
    export: impl FnOnce() -> Result<serde_json::Value, radicle_nickel_eval::NickelError>,
) -> Result<T, radicle_nickel_eval::NickelError> {
    decode_export(crate::wrapper::retry_against_exported_shape(
        first, check, export,
    )?)
}

pub fn evaluate_to_json_str(
    source: &str,
) -> Result<serde_json::Value, radicle_nickel_eval::NickelError> {
    evaluate_str(source)
}

pub fn evaluate_to_json(
    path: &std::path::Path,
) -> Result<serde_json::Value, radicle_nickel_eval::NickelError> {
    evaluate_file(path)
}
