//! Functional core: error type definitions for file I/O operations
//! Error types used across file I/O modules in seaglass-fileio crate

/// Common file operation errors
#[derive(thiserror::Error, Debug)]
pub enum FileError {
    #[error("Failed to read file: {0}")]
    ReadError(String),

    #[error("Failed to write file: {0}")]
    WriteError(String),

    #[error("File not found: {path}")]
    NotFound { path: String },

    #[error("Invalid file format: {0}")]
    InvalidFormat(String),

    #[error("Permission denied: {path}")]
    PermissionDenied { path: String },

    #[error("Access denied: {path}")]
    AccessDenied { path: String },

    #[error("Unsupported format: {format}")]
    UnsupportedFormat { format: String },

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Invalid path '{path}': {reason}")]
    InvalidPath { path: String, reason: String },

    #[error("IO error at '{path}': {source}")]
    IoError {
        path: String,
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Serialization error: {0}")]
    Serialization(String),
}

/// Common serialization/deserialization errors
#[derive(thiserror::Error, Debug)]
pub enum SerializationError {
    #[error("JSON serialization error: {0}")]
    JsonSerialization(String),

    #[error("JSON deserialization error: {0}")]
    JsonDeserialization(String),

    #[error("TOML serialization error: {0}")]
    TomlSerialization(String),

    #[error("TOML deserialization error: {0}")]
    TomlDeserialization(String),

    #[error("CSV serialization error: {0}")]
    CsvSerialization(String),

    #[error("CSV deserialization error: {0}")]
    CsvDeserialization(String),
}

/// CSV configuration validation errors
#[derive(thiserror::Error, Debug)]
pub enum CsvConfigError {
    #[error("Invalid CSV configuration: {0}")]
    InvalidConfig(String),
}

/// File I/O operation errors combining file and serialization errors
#[derive(thiserror::Error, Debug)]
pub enum FileIoError {
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Serialization(#[from] SerializationError),
}

/// Utility functions for common error transformations
impl FileError {
    /// Create a FileError from std::io::Error
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::foreign_enum_catch_all,
            reason = "all unclassified standard I/O errors use the generic read-error policy"
        )
    )]
    pub fn from_io_error(err: std::io::Error, context: &str) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => Self::NotFound {
                path: context.to_string(),
            },
            std::io::ErrorKind::PermissionDenied => Self::PermissionDenied {
                path: context.to_string(),
            },
            _ => Self::ReadError(format!("{context}: {err}")),
        }
    }
}

impl SerializationError {
    /// Create SerializationError from serde_json::Error
    pub fn from_json_error(err: serde_json::Error, operation: &str) -> Self {
        match operation {
            "serialize" => Self::JsonSerialization(err.to_string()),
            "deserialize" => Self::JsonDeserialization(err.to_string()),
            _ => Self::JsonSerialization(err.to_string()),
        }
    }

    /// Create SerializationError from CSV error
    pub fn from_csv_error(err: impl std::fmt::Display, operation: &str) -> Self {
        match operation {
            "serialize" => Self::CsvSerialization(err.to_string()),
            "deserialize" => Self::CsvDeserialization(err.to_string()),
            _ => Self::CsvSerialization(err.to_string()),
        }
    }
}

/// From implementations for automatic conversion from std errors
impl From<std::io::Error> for FileError {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::foreign_enum_catch_all,
            reason = "all unclassified standard I/O errors use the generic read-error policy"
        )
    )]
    fn from(err: std::io::Error) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => Self::NotFound {
                path: "unknown".to_string(),
            },
            std::io::ErrorKind::PermissionDenied => Self::PermissionDenied {
                path: "unknown".to_string(),
            },
            _ => Self::ReadError(err.to_string()),
        }
    }
}

impl From<serde_json::Error> for SerializationError {
    fn from(err: serde_json::Error) -> Self {
        if err.is_data() {
            Self::JsonDeserialization(err.to_string())
        } else {
            Self::JsonSerialization(err.to_string())
        }
    }
}

/// Error context trait for adding context to errors
pub trait ErrorContext<T> {
    /// Add file context to an error
    fn with_file_context(self, path: &str) -> Result<T, FileError>;
}

impl<T, E> ErrorContext<T> for Result<T, E>
where
    E: std::fmt::Display,
{
    fn with_file_context(self, path: &str) -> Result<T, FileError> {
        self.map_err(|e| FileError::ReadError(format!("Failed to process {path}: {e}")))
    }
}
