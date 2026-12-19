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
            match entry.category.as_deref() {
                None => errors.push(format!(
                    "non-runtime exception {} must declare category rationale",
                    entry.path
                )),
                Some(category) if !NON_RUNTIME_CATEGORIES.contains(&category) => {
                    errors.push(format!(
                        "non-runtime exception {} has category {category}; expected one of {}",
                        entry.path,
                        NON_RUNTIME_CATEGORIES.join(", ")
                    ))
                }
                Some(_) => {}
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

/// An `operator-tool` must stay manual: no rail source may name its file.
pub(super) fn operator_tools_uninvoked(
    repo_root: &std::path::Path,
    inventory: &Catalog,
    errors: &mut Errors,
) {
    let tracked = match crate::paths::tracked_files(repo_root) {
        Ok(tracked) => tracked,
        Err(error) => {
            errors.push(format!("could not list rail sources: {error}"));
            return;
        }
    };
    let inventory_path = crate::paths::normalize_relative_path(repo_root, &default_path(repo_root));
    let rail_sources: Vec<(&String, String)> = tracked
        .iter()
        .filter(|path| **path != inventory_path)
        .filter(|path| {
            RAIL_SOURCES.iter().any(|source| {
                if source.ends_with('/') {
                    path.starts_with(source)
                } else {
                    path.as_str() == *source
                }
            })
        })
        .filter_map(|path| {
            std::fs::read_to_string(repo_root.join(path))
                .ok()
                .map(|text| (path, text))
        })
        .collect();
    for entry in &inventory.scripts {
        if entry.category.as_deref() != Some(OPERATOR_TOOL) {
            continue;
        }
        let Some(file_name) = std::path::Path::new(&entry.path)
            .file_name()
            .and_then(|name| name.to_str())
        else {
            continue;
        };
        for (path, text) in &rail_sources {
            if **path != entry.path && text.contains(file_name) {
                errors.push(format!(
                    "operator-tool {} is invoked by rail source {path}; classify it by what that rail needs",
                    entry.path
                ));
            }
        }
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
    let Some(launch_token) = launch_token(repo_root, implementation) else {
        errors.push(format!(
            "compatibility launcher {} has invalid Rust implementation path {}",
            entry.path, implementation
        ));
        return;
    };
    if !script.contains("cargo") || !script.contains(&launch_token) {
        errors.push(format!(
            "compatibility launcher {} must exec Rust implementation {launch_token}",
            entry.path
        ));
    }
}

/// The text a launcher must contain to run `implementation`: the bin name for
/// a binary or `-Zscript` file, or `--test <target>` for a Cargo integration test,
/// whose target name comes from the crate's `[[test]]` table when declared.
fn launch_token(repo_root: &std::path::Path, implementation: &str) -> Option<String> {
    let path = std::path::Path::new(implementation);
    let stem = path.file_stem()?.to_str()?;
    let tests_dir = path.parent()?;
    if tests_dir.file_name()? != "tests" {
        return Some(stem.to_string());
    }
    let crate_dir = tests_dir.parent()?;
    let manifest = std::fs::read_to_string(repo_root.join(crate_dir).join("Cargo.toml")).ok()?;
    let relative = path.strip_prefix(crate_dir).ok()?.to_str()?;
    let target = declared_test_target(&manifest, relative).unwrap_or(stem);
    Some(format!("--test {target}"))
}

/// Name of the `[[test]]` table whose `path` is `relative`, if one is declared.
fn declared_test_target<'m>(manifest: &'m str, relative: &str) -> Option<&'m str> {
    let mut in_test_table = false;
    let mut name = None;
    let mut path_matches = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            if in_test_table && path_matches {
                return name;
            }
            in_test_table = line == "[[test]]";
            name = None;
            path_matches = false;
            continue;
        }
        if !in_test_table {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"');
        match key.trim() {
            "name" => name = Some(value),
            "path" => path_matches = value == relative,
            _ => {}
        }
    }
    if in_test_table && path_matches {
        name
    } else {
        None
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
