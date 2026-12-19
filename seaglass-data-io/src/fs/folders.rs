//! Imperative shell: directory creation and management
/// Directory operation utilities
/// Consolidates common directory operations with consistent error handling

// Import tracing for cleanup logging

const DIRECTORY_STACK_INITIAL_CAPACITY: usize = 16;

/// Ensures a directory exists, creating it and all parent directories if necessary
pub fn ensure_directory_exists<P: AsRef<std::path::Path>>(
    path: P,
) -> Result<(), crate::errors::FileError> {
    let path = path.as_ref();

    debug_assert!(!path.as_os_str().is_empty(), "path should not be empty");
    debug_assert!(
        path.is_absolute() || path.components().count() > 0,
        "path should be valid"
    );

    if path.exists() {
        if !path.is_dir() {
            return Err(crate::errors::FileError::InvalidPath {
                path: path.to_string_lossy().to_string(),
                reason: "std::path::Path exists but is not a directory".to_string(),
            });
        }
        Ok(())
    } else {
        std::fs::create_dir_all(path).map_err(|e| {
            crate::errors::FileError::WriteError(format!(
                "Failed to create directory '{}': {}",
                path.display(),
                e
            ))
        })?;

        debug_assert!(path.exists(), "directory should exist after creation");
        debug_assert!(path.is_dir(), "path should be a directory after creation");
        Ok(())
    }
}

/// Creates a temporary directory with a given prefix and explicit timestamp micros.
///
/// Creation is exclusive: an occupied final path, including a symlink, is an error.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "this filesystem shell discovers the host temporary root; callers still supply deterministic naming facts"
    )
)]
pub fn create_temp_directory_at(
    prefix: &str,
    timestamp_micros: u128,
) -> Result<std::path::PathBuf, crate::errors::FileError> {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    let temp_dir = std::env::temp_dir();
    let counter = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir_name = format!("{prefix}_{timestamp_micros}_{counter}");
    let full_path = temp_dir.join(dir_name);

    std::fs::create_dir(&full_path).map_err(|source| crate::errors::FileError::IoError {
        path: full_path.to_string_lossy().into_owned(),
        source: Box::new(source),
    })?;
    Ok(full_path)
}

/// Lists all files in a directory recursively that match a pattern
///
/// Child directory symlinks are not followed. The supplied root may itself be a
/// symlink; file symlinks retain normal file matching. Traversal is path-based,
/// not race-free filesystem confinement.
pub fn list_files_recursive(
    dir: &std::path::Path,
    pattern: &str,
) -> Result<Vec<std::path::PathBuf>, crate::errors::FileError> {
    debug_assert!(
        !dir.as_os_str().is_empty(),
        "directory path should not be empty"
    );
    debug_assert!(!pattern.is_empty(), "pattern should not be empty");

    if !dir.exists() {
        return Err(crate::errors::FileError::NotFound {
            path: dir.to_string_lossy().to_string(),
        });
    }

    let pattern =
        glob::Pattern::new(pattern).map_err(|e| crate::errors::FileError::InvalidPath {
            path: pattern.to_string(),
            reason: format!("Invalid glob pattern: {e}"),
        })?;

    let mut files = Vec::new();
    visit_dirs(dir, &mut |path| {
        if path.is_file() && pattern.matches_path(path) {
            files.push(path.to_owned());
        }
    })?;
    files.sort();

    debug_assert!(
        files.iter().all(|f| f.is_file()),
        "all results should be files"
    );
    debug_assert!(files.iter().all(|f| f.exists()), "all results should exist");

    Ok(files)
}

/// Helper function to recursively visit directories
fn visit_dirs(
    dir: &std::path::Path,
    callback: &mut dyn FnMut(&std::path::Path),
) -> Result<(), crate::errors::FileError> {
    if !dir.is_dir() {
        return Ok(());
    }

    debug_assert!(dir.exists(), "directory visitor root should exist");
    debug_assert!(dir.is_dir(), "directory visitor root should be a directory");

    let mut stack = Vec::with_capacity(DIRECTORY_STACK_INITIAL_CAPACITY);
    stack.push(dir.to_path_buf());

    while let Some(current_dir) = stack.pop() {
        let entries =
            std::fs::read_dir(&current_dir).map_err(|e| crate::errors::FileError::IoError {
                path: current_dir.to_string_lossy().to_string(),
                source: Box::new(e),
            })?;
        let (minimum_child_count, _) = entries.size_hint();
        let mut child_paths = Vec::with_capacity(minimum_child_count);

        for entry in entries {
            let entry = entry.map_err(|e| crate::errors::FileError::IoError {
                path: current_dir.to_string_lossy().to_string(),
                source: Box::new(e),
            })?;
            let path = entry.path();
            let is_directory = entry
                .file_type()
                .map_err(|error| crate::errors::FileError::IoError {
                    path: path.to_string_lossy().to_string(),
                    source: Box::new(error),
                })?
                .is_dir();
            child_paths.push((path, is_directory));
        }
        child_paths.sort_by(|(left, _), (right, _)| left.cmp(right));

        for (path, _) in child_paths.iter() {
            callback(path);
        }

        for (path, is_directory) in child_paths.into_iter().rev() {
            if is_directory {
                stack.push(path);
            }
        }
    }

    Ok(())
}

/// Cleans files in a directory older than a cutoff time.
pub fn clean_directory_at(
    dir: &std::path::Path,
    cutoff_time: std::time::SystemTime,
) -> Result<u64, crate::errors::FileError> {
    if !dir.exists() {
        return Ok(0);
    }

    let mut removed_count = 0u64;
    let entries = std::fs::read_dir(dir).map_err(|e| crate::errors::FileError::IoError {
        path: dir.to_string_lossy().to_string(),
        source: Box::new(e),
    })?;

    for entry in entries {
        let entry = entry.map_err(|e| crate::errors::FileError::IoError {
            path: dir.to_string_lossy().to_string(),
            source: Box::new(e),
        })?;

        let metadata = entry
            .metadata()
            .map_err(|e| crate::errors::FileError::IoError {
                path: entry.path().to_string_lossy().to_string(),
                source: Box::new(e),
            })?;

        if !metadata.is_file() {
            continue;
        }

        let Ok(modified) = metadata.modified() else {
            continue;
        };
        if modified >= cutoff_time {
            continue;
        }

        match std::fs::remove_file(entry.path()) {
            Ok(()) => {
                removed_count = removed_count.saturating_add(1);
            }
            Err(error) => {
                // Log cleanup failure but continue cleaning other files
                tracing::debug!("cleanup failed for {}: {error}", entry.path().display());
            }
        }
    }

    debug_assert!(dir.exists(), "cleaned directory should still exist");
    debug_assert!(dir.is_dir(), "clean target should be a directory");

    Ok(removed_count)
}

/// Checks if a directory is empty
pub fn is_directory_empty(dir: &std::path::Path) -> Result<bool, crate::errors::FileError> {
    let mut entries = std::fs::read_dir(dir).map_err(|e| crate::errors::FileError::IoError {
        path: dir.to_string_lossy().to_string(),
        source: Box::new(e),
    })?;

    Ok(entries.next().is_none())
}

/// Gets the total size of a directory in bytes
/// Does not descend through child directory symlinks. File symlinks contribute
/// their target size. Traversal does not provide race-free confinement.
pub fn get_directory_size(dir: &std::path::Path) -> Result<u64, crate::errors::FileError> {
    let mut total_bytes = 0u64;

    visit_dirs(dir, &mut |path| {
        if path.is_file() {
            if let Ok(metadata) = std::fs::metadata(path) {
                total_bytes = total_bytes.saturating_add(metadata.len());
            }
        }
    })?;

    Ok(total_bytes)
}

#[cfg(test)]
mod tests {

    fn create_file(path: &std::path::Path) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("parent directory should be created");
        }
        std::fs::write(path, b"fixture").expect("fixture file should be written");
    }

    #[test]
    fn recursive_file_listing_returns_lexical_path_order() {
        let temp_dir = tempfile::tempdir().expect("temp directory should be created");
        let root = temp_dir.path();
        create_file(&root.join("zeta.csv"));
        create_file(&root.join("nested").join("omega.csv"));
        create_file(&root.join("alpha.csv"));
        create_file(&root.join("nested").join("beta.csv"));

        let files =
            super::list_files_recursive(root, "*.csv").expect("recursive listing should succeed");
        let relative_files = files
            .iter()
            .map(|path| {
                path.strip_prefix(root)
                    .expect("listed file should be under root")
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect::<Vec<_>>();

        assert_eq!(relative_files.len(), 4);
        assert_eq!(
            relative_files,
            vec![
                "alpha.csv",
                "nested/beta.csv",
                "nested/omega.csv",
                "zeta.csv"
            ]
        );
    }
}
