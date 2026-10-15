//! Native file-operation shell for the platform adapter.

use seaglass_platform_core::{FileInfo, PlatformError};
use std::path::Path;

/// Save bytes to a caller-named file after applying native download-path safety.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "native download shell captures the process working directory before safe path planning"
    )
)]
pub(super) fn save_file(filename: &str, content: &[u8]) -> Result<(), PlatformError> {
    use std::fs;

    let current_dir = std::env::current_dir()
        .map_err(|error| PlatformError::FileIo(format!("Cannot get current directory: {error}")))?;
    let safe_path = super::path_ops::safe_download_path(&current_dir, filename)?;

    if let Some(parent) = safe_path.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(&safe_path, content)?;
    Ok(())
}

/// Load bytes directly from the native filesystem.
pub(super) fn load_file(path: &str) -> Result<Vec<u8>, PlatformError> {
    let content = std::fs::read(path)?;
    Ok(content)
}

/// Check native filesystem existence without surfacing inaccessible-path errors.
pub(super) fn file_exists(path: &str) -> bool {
    Path::new(path).exists()
}

/// Build portable file metadata from native filesystem metadata when available.
pub(super) fn file_info(path: &str) -> Result<FileInfo, PlatformError> {
    let path_obj = Path::new(path);
    let mut info = FileInfo::new(path.to_string());

    if path_obj.exists() {
        let metadata = std::fs::metadata(path)?;
        info = info.with_size(metadata.len());
    }

    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::{file_exists, file_info, load_file, save_file};
    use crate::test_support::CurrentDirGuard;

    const ROUNDTRIP_FILE_NAME: &str = "native-file-roundtrip.txt";
    const ROUNDTRIP_CONTENT: &[u8] = b"native file content";
    const MISSING_FILE_NAME: &str = "missing-native-file.txt";

    #[test]
    fn native_file_save_load_exists_and_info_roundtrip() {
        let temp_dir = tempfile::tempdir().expect("tempdir should be created");
        let _guard = CurrentDirGuard::enter(temp_dir.path());

        save_file(ROUNDTRIP_FILE_NAME, ROUNDTRIP_CONTENT).expect("save should succeed");

        assert!(file_exists(ROUNDTRIP_FILE_NAME));
        assert_eq!(
            load_file(ROUNDTRIP_FILE_NAME).expect("load should succeed"),
            ROUNDTRIP_CONTENT
        );

        let info = file_info(ROUNDTRIP_FILE_NAME).expect("file info should load");
        let expected_size_bytes =
            u64::try_from(ROUNDTRIP_CONTENT.len()).expect("test content length should fit in u64");
        assert_eq!(info.size, Some(expected_size_bytes));
    }

    #[test]
    fn native_file_exists_returns_false_for_missing_path() {
        let temp_dir = tempfile::tempdir().expect("tempdir should be created");
        let _guard = CurrentDirGuard::enter(temp_dir.path());

        assert!(!file_exists(MISSING_FILE_NAME));
    }
}
