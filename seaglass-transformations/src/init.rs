//! Consolidated transformation registration.
//!
//! Registers all built-in transformations into the global registry in one call.
//! This eliminates duplication between callers and provides a fail-fast init path.

use crate::builtin_inventory::{builtin_transformation_groups, BuiltinTransformationGroup};
use crate::implementations;
use crate::numeric_macro_registry;
use crate::registry::{self, RegistryError};
use crate::RegistrationResult;
use std::sync::OnceLock;

fn init_error(result: &RegistrationResult) -> RegistryError {
    let details = result
        .failed
        .iter()
        .map(|(category, error)| format!("{category}: {error}"))
        .collect::<Vec<_>>()
        .join(", ");
    RegistryError::RegistrationFailed {
        name: "builtin transformations".to_string(),
        reason: details,
    }
}

fn registry_contains_all_builtins() -> Result<bool, RegistryError> {
    for name in crate::wasm_init::builtin_transformation_names() {
        if !registry::contains_transformation_name(name)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn ensure_registry_contains_all_builtins() -> Result<(), RegistryError> {
    let mut missing = Vec::new();
    for name in crate::wasm_init::builtin_transformation_names() {
        if !registry::contains_transformation_name(name)? {
            missing.push(name);
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    Err(RegistryError::RegistrationFailed {
        name: "builtin transformations".to_string(),
        reason: format!("missing canonical built-ins: {}", missing.join(", ")),
    })
}

fn already_initialized_result() -> RegistrationResult {
    RegistrationResult {
        registered: vec!["already_initialized".to_string()],
        failed: Vec::new(),
    }
}

fn result_or_init_error(result: RegistrationResult) -> Result<RegistrationResult, RegistryError> {
    if result.failed.is_empty() {
        Ok(result)
    } else {
        Err(init_error(&result))
    }
}

fn register_builtin_group(
    group: BuiltinTransformationGroup,
    registered: &mut Vec<String>,
    failed: &mut Vec<(String, String)>,
) {
    match group {
        BuiltinTransformationGroup::String => register_result(
            group,
            implementations::register_string_transformations(),
            registered,
            failed,
        ),
        BuiltinTransformationGroup::Numeric => {
            register_numeric_group(group, registered, failed);
        }
        BuiltinTransformationGroup::Datetime => register_result(
            group,
            implementations::register_datetime_transformations(),
            registered,
            failed,
        ),
        BuiltinTransformationGroup::Data => {
            register_data_group(group, registered, failed);
        }
        BuiltinTransformationGroup::Conditional => register_result(
            group,
            implementations::register_conditional_transformations(),
            registered,
            failed,
        ),
        BuiltinTransformationGroup::Regex => register_result(
            group,
            implementations::register_regex_transformations(),
            registered,
            failed,
        ),
        BuiltinTransformationGroup::Type => register_result(
            group,
            implementations::register_type_transformations(),
            registered,
            failed,
        ),
    }
}

fn register_result(
    group: BuiltinTransformationGroup,
    result: Result<(), RegistryError>,
    registered: &mut Vec<String>,
    failed: &mut Vec<(String, String)>,
) {
    match result {
        Ok(()) => registered.push(group.label().to_string()),
        Err(error) => failed.push((group.label().to_string(), error.to_string())),
    }
}

fn register_numeric_group(
    group: BuiltinTransformationGroup,
    registered: &mut Vec<String>,
    failed: &mut Vec<(String, String)>,
) {
    let numeric_failures = numeric_macro_registry::register_numeric_macro_transformations();
    if numeric_failures.is_empty() {
        registered.push(group.label().to_string());
        return;
    }

    for (name, error) in numeric_failures {
        failed.push((format!("{}/{name}", group.label()), error.to_string()));
    }
}

fn register_data_group(
    group: BuiltinTransformationGroup,
    registered: &mut Vec<String>,
    failed: &mut Vec<(String, String)>,
) {
    let data_result = implementations::register_data_transformations();
    if data_result.failed.is_empty() {
        registered.push(group.label().to_string());
        return;
    }

    for (name, error) in data_result.failed {
        failed.push((format!("{}/{name}", group.label()), error));
    }
    if !data_result.registered.is_empty() {
        registered.push(group.label().to_string());
    }
}

/// Register all built-in transformations into the global registry.
///
/// Covers the group order defined by `builtin_transformation_groups`.
/// Does NOT include mapping transformations (those live in `seaglass-mapping`).
pub fn register_all_builtin() -> RegistrationResult {
    let builtin_count = crate::wasm_init::builtin_transformation_names().count();
    let builtin_groups = builtin_transformation_groups();
    debug_assert!(builtin_count > 0);
    debug_assert!(builtin_count >= builtin_groups.len());

    seaglass_transform_polars::registry::set_transformation_lookup(registry::get_transformation);

    let mut registered = Vec::with_capacity(builtin_groups.len());
    let mut failed: Vec<(String, String)> = Vec::with_capacity(builtin_count);

    for group in builtin_groups {
        register_builtin_group(*group, &mut registered, &mut failed);
    }

    RegistrationResult { registered, failed }
}

/// Initialize built-in transformations once and fail closed on any registration error.
pub fn try_init_builtin_transformations() -> Result<RegistrationResult, RegistryError> {
    static BUILTIN_INIT: OnceLock<Result<RegistrationResult, RegistryError>> = OnceLock::new();

    BUILTIN_INIT
        .get_or_init(|| {
            if registry_contains_all_builtins()? {
                return Ok(already_initialized_result());
            }

            let result = result_or_init_error(register_all_builtin())?;
            ensure_registry_contains_all_builtins()?;
            Ok(result)
        })
        .clone()
}

/// Initialize all built-in transformations and panic on failure.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_panic,
        reason = "fail-fast initialization preserves registry integrity for all callers"
    )
)]
pub fn init_builtin_transformations() {
    use tracing::info;

    let result = match try_init_builtin_transformations() {
        Ok(result) => result,
        Err(error) => panic!("failed to initialize built-in transformations: {error}"),
    };

    let transformation_count = match registry::list_transformations() {
        Ok(transformations) => transformations.len(),
        Err(error) => panic!("built-ins initialized but registry listing failed: {error}"),
    };

    info!(
        "init_transformations: Registered {} categories ({} transformations total)",
        result.registered.len(),
        transformation_count
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_registration_failures_return_structured_error() {
        let result = RegistrationResult {
            registered: vec!["string".to_string()],
            failed: vec![(
                "numeric/Add".to_string(),
                "duplicate transformation name: Add".to_string(),
            )],
        };

        let error = result_or_init_error(result).unwrap_err();

        let message = error.to_string();
        assert!(message.contains("builtin transformations"));
        assert!(message.contains("numeric/Add"));
        assert!(message.contains("duplicate transformation name"));
    }
}
