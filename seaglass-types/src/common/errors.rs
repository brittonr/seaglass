//! Common error type definitions shared across the Seaglass workspace.
//!
//! Pure error types with no I/O or business logic dependencies.

use thiserror::Error;

// Re-export TransformationError from this crate's errors module
pub use crate::errors::TransformationError;

/// Common validation errors
#[derive(Error, Debug)]
pub enum FieldValidationError {
    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Missing required field: {0}")]
    MissingRequiredField(String),

    #[error("Invalid format: {0}")]
    InvalidFormat(String),

    #[error("Value out of range: {0}")]
    OutOfRange(String),

    #[error("Pattern mismatch: {0}")]
    PatternMismatch(String),

    #[error("Duplicate value: {0}")]
    Duplicate(String),
}

/// Common network/HTTP errors
#[derive(Error, Debug)]
pub enum NetworkError {
    #[error("HTTP request failed: {0}")]
    HttpRequest(String),

    #[error("Connection timeout: {0}")]
    Timeout(String),

    #[error("Network unreachable: {0}")]
    Unreachable(String),

    #[error("Invalid URL: {0}")]
    InvalidUrl(String),
}

/// Common data processing errors
#[derive(Error, Debug)]
pub enum DataError {
    #[error("Data parsing error: {0}")]
    ParseError(String),

    #[error("Data transformation error: {0}")]
    TransformationError(String),

    #[error("Data validation error: {0}")]
    ValidationError(String),

    #[error("Empty dataset: {0}")]
    EmptyDataset(String),

    #[error("Column not found: {0}")]
    ColumnNotFound(String),

    #[error("Type mismatch: {0}")]
    TypeMismatch(String),
}

/// Common pipeline-specific errors
#[derive(Error, Debug)]
pub enum PipelineError {
    #[error("Node '{id}' not found")]
    NodeNotFound { id: String },

    #[error("Circular dependency detected")]
    CircularDependency,

    #[error("Cache operation failed: {0}")]
    CacheError(String),

    #[error("Execution failed at node '{node}': {reason}")]
    ExecutionError { node: String, reason: String },

    #[error("Invalid pipeline configuration: {0}")]
    InvalidConfiguration(String),

    #[error("Pipeline validation failed: {0}")]
    ValidationFailed(String),

    #[error("Memory limit exceeded: {0}")]
    MemoryLimitExceeded(String),
}

/// Common configuration errors
#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("Missing configuration: {0}")]
    MissingConfig(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Configuration parse error: {0}")]
    ParseError(String),

    #[error("Environment variable not set: {0}")]
    EnvVarNotSet(String),
}

/// Common service operation errors
#[derive(Error, Debug)]
pub enum ServiceError {
    #[error("Service unavailable: {0}")]
    Unavailable(String),

    #[error("Service timeout: {0}")]
    Timeout(String),

    #[error("Service initialization failed: {0}")]
    InitializationFailed(String),

    #[error("Resource not found: {0}")]
    ResourceNotFound(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Operation not supported: {0}")]
    NotSupported(String),

    #[error("State management error: {0}")]
    StateManagement(String),

    #[error("Transformation error: {0}")]
    Transformation(String),
}

/// A comprehensive error type that can wrap common error categories
#[derive(Error, Debug)]
pub enum CommonError {
    #[error("File error: {0}")]
    File(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Validation error: {0}")]
    Validation(#[from] FieldValidationError),

    #[error("Network error: {0}")]
    Network(#[from] NetworkError),

    #[error("Data error: {0}")]
    Data(#[from] DataError),

    #[error("Transformation error: {0}")]
    Transformation(#[from] TransformationError),

    #[error("Pipeline error: {0}")]
    Pipeline(#[from] PipelineError),

    #[error("Configuration error: {0}")]
    Config(#[from] ConfigError),

    #[error("Service error: {0}")]
    Service(#[from] ServiceError),

    #[error("Generic error: {0}")]
    Generic(String),
}

impl From<String> for CommonError {
    fn from(err: String) -> Self {
        Self::Generic(err)
    }
}

impl FieldValidationError {
    pub fn missing_field(field_name: &str) -> Self {
        Self::MissingRequiredField(field_name.to_string())
    }

    pub fn invalid_format(value: &str, expected_format: &str) -> Self {
        Self::InvalidFormat(format!("Expected '{expected_format}', got '{value}'"))
    }

    pub fn out_of_range(
        value: impl std::fmt::Display,
        min: impl std::fmt::Display,
        max: impl std::fmt::Display,
    ) -> Self {
        Self::OutOfRange(format!("Value '{value}' not in range [{min}, {max}]"))
    }
}

impl DataError {
    pub fn column_not_found(column_name: &str) -> Self {
        Self::ColumnNotFound(column_name.to_string())
    }

    pub fn type_mismatch(expected: &str, actual: &str) -> Self {
        Self::TypeMismatch(format!("Expected type '{expected}', found '{actual}'"))
    }

    pub fn empty_dataset(context: &str) -> Self {
        Self::EmptyDataset(format!("No data available: {context}"))
    }
}

impl ServiceError {
    pub fn resource_not_found(resource_type: &str, identifier: &str) -> Self {
        Self::ResourceNotFound(format!("{resource_type} '{identifier}' not found"))
    }
}

/// Standard result type using CommonError
pub type CommonResult<T> = Result<T, CommonError>;

/// Standard result types for specific domains
pub type TransformationResult<T> = Result<T, TransformationError>;
pub type PipelineResult<T> = Result<T, PipelineError>;

/// Extension trait for easy migration from String-based errors
pub trait StringErrorConversion<T> {
    fn into_common_result(self) -> CommonResult<T>;
    fn into_transformation_result(self) -> TransformationResult<T>;
    fn into_pipeline_result(self) -> PipelineResult<T>;
}

impl<T> StringErrorConversion<T> for Result<T, String> {
    fn into_common_result(self) -> CommonResult<T> {
        self.map_err(CommonError::Generic)
    }

    fn into_transformation_result(self) -> TransformationResult<T> {
        self.map_err(TransformationError::ExpressionError)
    }

    fn into_pipeline_result(self) -> PipelineResult<T> {
        self.map_err(PipelineError::InvalidConfiguration)
    }
}

/// Helper trait for converting errors with context
pub trait ErrorContext<T> {
    fn with_validation_context(self, field: &str) -> Result<T, FieldValidationError>;
    fn with_data_context(self, operation: &str) -> Result<T, DataError>;
}

impl<T, E> ErrorContext<T> for Result<T, E>
where
    E: std::fmt::Display,
{
    fn with_validation_context(self, field: &str) -> Result<T, FieldValidationError> {
        self.map_err(|e| FieldValidationError::InvalidInput(format!("{field}: {e}")))
    }

    fn with_data_context(self, operation: &str) -> Result<T, DataError> {
        self.map_err(|e| DataError::TransformationError(format!("Failed to {operation}: {e}")))
    }
}
