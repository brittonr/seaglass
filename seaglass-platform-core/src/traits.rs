//! Platform abstraction traits
//!
//! Defines the interfaces that platform-specific implementations must provide

/// File operations trait for platform-specific file handling
pub trait FileOperations {
    /// Save data to a file using platform-appropriate method
    /// - WASM: Triggers browser download
    /// - Native: Writes to filesystem
    fn save_file(&self, filename: &str, content: &[u8]) -> Result<(), crate::PlatformError>;

    /// Load data from a file
    /// - WASM: Not typically supported (files come from user uploads)
    /// - Native: Reads from filesystem
    fn load_file(&self, path: &str) -> Result<Vec<u8>, crate::PlatformError>;

    /// Check if a file exists
    fn file_exists(&self, path: &str) -> bool;

    /// Get file extension and format information
    fn get_file_info(&self, path: &str) -> Result<FileInfo, crate::PlatformError>;
}

/// Explicit facts for one structured storage write.
pub struct StorageWriteRequest<'a> {
    pub key: &'a str,
    pub data: &'a str,
}

/// Storage operations trait for persistent data
pub trait StorageOperations {
    /// Store structured data with a key (uses JSON serialization)
    fn store_data_json(&self, request: StorageWriteRequest<'_>)
        -> Result<(), crate::PlatformError>;

    /// Retrieve structured data by key (returns JSON string)
    fn retrieve_data_json(&self, key: &str) -> Result<Option<String>, crate::PlatformError>;

    /// Remove data by key
    fn remove_data(&self, key: &str) -> Result<(), crate::PlatformError>;

    /// Check if data exists for a key
    fn has_data(&self, key: &str) -> bool;

    /// Get all stored keys (for cleanup/debugging)
    fn list_keys(&self) -> Result<Vec<String>, crate::PlatformError>;

    /// Clear all stored data
    fn clear_all(&self) -> Result<(), crate::PlatformError>;

    /// Get storage usage information
    fn get_storage_info(&self) -> Result<StorageInfo, crate::PlatformError>;
}

/// Clipboard text dispatch capability for platform-specific shell adapters.
pub trait ClipboardTextWriter {
    /// Dispatch a text copy request through the active platform.
    fn dispatch_write_text(&self, content: &str) -> Result<(), crate::PlatformError>;
}

/// Dispatch clipboard text through an explicit writer port.
pub fn write_clipboard_text(
    writer: &impl ClipboardTextWriter,
    content: &str,
) -> Result<(), crate::PlatformError> {
    writer.dispatch_write_text(content)
}

/// Memory operations trait for platform-specific memory management
pub trait MemoryOperations {
    /// Get the memory limit for the current platform
    fn get_memory_limit(&self) -> u64;

    /// Get current memory usage (if available)
    fn get_memory_usage(&self) -> Option<usize>;

    /// Check if we're approaching memory limits
    fn is_memory_pressure(&self) -> bool;

    /// Suggest memory cleanup actions
    fn suggest_cleanup(&self) -> Vec<String>;
}

/// Main platform adapter trait that combines all operations
pub trait PlatformAdapter: FileOperations + StorageOperations + MemoryOperations {
    // Removed associated type to make trait dyn-compatible
}

/// File information structure
#[derive(Debug, Clone)]
pub struct FileInfo {
    pub name: String,
    pub extension: Option<String>,
    pub size: Option<u64>,
    pub mime_type: Option<String>,
}

/// Storage information structure
#[derive(Debug, Clone)]
pub struct StorageInfo {
    pub used_bytes: u64,
    pub available_bytes: Option<u64>,
    pub total_keys: usize,
    pub platform_specific: PlatformStorageInfo,
}

/// Platform-specific storage information
#[derive(Debug, Clone)]
pub enum PlatformStorageInfo {
    /// WASM localStorage information
    Wasm {
        quota_exceeded: bool,
        estimated_usage: u64,
    },
    /// Native filesystem information
    Native {
        storage_path: String,
        disk_free: u64,
    },
}

impl FileInfo {
    pub fn new(name: String) -> Self {
        let extension = std::path::Path::new(&name)
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_lowercase());

        let mime_type = extension
            .as_ref()
            .map(|ext| match ext.as_str() {
                "csv" => "text/csv",
                "json" => "application/json",
                "html" => "text/html",
                "xml" => "application/xml",
                "toml" => "application/toml",
                "yaml" | "yml" => "application/yaml",
                "txt" => "text/plain",
                _ => "application/octet-stream",
            })
            .map(|s| s.to_string());

        Self {
            name,
            extension,
            size: None,
            mime_type,
        }
    }

    pub fn with_size(mut self, size_bytes: u64) -> Self {
        self.size = Some(size_bytes);
        self
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    const CSV_FILE_NAME: &str = "Report.CSV";
    const CSV_EXTENSION: &str = "csv";
    const CSV_MIME_TYPE: &str = "text/csv";
    const UNKNOWN_FILE_NAME: &str = "archive.custom";
    const OCTET_STREAM_MIME_TYPE: &str = "application/octet-stream";
    const FILE_SIZE_BYTES: u64 = 42;
    const CLIPBOARD_TEXT: &str = "copy me";
    const CLIPBOARD_FAILURE: &str = "clipboard unavailable";

    #[test]
    fn clipboard_writer_port_dispatches_text_with_fake_adapter() {
        let writer = FakeClipboardWriter::default();

        super::write_clipboard_text(&writer, CLIPBOARD_TEXT).expect("clipboard write should work");

        assert_eq!(writer.last_text.borrow().as_deref(), Some(CLIPBOARD_TEXT));
    }

    #[test]
    fn clipboard_writer_port_surfaces_unavailable_fake_adapter() {
        let writer = FakeClipboardWriter {
            fail: true,
            ..FakeClipboardWriter::default()
        };

        let error = super::write_clipboard_text(&writer, CLIPBOARD_TEXT)
            .expect_err("unavailable clipboard should fail");

        assert!(matches!(
            error,
            crate::PlatformError::UnsupportedPlatform(message)
                if message.contains(CLIPBOARD_FAILURE)
        ));
    }

    #[derive(Default)]
    struct FakeClipboardWriter {
        last_text: RefCell<Option<String>>,
        fail: bool,
    }

    impl super::ClipboardTextWriter for FakeClipboardWriter {
        fn dispatch_write_text(&self, content: &str) -> Result<(), crate::PlatformError> {
            if self.fail {
                return Err(crate::PlatformError::UnsupportedPlatform(
                    CLIPBOARD_FAILURE.to_string(),
                ));
            }
            self.last_text.borrow_mut().replace(content.to_string());
            Ok(())
        }
    }

    #[test]
    fn file_info_derives_lowercase_extension_and_mime_type() {
        let info = super::FileInfo::new(CSV_FILE_NAME.to_string());

        assert_eq!(info.name, CSV_FILE_NAME);
        assert_eq!(info.extension.as_deref(), Some(CSV_EXTENSION));
        assert_eq!(info.mime_type.as_deref(), Some(CSV_MIME_TYPE));
        assert_eq!(info.size, None);
    }

    #[test]
    fn file_info_uses_octet_stream_for_unknown_extension() {
        let info = super::FileInfo::new(UNKNOWN_FILE_NAME.to_string()).with_size(FILE_SIZE_BYTES);

        assert_eq!(info.mime_type.as_deref(), Some(OCTET_STREAM_MIME_TYPE));
        assert_eq!(info.size, Some(FILE_SIZE_BYTES));
    }

    #[test]
    fn file_info_without_extension_has_no_mime_type() {
        let info = super::FileInfo::new("README".to_string());

        assert_eq!(info.extension, None);
        assert_eq!(info.mime_type, None);
    }

    #[test]
    fn unsupported_file_load_reports_platform_error() {
        let adapter = UnsupportedFileAdapter;
        let error = super::FileOperations::load_file(&adapter, "browser-only")
            .expect_err("unsupported load must fail");

        assert!(matches!(
            error,
            crate::PlatformError::UnsupportedPlatform(message) if message.contains("unsupported")
        ));
    }

    #[test]
    fn unsupported_file_existence_check_fails_closed() {
        let adapter = UnsupportedFileAdapter;

        assert!(!super::FileOperations::file_exists(
            &adapter,
            "browser-only"
        ));
    }

    struct UnsupportedFileAdapter;

    impl super::FileOperations for UnsupportedFileAdapter {
        fn save_file(&self, _filename: &str, _content: &[u8]) -> Result<(), crate::PlatformError> {
            Err(crate::PlatformError::UnsupportedPlatform(
                "unsupported save".to_string(),
            ))
        }

        fn load_file(&self, _path: &str) -> Result<Vec<u8>, crate::PlatformError> {
            Err(crate::PlatformError::UnsupportedPlatform(
                "unsupported load".to_string(),
            ))
        }

        fn file_exists(&self, _path: &str) -> bool {
            false
        }

        fn get_file_info(&self, path: &str) -> Result<super::FileInfo, crate::PlatformError> {
            Ok(super::FileInfo::new(path.to_string()))
        }
    }
}
