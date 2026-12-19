//! Unified file operations service module
//!
//! Imperative shell: file I/O operations for import, export, and processing.

pub mod content {
    pub mod parser {
        pub use crate::services::operations::payload::parser::*;
    }
}
pub mod csv {
    pub mod config {
        pub use crate::services::operations::csv::options::*;
    }
    pub mod options;
}
pub mod payload {
    pub mod parser;
}
pub mod sink;
pub mod source;

pub mod export {
    pub use crate::services::operations::sink::*;
}

pub mod import {
    pub use crate::services::operations::source::*;
}

pub mod content_parser {
    pub use crate::services::operations::payload::parser::*;
}

pub mod csv_config {
    pub use crate::services::operations::csv::options::*;
    pub use crate::services::operations::CsvProcessingConfig;
}

// Re-export main services
pub use sink::FileExportService;
pub use source::FileImportService;

// Re-export commonly used types
pub type CsvProcessingConfig = csv::options::ProcessingConfig;
pub use source::{FileImportError, FileInfo};

// Type alias for backwards compatibility
pub type FileOperationsService = FileService;

// Additional backward compatibility aliases
pub type FileProcessingService = FileService;
pub type FileProcessingError = FileOperationError;
use polars::prelude::*;

/// Unified file operations domain errors
#[derive(thiserror::Error, Debug)]
pub enum FileOperationError {
    #[error("Import error: {0}")]
    Import(String),

    #[error("Export error: {0}")]
    Export(String),

    #[error("Processing error: {0}")]
    Processing(String),

    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("File access error: {0}")]
    FileAccess(String),

    #[error("Serialization error: {0}")]
    Serialization(String),
}

/// Re-export FileFormat from utils for convenience
pub use crate::file::formats::FileFormat;

/// Main file operations facade service that coordinates all file operations
///
/// This service provides a unified interface to all file functionality,
/// replacing the previous pattern of importing multiple file services.
pub struct FileService {
    import: FileImportService,
    export: FileExportService,
}

impl FileService {
    /// Create a new file operations service with default configurations
    pub fn new() -> Self {
        Self {
            import: FileImportService::new(),
            export: FileExportService::new(),
        }
    }

    /// Import a file and return a DataFrame
    pub async fn import_file(
        &self,
        file_path: &str,
        format: Option<FileFormat>,
    ) -> Result<DataFrame, FileOperationError> {
        self.import
            .import_file(file_path, format)
            .await
            .map_err(|e| FileOperationError::Import(e.to_string()))
    }

    /// Export a DataFrame to a file
    pub async fn export_dataframe(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
        format: FileFormat,
    ) -> Result<seaglass_platform_core::download::payload::Exported<()>, FileOperationError> {
        self.export
            .export_dataframe(dataframe, file_path, format)
            .await
            .map_err(|e| FileOperationError::Export(e.to_string()))
    }

    /// Get access to import functionality
    pub fn import(&self) -> &FileImportService {
        &self.import
    }

    /// Get access to export functionality
    pub fn export(&self) -> &FileExportService {
        &self.export
    }

    /// Detect file format from file path
    pub fn detect_format(&self, file_path: &str) -> Result<FileFormat, FileOperationError> {
        let extension = std::path::Path::new(file_path)
            .extension()
            .and_then(|ext| ext.to_str())
            .ok_or_else(|| {
                FileOperationError::UnsupportedFormat("No file extension found".to_string())
            })?;

        FileFormat::from_extension(extension)
            .map_err(|e| FileOperationError::UnsupportedFormat(e.to_string()))
    }
}

impl Default for FileOperationsService {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of file processing operations
#[derive(Debug, Clone)]
pub struct ProcessingResult {
    pub file_path: String,
    pub format: FileFormat,
    pub size_bytes: u64,
    pub rows: Option<usize>,
    pub columns: Option<usize>,
    pub processing_time_ms: u64,
    pub metadata: std::collections::HashMap<String, String>,
}
