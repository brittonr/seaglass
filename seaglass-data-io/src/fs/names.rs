//! Functional core: filename and path naming helpers.

const MAX_FILENAME_RETRY_ATTEMPTS: i32 = 10_000;
const FIRST_FILENAME_RETRY_INDEX: i32 = 1;

/// Generates a unique filename by appending a number if the file already exists.
/// Uses the provided `fallback_millis` timestamp as a uniqueness seed when all
/// numbered suffixes are exhausted.
pub fn get_unique_filename<P: AsRef<std::path::Path>>(
    base_path: P,
    name: &str,
    fallback_millis: u128,
) -> std::path::PathBuf {
    let base_path = base_path.as_ref();
    debug_assert!(
        !base_path.as_os_str().is_empty(),
        "base path should not be empty"
    );
    debug_assert!(!name.is_empty(), "filename should not be empty");

    let path = base_path.join(name);

    if !path.exists() {
        return path;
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
        if !new_path.exists() {
            return new_path;
        }
    }

    unique_filename_with_timestamp(base_path, stem, extension, fallback_millis)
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

/// Sanitizes a filename by removing or replacing dangerous characters
/// and preventing directory traversal attacks.
pub fn sanitize_filename(filename: &str) -> Result<String, crate::errors::FileError> {
    debug_assert!(
        filename.is_char_boundary(filename.len()),
        "filename should be valid UTF-8"
    );
    debug_assert!(
        filename.len() >= filename.trim().len(),
        "trimmed filename cannot be longer than input"
    );

    let sanitized: String = filename
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            character if character.is_control() => '_',
            character => character,
        })
        .collect();

    if sanitized.trim().is_empty() {
        return Err(crate::errors::FileError::InvalidPath {
            path: filename.to_string(),
            reason: "Filename cannot be empty".to_string(),
        });
    }

    let lower = sanitized.to_lowercase();
    if is_reserved_windows_name(lower.as_str()) {
        return Err(crate::errors::FileError::InvalidPath {
            path: filename.to_string(),
            reason: "Filename is a reserved system name".to_string(),
        });
    }

    debug_assert!(
        !sanitized.trim().is_empty(),
        "sanitized filename should not be empty"
    );
    Ok(sanitized)
}

fn is_reserved_windows_name(lower: &str) -> bool {
    matches!(
        lower,
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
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
