use super::*;

pub(super) fn entry_shape(repo_root: &std::path::Path, entry: &ScriptEntry, errors: &mut Errors) {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(entry.path.is_char_boundary(entry.path.len()));

    if !entry.path.starts_with("scripts/") && entry.status != ScriptStatus::NonRuntimeException {
        errors.push(format!(
            "script path outside scripts/ must be a non-runtime exception: {}",
            entry.path
        ));
    }

    if !(entry.path.ends_with(".sh") || entry.path.ends_with(".py")) {
        errors.push(format!(
            "script inventory path must be .sh or .py: {}",
            entry.path
        ));
    }

    match entry.status {
        ScriptStatus::CompatibilityLauncher => match &entry.rust_implementation {
            Some(implementation) if repo_root.join(implementation).exists() => {
                validate_compatibility_launcher(repo_root, entry, implementation, errors);
            }
            Some(implementation) => errors.push(format!(
                "compatibility launcher {} points to missing Rust implementation {}",
                entry.path, implementation
            )),
            None => errors.push(format!(
                "compatibility launcher {} must declare rust_implementation",
                entry.path
            )),
        },
        ScriptStatus::Migrated => {
            if entry.rust_implementation.is_none() {
                errors.push(format!(
                    "migrated script {} must declare rust_implementation",
                    entry.path
                ));
            }
        }
        ScriptStatus::NonRuntimeException => {
            if entry.category.is_none() {
                errors.push(format!(
                    "non-runtime exception {} must declare category rationale",
                    entry.path
                ));
            }
            if entry.rust_implementation.is_some() {
                errors.push(format!(
                    "non-runtime exception {} must not declare rust_implementation",
                    entry.path
                ));
            }
        }
        ScriptStatus::Pending | ScriptStatus::Removed => {}
    }
}

fn validate_compatibility_launcher(
    repo_root: &std::path::Path,
    entry: &ScriptEntry,
    implementation: &str,
    errors: &mut Errors,
) {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(errors.items.len() <= errors.items.capacity());

    let script_path = repo_root.join(&entry.path);
    let Ok(script) = std::fs::read_to_string(&script_path) else {
        errors.push(format!(
            "could not read compatibility launcher: {}",
            entry.path
        ));
        return;
    };
    let Some(bin_name) = std::path::Path::new(implementation)
        .file_stem()
        .and_then(|stem| stem.to_str())
    else {
        errors.push(format!(
            "compatibility launcher {} has invalid Rust implementation path {}",
            entry.path, implementation
        ));
        return;
    };
    if !script.contains("cargo") || !script.contains(bin_name) {
        errors.push(format!(
            "compatibility launcher {} must exec Rust implementation bin {bin_name}",
            entry.path
        ));
    }
}
pub(super) fn report(inventory: &Catalog, live_shell_or_python: usize) -> Report {
    debug_assert!(inventory.schema_version > 0);
    debug_assert!(inventory.scripts.len() <= inventory.scripts.capacity());

    let mut pending = 0;
    let mut compatibility_launchers = 0;
    let mut migrated = 0;
    let mut removed = 0;
    let mut non_runtime_exceptions = 0;

    for entry in &inventory.scripts {
        match entry.status {
            ScriptStatus::Pending => pending += 1,
            ScriptStatus::CompatibilityLauncher => compatibility_launchers += 1,
            ScriptStatus::Migrated => migrated += 1,
            ScriptStatus::Removed => removed += 1,
            ScriptStatus::NonRuntimeException => non_runtime_exceptions += 1,
        }
    }

    Report {
        total_entries: inventory.scripts.len(),
        pending,
        compatibility_launchers,
        migrated,
        removed,
        non_runtime_exceptions,
        live_shell_or_python,
    }
}
