//! Imperative shell: file read/write operations
//! Common file I/O utilities
//!
//! This module provides centralized file I/O operations with consistent error handling.
//! These patterns are repeated across 8+ files in the codebase and can be consolidated
//! here to improve maintainability and reduce duplication.

/// Read a text file with proper error handling
pub fn read_text_file<P: AsRef<std::path::Path>>(
    path: P,
) -> Result<String, crate::errors::FileError> {
    let path_str = path.as_ref().display().to_string();
    std::fs::read_to_string(&path)
        .map_err(|err| crate::errors::FileError::from_io_error(err, &path_str))
}

/// Write text to a file with proper error handling
pub fn write_text_file<P: AsRef<std::path::Path>>(
    path: P,
    content: &str,
) -> Result<(), crate::errors::FileError> {
    let path_str = path.as_ref().display().to_string();

    // Create parent directories if they don't exist
    if let Some(parent) = path.as_ref().parent() {
        std::fs::create_dir_all(parent).map_err(|err| {
            crate::errors::FileError::WriteError(format!(
                "Failed to create directories for {path_str}: {err}"
            ))
        })?;
    }

    std::fs::write(&path, content).map_err(|err| {
        crate::errors::FileError::WriteError(format!("Failed to write {path_str}: {err}"))
    })
}

/// Read and deserialize a JSON file
pub fn read_json_file<P: AsRef<std::path::Path>, T: for<'de> serde::Deserialize<'de>>(
    path: P,
) -> Result<T, crate::errors::FileIoError> {
    let content = read_text_file(&path)?;
    serde_json::from_str(&content).map_err(|err| {
        crate::errors::SerializationError::from_json_error(err, "deserialize").into()
    })
}

/// serde::Serialize and write a JSON file
pub fn write_json_file<P: AsRef<std::path::Path>, T: serde::Serialize>(
    path: P,
    data: &T,
) -> Result<(), crate::errors::FileIoError> {
    let content = serde_json::to_string_pretty(data)
        .map_err(|err| crate::errors::SerializationError::from_json_error(err, "serialize"))?;
    write_text_file(path, &content)?;
    Ok(())
}

/// Check if a file exists
pub fn file_exists<P: AsRef<std::path::Path>>(path: P) -> bool {
    path.as_ref().exists()
}

/// Get file extension in lowercase
pub fn get_file_extension<P: AsRef<std::path::Path>>(
    path: P,
) -> Result<String, crate::errors::FileError> {
    path.as_ref()
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_lowercase())
        .ok_or_else(|| {
            crate::errors::FileError::InvalidFormat("No file extension found".to_string())
        })
}

/// Copy a file with error handling
pub fn copy_file<P: AsRef<std::path::Path>>(
    from: P,
    to: P,
) -> Result<(), crate::errors::FileError> {
    let from_str = from.as_ref().display().to_string();
    let to_str = to.as_ref().display().to_string();

    // Create parent directories for destination if they don't exist
    if let Some(parent) = to.as_ref().parent() {
        std::fs::create_dir_all(parent).map_err(|err| {
            crate::errors::FileError::WriteError(format!(
                "Failed to create directories for {to_str}: {err}"
            ))
        })?;
    }

    std::fs::copy(&from, &to).map_err(|err| {
        crate::errors::FileError::WriteError(format!(
            "Failed to copy {from_str} to {to_str}: {err}"
        ))
    })?;

    Ok(())
}

/// Functional core: compute the backup file path from a source path and formatted timestamp.
pub fn backup_path_at<P: AsRef<std::path::Path>>(path: P, timestamp: &str) -> String {
    let path_ref = path.as_ref();
    if let Some(extension) = path_ref.extension().and_then(|ext| ext.to_str()) {
        format!(
            "{}.backup.{}.{}",
            path_ref.with_extension("").display(),
            timestamp,
            extension
        )
    } else {
        format!("{}.backup.{}", path_ref.display(), timestamp)
    }
}

/// Create an exclusive backup with an explicit formatted timestamp string.
///
/// Occupied backup paths, including symlinks, are errors. Source permissions
/// are preserved; parent-directory traversal remains path-based.
pub fn create_backup_at<P: AsRef<std::path::Path>>(
    path: P,
    timestamp: &str,
) -> Result<String, crate::errors::FileError> {
    let path = path.as_ref();
    let backup_path = backup_path_at(path, timestamp);
    let backup_error = |error: std::io::Error| {
        crate::errors::FileError::WriteError(format!(
            "Failed to back up {} to {backup_path}: {error}",
            path.display()
        ))
    };
    let mut source = std::fs::File::open(path).map_err(backup_error)?;
    let metadata = source.metadata().map_err(backup_error)?;
    if !metadata.is_file() {
        return Err(crate::errors::FileError::WriteError(format!(
            "Backup source '{}' must be a regular file",
            path.display()
        )));
    }

    let permissions = metadata.permissions();
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(permissions.mode());
    }
    let mut backup = options.open(&backup_path).map_err(backup_error)?;
    let copy_result =
        std::io::copy(&mut source, &mut backup).and_then(|_| backup.set_permissions(permissions));
    if let Err(error) = copy_result {
        drop(backup);
        if let Err(cleanup_error) = std::fs::remove_file(&backup_path) {
            tracing::error!("Failed to remove incomplete backup '{backup_path}': {cleanup_error}");
        }
        return Err(backup_error(error));
    }
    Ok(backup_path)
}

/// Remove a file with proper error handling
pub fn remove_file<P: AsRef<std::path::Path>>(path: P) -> Result<(), crate::errors::FileError> {
    let path_str = path.as_ref().display().to_string();
    std::fs::remove_file(&path).map_err(|err| {
        crate::errors::FileError::WriteError(format!("Failed to remove {path_str}: {err}"))
    })
}

/// Create directories with proper error handling
pub fn create_directories<P: AsRef<std::path::Path>>(
    path: P,
) -> Result<(), crate::errors::FileError> {
    let path_str = path.as_ref().display().to_string();
    std::fs::create_dir_all(&path).map_err(|err| {
        crate::errors::FileError::WriteError(format!(
            "Failed to create directories {path_str}: {err}"
        ))
    })
}

/// Read binary file
pub fn read_binary_file<P: AsRef<std::path::Path>>(
    path: P,
) -> Result<Vec<u8>, crate::errors::FileError> {
    let path_str = path.as_ref().display().to_string();
    std::fs::read(&path).map_err(|err| crate::errors::FileError::from_io_error(err, &path_str))
}

/// Write binary file
pub fn write_binary_file<P: AsRef<std::path::Path>>(
    path: P,
    data: &[u8],
) -> Result<(), crate::errors::FileError> {
    let path_str = path.as_ref().display().to_string();

    // Create parent directories if they don't exist
    if let Some(parent) = path.as_ref().parent() {
        create_directories(parent)?;
    }

    std::fs::write(&path, data).map_err(|err| {
        crate::errors::FileError::WriteError(format!(
            "Failed to write binary file {path_str}: {err}"
        ))
    })
}

/// Safe file operations that create backups before overwriting
pub struct SafeFileWriter<P: AsRef<std::path::Path>> {
    path: P,
    backup_path: Option<String>,
}

impl<P: AsRef<std::path::Path>> SafeFileWriter<P> {
    /// Create a new safe file writer
    pub fn new(path: P) -> Self {
        Self {
            path,
            backup_path: None,
        }
    }

    /// Create an exclusive backup before writing with an explicit timestamp.
    /// An occupied backup path is an error; the guarded write must not proceed.
    pub fn with_backup_at(mut self, timestamp: &str) -> Result<Self, crate::errors::FileError> {
        if file_exists(&self.path) {
            let backup_path = create_backup_at(&self.path, timestamp)?;
            self.backup_path = Some(backup_path);
        }
        Ok(self)
    }

    /// Write text content safely
    pub fn write_text(self, content: &str) -> Result<(), crate::errors::FileError> {
        write_text_file(&self.path, content)
    }

    /// Write JSON content safely
    pub fn write_json<T: serde::Serialize>(
        self,
        data: &T,
    ) -> Result<(), crate::errors::FileIoError> {
        write_json_file(&self.path, data)
    }

    /// Get the backup path if one was created
    pub fn backup_path(&self) -> Option<&str> {
        self.backup_path.as_deref()
    }
}
