//! Native path helpers for platform-owned downloads.

use seaglass_platform_core::{sanitize_download_filename, PlatformError};
use std::path::{Path, PathBuf};

/// Safely create a download path within a base directory.
pub(super) fn safe_download_path(
    base_dir: &Path,
    filename: &str,
) -> Result<PathBuf, PlatformError> {
    let sanitized_filename = sanitize_download_filename(filename)?;
    Ok(base_dir.join(sanitized_filename))
}

#[cfg(test)]
mod tests {
    use super::safe_download_path;
    use seaglass_platform_core::PlatformError;
    use std::path::Path;

    const BASE_DIR: &str = "/tmp/seaglass";
    const SAFE_FILE_NAME: &str = "export.csv";
    const PATH_SHAPED_FILE_NAME: &str = "nested/export.csv";
    const SANITIZED_PATH_SHAPED_FILE_NAME: &str = "nested_export.csv";
    const RESERVED_FILE_NAME: &str = "CON";

    #[test]
    fn safe_download_path_keeps_safe_filename_under_base() {
        let path = safe_download_path(Path::new(BASE_DIR), SAFE_FILE_NAME)
            .expect("safe filename should pass");

        assert_eq!(path, Path::new(BASE_DIR).join(SAFE_FILE_NAME));
    }

    #[test]
    fn safe_download_path_sanitizes_path_separators() {
        let path = safe_download_path(Path::new(BASE_DIR), PATH_SHAPED_FILE_NAME)
            .expect("path-shaped filename should sanitize");

        assert_eq!(
            path,
            Path::new(BASE_DIR).join(SANITIZED_PATH_SHAPED_FILE_NAME)
        );
    }

    #[test]
    fn safe_download_path_rejects_empty_filename() {
        let error =
            safe_download_path(Path::new(BASE_DIR), " ").expect_err("empty filename should fail");

        assert_file_error_contains(error, "empty");
    }

    #[test]
    fn safe_download_path_rejects_reserved_filename() {
        let error = safe_download_path(Path::new(BASE_DIR), RESERVED_FILE_NAME)
            .expect_err("reserved filename should fail");

        assert_file_error_contains(error, "reserved");
    }

    fn assert_file_error_contains(error: PlatformError, needle: &str) {
        let PlatformError::FileIo(message) = error else {
            panic!("expected file error");
        };
        assert!(message.contains(needle), "message was {message:?}");
    }
}
