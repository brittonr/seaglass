//! Dependency injection providers for improved testability
//!
//! Imperative shell: provider traits abstract I/O (cache, storage, filesystem)
//! behind interfaces for testability.
//!
//! This module contains provider traits and implementations that enable
//! dependency injection throughout the Seaglass application. This improves
//! testability by allowing mock implementations to be injected during testing.

pub mod filesystem;
pub mod storage;

/// Common result type for provider operations
pub type ProviderResult<T> = Result<T, ProviderError>;

/// Errors that can occur in provider operations
#[derive(thiserror::Error, Debug)]
pub enum ProviderError {
    #[error("Cache operation failed: {0}")]
    CacheError(String),

    #[error("Storage operation failed: {0}")]
    StorageError(String),

    #[error("File system operation failed: {0}")]
    FileSystemError(String),

    #[error("Provider not available: {0}")]
    ProviderNotAvailable(String),

    #[error("Configuration error: {0}")]
    ConfigurationError(String),
}
