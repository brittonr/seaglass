//! Functional core: path manipulation and normalization helpers.
//!
//! These functions retain lexical and tree authority after shared-mechanism review.
// r[verify file-io.shared-filesystem-mechanism-admission]
// r[verify file-io.shared-filesystem-mechanism-admission.scenario.inventory]
// r[verify file-io.shared-filesystem-mechanism-admission.scenario.license-blocked]
// r[verify file-io.shared-filesystem-mechanism-admission.scenario.source-accepted]
// r[impl file-io.shared-filesystem-mechanism-boundary]
// r[verify file-io.shared-filesystem-mechanism-boundary.scenario.lexical]
// r[verify file-io.shared-filesystem-mechanism-boundary.scenario.tree]
// r[verify file-io.shared-filesystem-mechanism-compatibility]
// r[verify file-io.shared-filesystem-mechanism-compatibility.scenario.agree]
// r[verify file-io.shared-filesystem-mechanism-compatibility.scenario.fail-closed]
// r[verify file-io.shared-filesystem-mechanism-compatibility.scenario.rejected]

/// Safely joins a base path with a relative path, preventing directory traversal attacks.
///
/// If the base directory exists, every existing joined component is canonicalized
/// before returning so symlinks inside the base cannot redirect the resolved path
/// outside the sandbox. Missing leaf components are still accepted for write paths
/// after their existing ancestors have been checked.
/// Unresolvable symlinks and metadata errors are rejected rather than treated as
/// missing entries. This is a point-in-time check, not race-free confinement.
pub fn safe_join<P: AsRef<std::path::Path>, Q: AsRef<std::path::Path>>(
    base: P,
    relative: Q,
) -> Result<std::path::PathBuf, crate::errors::FileError> {
    let base = base.as_ref();
    let relative = relative.as_ref();

    debug_assert!(
        !base.as_os_str().is_empty(),
        "base path should not be empty"
    );
    debug_assert!(
        !relative.as_os_str().is_empty(),
        "relative path should not be empty"
    );

    for component in relative.components() {
        match component {
            std::path::Component::ParentDir => {
                return Err(crate::errors::FileError::InvalidPath {
                    path: relative.to_string_lossy().to_string(),
                    reason: "Path contains parent directory references (..)".to_string(),
                });
            }
            std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                return Err(crate::errors::FileError::InvalidPath {
                    path: relative.to_string_lossy().to_string(),
                    reason: "Path is absolute, expected relative path".to_string(),
                });
            }
            std::path::Component::CurDir | std::path::Component::Normal(_) => {}
        }
    }

    let joined = base.join(relative);
    verify_joined_path_containment(base, relative, &joined)?;

    debug_assert!(
        joined.starts_with(base),
        "joined path should stay below base"
    );
    Ok(joined)
}

fn verify_joined_path_containment(
    base: &std::path::Path,
    relative: &std::path::Path,
    joined: &std::path::Path,
) -> Result<(), crate::errors::FileError> {
    debug_assert!(relative.is_relative());
    debug_assert!(joined.starts_with(base));
    let canonical_base = match base.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(crate::errors::FileError::IoError {
                path: base.to_string_lossy().to_string(),
                source: Box::new(error),
            });
        }
    };

    let mut probe = base.to_path_buf();
    for component in relative.components() {
        if matches!(component, std::path::Component::CurDir) {
            continue;
        }

        probe.push(component.as_os_str());
        match probe.symlink_metadata() {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(crate::errors::FileError::IoError {
                    path: probe.to_string_lossy().to_string(),
                    source: Box::new(error),
                });
            }
        }

        let canonical_probe =
            probe
                .canonicalize()
                .map_err(|error| crate::errors::FileError::IoError {
                    path: probe.to_string_lossy().to_string(),
                    source: Box::new(error),
                })?;

        if !canonical_probe.starts_with(&canonical_base) {
            return Err(crate::errors::FileError::InvalidPath {
                path: joined.to_string_lossy().to_string(),
                reason: "Path escapes canonical base directory".to_string(),
            });
        }
    }

    Ok(())
}

/// Attempts to create a relative path from `path` to `base`.
pub fn relativize_path<P: AsRef<std::path::Path>, Q: AsRef<std::path::Path>>(
    path: P,
    base: Q,
) -> Result<std::path::PathBuf, crate::errors::FileError> {
    let path = path.as_ref();
    let base = base.as_ref();

    debug_assert!(!path.as_os_str().is_empty(), "path should not be empty");
    debug_assert!(!base.as_os_str().is_empty(), "base should not be empty");

    let abs_path = path
        .canonicalize()
        .map_err(|error| crate::errors::FileError::IoError {
            path: path.to_string_lossy().to_string(),
            source: Box::new(error),
        })?;

    let abs_base = base
        .canonicalize()
        .map_err(|error| crate::errors::FileError::IoError {
            path: base.to_string_lossy().to_string(),
            source: Box::new(error),
        })?;

    abs_path
        .strip_prefix(&abs_base)
        .map(std::path::Path::to_path_buf)
        .map_err(|_| crate::errors::FileError::InvalidPath {
            path: path.to_string_lossy().to_string(),
            reason: format!("Path is not relative to base: {}", base.display()),
        })
}

/// Normalizes a path by resolving . and .. components.
pub fn normalize_path<P: AsRef<std::path::Path>>(path: P) -> std::path::PathBuf {
    let path = path.as_ref();
    let mut normalized = std::path::PathBuf::new();

    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            component => normalized.push(component),
        }
    }

    normalized
}
