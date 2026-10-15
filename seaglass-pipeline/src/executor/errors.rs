use std::path::PathBuf;

use thiserror::Error;

use super::audit_receipt;

/// Executor error types.
#[derive(Error, Debug)]
pub enum ExecutorError {
    #[error("Cache operation failed: {0}")]
    CacheError(String),

    #[error("Pipeline execution failed: {0}")]
    PipelineExecution(String),

    #[error("Data loading failed: {0}")]
    DataLoading(String),

    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("Input/Output error: {0}")]
    IoError(String),

    #[error("Node dependency error: {0}")]
    NodeDependency(String),

    #[error("Transformation failed: {0}")]
    TransformationFailed(String),

    #[error("Validation failed: {0}")]
    ValidationFailed(String),

    #[error("Cycle detected in pipeline graph")]
    CyclicDependency,

    #[error("Configuration error: {0}")]
    Configuration(String),

    #[error("Boundary violation: {0}")]
    BoundaryViolation(String),

    #[error("Type inference error: {0}")]
    TypeInference(#[from] crate::type_inference::TypeInferenceError),

    #[error("Schema error: {0}")]
    Schema(#[from] crate::schema::SchemaError),

    #[error("Data access error: {0}")]
    DataAccess(String),

    #[error("Synchronization error (lock poisoned): {0}")]
    LockPoisoned(String),

    #[error("Missing required output: {0}")]
    MissingOutput(String),

    #[error("Polars error: {0}")]
    Polars(#[from] polars::prelude::PolarsError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Unsupported feature: {0}")]
    UnsupportedFeature(String),

    #[error("Memory budget exceeded: requested {requested_bytes} bytes, limit {limit_bytes} bytes")]
    MemoryBudgetExceeded {
        requested_bytes: u64,
        limit_bytes: u64,
    },

    #[error("Output path '{path}' rejected by policy: {reason}")]
    OutputPathRejected { path: PathBuf, reason: String },

    #[error("Input path '{path}' is outside approved roots: {approved_roots:?}")]
    PathNotApproved {
        path: PathBuf,
        approved_roots: Vec<PathBuf>,
    },

    #[error(
        "Whole-file read limit exceeded for '{path}': {size_bytes} bytes > {limit_bytes} bytes"
    )]
    WholeFileReadLimitExceeded {
        path: PathBuf,
        size_bytes: u64,
        limit_bytes: u64,
    },

    #[error(
        "Aggregate input read limit exceeded at '{path}': {aggregate_size_bytes} bytes > {limit_bytes} bytes"
    )]
    AggregateInputReadLimitExceeded {
        path: PathBuf,
        aggregate_size_bytes: u64,
        limit_bytes: u64,
    },

    #[error(
        "Input schema mismatch in '{path}' at column '{column}': expected {expected}, found {actual}"
    )]
    InputSchemaMismatch {
        path: PathBuf,
        column: String,
        expected: String,
        actual: String,
    },

    #[error(
        "Aggregate input row count exceeded at '{path}': {requested_rows} rows > {limit_rows} rows"
    )]
    AggregateInputRowLimitExceeded {
        path: PathBuf,
        requested_rows: u128,
        limit_rows: u128,
    },

    #[error("Unsupported validation policy field '{field}': {reason}")]
    UnsupportedValidationPolicy { field: String, reason: String },

    #[error("Invalid state: {0}")]
    InvalidState(String),
}

impl From<audit_receipt::AuditReceiptError> for ExecutorError {
    fn from(error: audit_receipt::AuditReceiptError) -> Self {
        Self::Configuration(error.to_string())
    }
}

/// Error returned by execution paths that either produced a failure receipt or failed while building it.
#[derive(Debug, Error)]
pub enum ExecutionFailureReceiptError {
    #[error("executor failed with receipt: {0:?}")]
    Failure(Box<audit_receipt::ExecutionFailure>),
    #[error("execution receipt construction failed: {0}")]
    ReceiptConstruction(ExecutorError),
}

impl From<ExecutionFailureReceiptError> for ExecutorError {
    fn from(error: ExecutionFailureReceiptError) -> Self {
        match error {
            ExecutionFailureReceiptError::Failure(failure) => {
                Self::PipelineExecution(failure.error)
            }
            ExecutionFailureReceiptError::ReceiptConstruction(error) => error,
        }
    }
}

impl PartialEq for ExecutorError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::CacheError(a), Self::CacheError(b)) => a == b,
            (Self::PipelineExecution(a), Self::PipelineExecution(b)) => a == b,
            (Self::DataLoading(a), Self::DataLoading(b)) => a == b,
            (Self::UnsupportedFormat(a), Self::UnsupportedFormat(b)) => a == b,
            (Self::IoError(a), Self::IoError(b)) => a == b,
            (Self::NodeDependency(a), Self::NodeDependency(b)) => a == b,
            (Self::TransformationFailed(a), Self::TransformationFailed(b)) => a == b,
            (Self::ValidationFailed(a), Self::ValidationFailed(b)) => a == b,
            (Self::CyclicDependency, Self::CyclicDependency) => true,
            (Self::Configuration(a), Self::Configuration(b)) => a == b,
            (Self::BoundaryViolation(a), Self::BoundaryViolation(b)) => a == b,
            (Self::DataAccess(a), Self::DataAccess(b)) => a == b,
            (Self::LockPoisoned(a), Self::LockPoisoned(b)) => a == b,
            (Self::MissingOutput(a), Self::MissingOutput(b)) => a == b,
            (Self::UnsupportedFeature(a), Self::UnsupportedFeature(b)) => a == b,
            (
                Self::OutputPathRejected {
                    path: ap,
                    reason: ar,
                },
                Self::OutputPathRejected {
                    path: bp,
                    reason: br,
                },
            ) => ap == bp && ar == br,
            (
                Self::MemoryBudgetExceeded {
                    requested_bytes: a_requested,
                    limit_bytes: a_limit,
                },
                Self::MemoryBudgetExceeded {
                    requested_bytes: b_requested,
                    limit_bytes: b_limit,
                },
            ) => a_requested == b_requested && a_limit == b_limit,
            (
                Self::PathNotApproved {
                    path: a_path,
                    approved_roots: a_roots,
                },
                Self::PathNotApproved {
                    path: b_path,
                    approved_roots: b_roots,
                },
            ) => a_path == b_path && a_roots == b_roots,
            (
                Self::WholeFileReadLimitExceeded {
                    path: a_path,
                    size_bytes: a_size,
                    limit_bytes: a_limit,
                },
                Self::WholeFileReadLimitExceeded {
                    path: b_path,
                    size_bytes: b_size,
                    limit_bytes: b_limit,
                },
            ) => a_path == b_path && a_size == b_size && a_limit == b_limit,
            (
                Self::AggregateInputReadLimitExceeded {
                    path: a_path,
                    aggregate_size_bytes: a_size,
                    limit_bytes: a_limit,
                },
                Self::AggregateInputReadLimitExceeded {
                    path: b_path,
                    aggregate_size_bytes: b_size,
                    limit_bytes: b_limit,
                },
            ) => a_path == b_path && a_size == b_size && a_limit == b_limit,
            (
                Self::InputSchemaMismatch {
                    path: a_path,
                    column: a_column,
                    expected: a_expected,
                    actual: a_actual,
                },
                Self::InputSchemaMismatch {
                    path: b_path,
                    column: b_column,
                    expected: b_expected,
                    actual: b_actual,
                },
            ) => {
                a_path == b_path
                    && a_column == b_column
                    && a_expected == b_expected
                    && a_actual == b_actual
            }
            (
                Self::AggregateInputRowLimitExceeded {
                    path: a_path,
                    requested_rows: a_rows,
                    limit_rows: a_limit,
                },
                Self::AggregateInputRowLimitExceeded {
                    path: b_path,
                    requested_rows: b_rows,
                    limit_rows: b_limit,
                },
            ) => a_path == b_path && a_rows == b_rows && a_limit == b_limit,
            (
                Self::UnsupportedValidationPolicy {
                    field: a_field,
                    reason: a_reason,
                },
                Self::UnsupportedValidationPolicy {
                    field: b_field,
                    reason: b_reason,
                },
            ) => a_field == b_field && a_reason == b_reason,
            (Self::InvalidState(a), Self::InvalidState(b)) => a == b,
            _ => false,
        }
    }
}
