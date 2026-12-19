//! Functional core: filename and path naming helpers.

const MAX_FILENAME_RETRY_ATTEMPTS: i32 = 10_000;
const FIRST_FILENAME_RETRY_INDEX: i32 = 1;

/// Select an unused filename, adding a numbered suffix when an entry exists.
/// Dangling symlinks are occupied entries. The explicit `fallback_millis` seed is
/// used only after the numbered candidates are exhausted.
///
/// # Errors
/// Returns metadata failures or an `AlreadyExists` I/O error when the timestamp
/// fallback is also occupied. Selection does not reserve a path; callers must use
/// exclusive creation when they need protection from concurrent writers.
pub fn get_unique_filename<P: AsRef<std::path::Path>>(
    base_path: P,
    name: &str,
    fallback_millis: u128,
) -> Result<std::path::PathBuf, crate::errors::FileError> {
    let base_path = base_path.as_ref();
    debug_assert!(
        !base_path.as_os_str().is_empty(),
        "base path should not be empty"
    );
    debug_assert!(!name.is_empty(), "filename should not be empty");

    let path = base_path.join(name);

    if filename_is_available(&path)? {
        return Ok(path);
    }

    let file_path = std::path::Path::new(name);
    let stem = file_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(name);
    let extension = file_path
        .extension()
        .and_then(|extension| extension.to_str());

    for index in FIRST_FILENAME_RETRY_INDEX..MAX_FILENAME_RETRY_ATTEMPTS {
        let new_name = if let Some(extension) = extension {
            format!("{stem}_{index}.{extension}")
        } else {
            format!("{stem}_{index}")
        };

        let new_path = base_path.join(&new_name);
        if filename_is_available(&new_path)? {
            return Ok(new_path);
        }
    }

    let fallback_path = unique_filename_with_timestamp(base_path, stem, extension, fallback_millis);
    if filename_is_available(&fallback_path)? {
        return Ok(fallback_path);
    }
    Err(crate::errors::FileError::IoError {
        path: fallback_path.to_string_lossy().to_string(),
        source: Box::new(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "all filename candidates already exist",
        )),
    })
}

fn filename_is_available(path: &std::path::Path) -> Result<bool, crate::errors::FileError> {
    match path.symlink_metadata() {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(crate::errors::FileError::IoError {
            path: path.to_string_lossy().to_string(),
            source: Box::new(error),
        }),
    }
}

/// Functional core: build a unique filename from a stem, optional extension, and
/// millisecond timestamp.
fn unique_filename_with_timestamp(
    base_path: &std::path::Path,
    stem: &str,
    extension: Option<&str>,
    timestamp_millis: u128,
) -> std::path::PathBuf {
    let final_name = if let Some(extension) = extension {
        format!("{stem}_{timestamp_millis}.{extension}")
    } else {
        format!("{stem}_{timestamp_millis}")
    };

    base_path.join(final_name)
}

/// Extracts the file stem (filename without extension) safely.
pub fn get_file_stem<P: AsRef<std::path::Path>>(path: P) -> Option<String> {
    path.as_ref()
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::to_string)
}

/// Checks if a path is within a given directory (safe for symlinks).
pub fn is_path_within<P: AsRef<std::path::Path>, Q: AsRef<std::path::Path>>(
    path: P,
    dir: Q,
) -> Result<bool, crate::errors::FileError> {
    let path = path.as_ref();
    let dir = dir.as_ref();

    let abs_path = path
        .canonicalize()
        .map_err(|error| crate::errors::FileError::IoError {
            path: path.to_string_lossy().to_string(),
            source: Box::new(error),
        })?;

    let abs_dir = dir
        .canonicalize()
        .map_err(|error| crate::errors::FileError::IoError {
            path: dir.to_string_lossy().to_string(),
            source: Box::new(error),
        })?;

    Ok(abs_path.starts_with(&abs_dir))
}

/// Sanitizes a filename using the shared download filename policy.
/// Reserved device names are rejected even when followed by an extension.
pub fn sanitize_filename(filename: &str) -> Result<String, crate::errors::FileError> {
    seaglass_platform_core::sanitize_download_filename(filename).map_err(|error| {
        let reason = match error {
            seaglass_platform_core::PlatformError::FileIo(message) => message,
            other => other.to_string(),
        };
        crate::errors::FileError::InvalidPath {
            path: filename.to_string(),
            reason,
        }
    })
}

/// Safely creates a download path within a base directory.
pub fn safe_download_path<P: AsRef<std::path::Path>>(
    base_dir: P,
    filename: &str,
) -> Result<std::path::PathBuf, crate::errors::FileError> {
    let sanitized_filename = sanitize_filename(filename)?;
    super::locations::safe_join(base_dir, sanitized_filename)
}

/// Functional core: creates a backup filename with an explicit timestamp.
pub fn create_backup_filename_at<P: AsRef<std::path::Path>>(
    original: P,
    timestamp_secs: u64,
) -> std::path::PathBuf {
    let original = original.as_ref();

    if let Some(parent) = original.parent() {
        if let Some(filename) = original.file_name() {
            let backup_name = format!("{}.backup.{}", filename.to_string_lossy(), timestamp_secs);
            return parent.join(backup_name);
        }
    }

    std::path::PathBuf::from(format!("{}.backup.{}", original.display(), timestamp_secs))
}

#[cfg(test)]
mod tests {
    #[test]
    fn timestamp_fallback_must_remain_unused_after_numbered_exhaustion()
    -> Result<(), Box<dyn std::error::Error>> {
        let base = tempfile::tempdir()?;
        std::fs::write(base.path().join("report.csv"), b"original")?;
        for index in super::FIRST_FILENAME_RETRY_INDEX..super::MAX_FILENAME_RETRY_ATTEMPTS {
            std::fs::File::create(base.path().join(format!("report_{index}.csv")))?;
        }
        let timestamp = u128::try_from(super::MAX_FILENAME_RETRY_ATTEMPTS)?;
        let selected = super::get_unique_filename(base.path(), "report.csv", timestamp)?;
        std::fs::write(&selected, b"fallback")?;
        let repeated = super::get_unique_filename(base.path(), "report.csv", timestamp);
        assert!(matches!(
            repeated,
            Err(crate::errors::FileError::IoError { source, .. })
                if source.downcast_ref::<std::io::Error>().is_some_and(
                    |error| error.kind() == std::io::ErrorKind::AlreadyExists
                )
        ));
        assert_eq!(std::fs::read(selected)?, b"fallback");
        assert_eq!(std::fs::read(base.path().join("report.csv"))?, b"original");
        Ok(())
    }
}
