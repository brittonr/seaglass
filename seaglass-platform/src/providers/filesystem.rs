//! File system provider traits and implementations for dependency injection
//!
//! Imperative shell: file system I/O operations abstracted behind provider traits.

use super::{ProviderError, ProviderResult};
use std::path::Path;
use std::time::Duration;

// Use web_time for WASM compatibility
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};
#[cfg(target_arch = "wasm32")]
use web_time::{SystemTime, UNIX_EPOCH};

/// Read-only filesystem capability.
pub trait FileReadProvider {
    fn read_to_string(&self, path: &str) -> ProviderResult<String>;
    fn exists(&self, path: &str) -> bool;
    fn is_file(&self, path: &str) -> bool;
    fn is_dir(&self, path: &str) -> bool;
    fn read_dir(&self, path: &str) -> ProviderResult<Vec<String>>;
    fn metadata(&self, path: &str) -> ProviderResult<FileMetadata>;
}

/// Explicit facts for writing UTF-8 text through a filesystem provider.
pub struct FileWriteTextRequest<'a> {
    pub path: &'a str,
    pub contents: &'a str,
}

/// Filesystem mutation capability.
pub trait FileWriteProvider {
    fn write(&self, path: &str, contents: &[u8]) -> ProviderResult<()>;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "UTF-8 text writing safely delegates to the required byte-write capability"
        )
    )]
    fn write_string(&self, request: FileWriteTextRequest<'_>) -> ProviderResult<()> {
        self.write(request.path, request.contents.as_bytes())
    }

    fn create_dir_all(&self, path: &str) -> ProviderResult<()>;
    fn remove_file(&self, path: &str) -> ProviderResult<()>;
    fn remove_dir_all(&self, path: &str) -> ProviderResult<()>;
}

/// Complete filesystem adapter composed from read and mutation roles.
pub trait FileSystemProvider: FileReadProvider + FileWriteProvider {}

impl<T> FileSystemProvider for T where T: FileReadProvider + FileWriteProvider {}

/// File metadata information
#[derive(Debug, Clone)]
pub struct FileMetadata {
    pub size_bytes: u64,
    pub is_file: bool,
    pub is_dir: bool,
    pub modified: Option<SystemTime>,
}

/// Production file system provider using std::fs
#[cfg(not(target_arch = "wasm32"))]
pub struct NativeFileSystemProvider;

#[cfg(not(target_arch = "wasm32"))]
impl Default for NativeFileSystemProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl NativeFileSystemProvider {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl FileReadProvider for NativeFileSystemProvider {
    fn read_to_string(&self, path: &str) -> ProviderResult<String> {
        std::fs::read_to_string(path).map_err(|error| {
            ProviderError::FileSystemError(format!("Failed to read file '{path}': {error}"))
        })
    }

    fn exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }

    fn is_file(&self, path: &str) -> bool {
        Path::new(path).is_file()
    }

    fn is_dir(&self, path: &str) -> bool {
        Path::new(path).is_dir()
    }

    fn read_dir(&self, path: &str) -> ProviderResult<Vec<String>> {
        let entries = std::fs::read_dir(path).map_err(|error| {
            ProviderError::FileSystemError(format!("Failed to read directory '{path}': {error}"))
        })?;

        let mut files = Vec::with_capacity(entries.size_hint().0);
        for entry in entries {
            let entry = entry.map_err(|error| {
                ProviderError::FileSystemError(format!("Failed to read directory entry: {error}"))
            })?;

            if let Some(name) = entry.file_name().to_str() {
                files.push(name.to_string());
            }
        }

        files.sort();
        Ok(files)
    }

    fn metadata(&self, path: &str) -> ProviderResult<FileMetadata> {
        let metadata = std::fs::metadata(path).map_err(|error| {
            ProviderError::FileSystemError(format!("Failed to get metadata for '{path}': {error}"))
        })?;

        Ok(FileMetadata {
            size_bytes: metadata.len(),
            is_file: metadata.is_file(),
            is_dir: metadata.is_dir(),
            modified: metadata.modified().ok(),
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl FileWriteProvider for NativeFileSystemProvider {
    fn write(&self, path: &str, contents: &[u8]) -> ProviderResult<()> {
        if let Some(parent) = Path::new(path).parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                ProviderError::FileSystemError(format!(
                    "Failed to create directory '{}': {error}",
                    parent.display()
                ))
            })?;
        }

        std::fs::write(path, contents).map_err(|error| {
            ProviderError::FileSystemError(format!("Failed to write file '{path}': {error}"))
        })
    }

    fn create_dir_all(&self, path: &str) -> ProviderResult<()> {
        std::fs::create_dir_all(path).map_err(|error| {
            ProviderError::FileSystemError(format!("Failed to create directory '{path}': {error}"))
        })
    }

    fn remove_file(&self, path: &str) -> ProviderResult<()> {
        std::fs::remove_file(path).map_err(|error| {
            ProviderError::FileSystemError(format!("Failed to remove file '{path}': {error}"))
        })
    }

    fn remove_dir_all(&self, path: &str) -> ProviderResult<()> {
        std::fs::remove_dir_all(path).map_err(|error| {
            ProviderError::FileSystemError(format!("Failed to remove directory '{path}': {error}"))
        })
    }
}

/// Mock file system provider for testing
pub struct MockFileSystemProvider {
    files: std::collections::HashMap<String, Vec<u8>>,
    directories: std::collections::HashSet<String>,
    should_fail: bool,
    fail_operations: std::collections::HashSet<String>,
    mock_time: SystemTime,
}

impl Default for MockFileSystemProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl MockFileSystemProvider {
    pub fn new() -> Self {
        Self {
            files: std::collections::HashMap::new(),
            directories: std::collections::HashSet::new(),
            should_fail: false,
            fail_operations: std::collections::HashSet::new(),
            mock_time: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        }
    }

    pub fn with_mock_time(mut self, time: SystemTime) -> Self {
        self.mock_time = time;
        self
    }

    pub fn with_failure(mut self) -> Self {
        self.should_fail = true;
        self
    }

    pub fn with_operation_failure(mut self, operation: &str) -> Self {
        self.fail_operations.insert(operation.to_string());
        self
    }

    pub fn with_file(mut self, path: &str, contents: &[u8]) -> Self {
        self.files.insert(path.to_string(), contents.to_vec());

        // Add parent directories
        let path = Path::new(path);
        let mut current = path;
        while let Some(parent) = current.parent() {
            if parent == Path::new("") {
                break;
            }
            self.directories
                .insert(parent.to_string_lossy().to_string());
            current = parent;
        }

        self
    }

    pub fn with_directory(mut self, path: &str) -> Self {
        self.directories.insert(path.to_string());
        self
    }

    /// Access internal files for testing assertions
    pub fn get_files(&self) -> &std::collections::HashMap<String, Vec<u8>> {
        &self.files
    }

    /// Access internal directories for testing assertions
    pub fn get_directories(&self) -> &std::collections::HashSet<String> {
        &self.directories
    }

    fn should_fail_operation(&self, operation: &str) -> bool {
        self.should_fail || self.fail_operations.contains(operation)
    }
}

impl FileReadProvider for MockFileSystemProvider {
    fn read_to_string(&self, path: &str) -> ProviderResult<String> {
        if self.should_fail_operation("read") {
            return Err(ProviderError::FileSystemError(format!(
                "Mock read failure for '{path}'"
            )));
        }

        if let Some(contents) = self.files.get(path) {
            String::from_utf8(contents.clone()).map_err(|error| {
                ProviderError::FileSystemError(format!("Invalid UTF-8 in file '{path}': {error}"))
            })
        } else {
            Err(ProviderError::FileSystemError(format!(
                "File not found: '{path}'"
            )))
        }
    }

    fn exists(&self, path: &str) -> bool {
        if self.should_fail_operation("exists") {
            return false;
        }
        self.files.contains_key(path) || self.directories.contains(path)
    }

    fn is_file(&self, path: &str) -> bool {
        !self.should_fail_operation("is_file") && self.files.contains_key(path)
    }

    fn is_dir(&self, path: &str) -> bool {
        !self.should_fail_operation("is_dir") && self.directories.contains(path)
    }

    fn read_dir(&self, path: &str) -> ProviderResult<Vec<String>> {
        if self.should_fail_operation("read_dir") {
            return Err(ProviderError::FileSystemError(
                "Mock read_dir failure".to_string(),
            ));
        }
        if !self.directories.contains(path) {
            return Err(ProviderError::FileSystemError(format!(
                "Directory not found: '{path}'"
            )));
        }

        let mut entries =
            Vec::with_capacity(self.files.len().saturating_add(self.directories.len()));
        let path_prefix = if path.ends_with('/') {
            path.to_string()
        } else {
            format!("{path}/")
        };
        for file_path in self.files.keys() {
            if file_path.starts_with(&path_prefix) {
                let relative = &file_path[path_prefix.len()..];
                if !relative.contains('/') {
                    entries.push(relative.to_string());
                }
            }
        }
        for directory_path in &self.directories {
            if directory_path.starts_with(&path_prefix) {
                let relative = &directory_path[path_prefix.len()..];
                if !relative.contains('/') && !relative.is_empty() {
                    entries.push(relative.to_string());
                }
            }
        }
        entries.sort();
        Ok(entries)
    }

    fn metadata(&self, path: &str) -> ProviderResult<FileMetadata> {
        if self.should_fail_operation("metadata") {
            return Err(ProviderError::FileSystemError(
                "Mock metadata failure".to_string(),
            ));
        }

        if let Some(contents) = self.files.get(path) {
            let size_bytes = u64::try_from(contents.len()).map_err(|error| {
                ProviderError::FileSystemError(format!("mock file size is out of range: {error}"))
            })?;
            Ok(FileMetadata {
                size_bytes,
                is_file: true,
                is_dir: false,
                modified: Some(self.mock_time),
            })
        } else if self.directories.contains(path) {
            Ok(FileMetadata {
                size_bytes: 0,
                is_file: false,
                is_dir: true,
                modified: Some(self.mock_time),
            })
        } else {
            Err(ProviderError::FileSystemError(format!(
                "Path not found: '{path}'"
            )))
        }
    }
}

impl FileWriteProvider for MockFileSystemProvider {
    fn write(&self, path: &str, _contents: &[u8]) -> ProviderResult<()> {
        if self.should_fail_operation("write") {
            return Err(ProviderError::FileSystemError(format!(
                "Mock write failure for '{path}'"
            )));
        }
        Ok(())
    }

    fn create_dir_all(&self, _path: &str) -> ProviderResult<()> {
        if self.should_fail_operation("create_dir") {
            return Err(ProviderError::FileSystemError(
                "Mock create_dir failure".to_string(),
            ));
        }
        Ok(())
    }

    fn remove_file(&self, _path: &str) -> ProviderResult<()> {
        if self.should_fail_operation("remove_file") {
            return Err(ProviderError::FileSystemError(
                "Mock remove_file failure".to_string(),
            ));
        }
        Ok(())
    }

    fn remove_dir_all(&self, _path: &str) -> ProviderResult<()> {
        if self.should_fail_operation("remove_dir") {
            return Err(ProviderError::FileSystemError(
                "Mock remove_dir failure".to_string(),
            ));
        }
        Ok(())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod native_tests {
    use super::{FileReadProvider, NativeFileSystemProvider};

    #[test]
    fn native_read_dir_returns_lexical_names() {
        let directory = tempfile::tempdir().expect("temp directory should be created");
        let root = directory.path();
        std::fs::write(root.join("zeta.txt"), b"z").expect("zeta fixture should write");
        std::fs::write(root.join("alpha.txt"), b"a").expect("alpha fixture should write");
        std::fs::create_dir(root.join("middle")).expect("middle directory should create");

        let provider = NativeFileSystemProvider::new();
        let names = provider
            .read_dir(root.to_string_lossy().as_ref())
            .expect("directory should list");

        assert_eq!(names.len(), 3);
        assert_eq!(
            names,
            vec![
                "alpha.txt".to_string(),
                "middle".to_string(),
                "zeta.txt".to_string(),
            ]
        );
    }
}
