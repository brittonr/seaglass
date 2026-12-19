use std::path::{Path, PathBuf};

use thiserror::Error;

use super::audit_receipt;

/// Start of the logical-plan dump Polars appends to lazy-frame errors.
const PLAN_DUMP_MARKER: &str = "\n\nResolved plan until failure:";

/// Cause and fix appended to every sink error about an empty column name. A CSV
/// header line with a trailing or doubled delimiter is the usual source, and the
/// sink check only knows that some column is unnamed, not which input made it.
pub(crate) const EMPTY_COLUMN_NAME_HINT: &str =
    "usually a CSV header with a trailing or doubled delimiter; remove the delimiter or name the column";

/// What an executor diagnostic shows of an engine message: cells of credential
/// columns are redacted, and Polars' plan dump is left out. The dump's node names
/// ('with_columns') name no pipeline concept, and the lines before it already
/// name the cause, such as the missing column and the valid ones.
fn public_diagnostic(message: &str) -> std::borrow::Cow<'_, str> {
    let cause = message
        .split_once(PLAN_DUMP_MARKER)
        .map_or(message, |(cause, _)| cause);
    seaglass_kernel::redaction::redact_cell_values(cause)
}

/// How a diagnostic names an input. Receipts withhold a whole diagnostic that
/// holds an absolute path, which would hide the limit and the sizes from the
/// operator, so an absolute path appears as its file name; a relative path is
/// shown as authored.
fn input_label(path: &Path) -> std::path::Display<'_> {
    if path.is_absolute() {
        path.file_name().map_or(path, Path::new).display()
    } else {
        path.display()
    }
}

/// Executor error types.
#[derive(Error, Debug)]
pub enum ExecutorError {
    #[error("Cache operation failed: {0}")]
    CacheError(String),

    #[error("Pipeline execution failed: {}", public_diagnostic(.0))]
    PipelineExecution(String),

    #[error("Data loading failed: {}", public_diagnostic(.0))]
    DataLoading(String),

    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("Input/Output error: {0}")]
    IoError(String),

    #[error("Node dependency error: {0}")]
    NodeDependency(String),

    #[error("Transformation failed: {}", public_diagnostic(.0))]
    TransformationFailed(String),

    #[error("Validation failed: {}", public_diagnostic(.0))]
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

    #[error("Data access error: {}", public_diagnostic(.0))]
    DataAccess(String),

    #[error("Synchronization error (lock poisoned): {0}")]
    LockPoisoned(String),

    #[error("Missing required output: {0}")]
    MissingOutput(String),

    #[error("Polars error: {}", public_diagnostic(&.0.to_string()))]
    Polars(#[from] polars::prelude::PolarsError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Unsupported feature: {0}")]
    UnsupportedFeature(String),

    #[error(
        "Memory budget exceeded: requested {requested_bytes} bytes, limit {limit_bytes} bytes"
    )]
    MemoryBudgetExceeded {
        requested_bytes: u64,
        limit_bytes: u64,
    },

    #[error("Output row limit exceeded: output has {rows} rows, limit {limit} rows")]
    OutputRowLimitExceeded { rows: u64, limit: u64 },

    // Preserve the typed target without making public diagnostics redact the policy reason.
    #[error("Output path rejected by policy: {reason}")]
    OutputPathRejected { path: PathBuf, reason: String },

    #[error("Input path '{label}' is outside approved roots")]
    PathNotApproved {
        path: PathBuf,
        approved_roots: Vec<PathBuf>,
        label: String,
    },

    #[error(
        "Whole-file read limit exceeded for '{}': {size_bytes} bytes > {limit_bytes} bytes",
        input_label(.path)
    )]
    WholeFileReadLimitExceeded {
        path: PathBuf,
        size_bytes: u64,
        limit_bytes: u64,
    },

    #[error(
        "Aggregate input read limit exceeded at '{}': {aggregate_size_bytes} bytes > {limit_bytes} bytes",
        input_label(.path)
    )]
    AggregateInputReadLimitExceeded {
        path: PathBuf,
        aggregate_size_bytes: u64,
        limit_bytes: u64,
    },

    #[error(
        "Input schema mismatch in '{}' at column '{column}': expected {expected}, found {actual}",
        input_label(.path)
    )]
    InputSchemaMismatch {
        path: PathBuf,
        column: String,
        expected: String,
        actual: String,
    },

    #[error(
        "Aggregate input row count exceeded at '{}': {requested_rows} rows > {limit_rows} rows",
        input_label(.path)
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
    /// Failure that happened after validation findings were computed, so hosts
    /// can still publish the requested validation reports.
    #[error("executor failed with receipt: {0:?}")]
    FailureWithValidationReport(
        Box<audit_receipt::ExecutionFailure>,
        Box<crate::validation::ValidationReport>,
    ),
    #[error("execution receipt construction failed: {0}")]
    ReceiptConstruction(ExecutorError),
}

impl From<ExecutionFailureReceiptError> for ExecutorError {
    fn from(error: ExecutionFailureReceiptError) -> Self {
        match error {
            ExecutionFailureReceiptError::Failure(failure)
            | ExecutionFailureReceiptError::FailureWithValidationReport(failure, _) => {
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
                    label: a_label,
                },
                Self::PathNotApproved {
                    path: b_path,
                    approved_roots: b_roots,
                    label: b_label,
                },
            ) => a_path == b_path && a_roots == b_roots && a_label == b_label,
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

#[cfg(test)]
mod tests {
    use super::*;

    const CAUSE: &str =
        "not found: unable to find column \"nope\"; valid columns: [\"id\", \"name\"]";

    fn with_plan_dump() -> String {
        format!(
            "{CAUSE}\n\nResolved plan until failure:\n\n\t---> FAILED HERE RESOLVING \
             'with_columns' <---\nDF [\"id\", \"name\"]; PROJECT */2 COLUMNS: 'with_columns'\n"
        )
    }

    #[test]
    fn path_not_approved_display_uses_the_label_not_absolute_paths() {
        let error = ExecutorError::PathNotApproved {
            path: std::path::PathBuf::from("/private/root/input.csv"),
            approved_roots: vec![std::path::PathBuf::from("/private/root")],
            label: "input.csv".to_string(),
        };
        assert_eq!(
            error.to_string(),
            "Input path 'input.csv' is outside approved roots"
        );
    }

    /// Display prefix of a variant whose text comes from Polars or another engine and
    /// must go through `public_diagnostic`; `None` for seaglass-authored or message-free
    /// variants. No `_` arm: a new variant does not compile until it is classified here.
    fn engine_message_prefix(error: &ExecutorError) -> Option<&'static str> {
        match error {
            ExecutorError::PipelineExecution(_) => Some("Pipeline execution failed"),
            ExecutorError::DataLoading(_) => Some("Data loading failed"),
            ExecutorError::TransformationFailed(_) => Some("Transformation failed"),
            ExecutorError::ValidationFailed(_) => Some("Validation failed"),
            ExecutorError::DataAccess(_) => Some("Data access error"),
            ExecutorError::Polars(_) => Some("Polars error"),
            ExecutorError::CacheError(_)
            | ExecutorError::UnsupportedFormat(_)
            | ExecutorError::IoError(_)
            | ExecutorError::NodeDependency(_)
            | ExecutorError::CyclicDependency
            | ExecutorError::Configuration(_)
            | ExecutorError::BoundaryViolation(_)
            | ExecutorError::TypeInference(_)
            | ExecutorError::Schema(_)
            | ExecutorError::LockPoisoned(_)
            | ExecutorError::MissingOutput(_)
            | ExecutorError::Io(_)
            | ExecutorError::UnsupportedFeature(_)
            | ExecutorError::MemoryBudgetExceeded { .. }
            | ExecutorError::OutputRowLimitExceeded { .. }
            | ExecutorError::OutputPathRejected { .. }
            | ExecutorError::PathNotApproved { .. }
            | ExecutorError::WholeFileReadLimitExceeded { .. }
            | ExecutorError::AggregateInputReadLimitExceeded { .. }
            | ExecutorError::InputSchemaMismatch { .. }
            | ExecutorError::AggregateInputRowLimitExceeded { .. }
            | ExecutorError::UnsupportedValidationPolicy { .. }
            | ExecutorError::InvalidState(_) => None,
        }
    }

    /// One value of every engine-message variant, each carrying `message`.
    fn engine_message_variants(message: &str) -> Vec<ExecutorError> {
        vec![
            ExecutorError::PipelineExecution(message.to_string()),
            ExecutorError::DataLoading(message.to_string()),
            ExecutorError::TransformationFailed(message.to_string()),
            ExecutorError::ValidationFailed(message.to_string()),
            ExecutorError::DataAccess(message.to_string()),
            ExecutorError::Polars(polars::prelude::PolarsError::ComputeError(
                message.to_string().into(),
            )),
        ]
    }

    #[test]
    fn engine_diagnostics_drop_the_polars_plan_dump() {
        for error in engine_message_variants(&with_plan_dump()) {
            let prefix = engine_message_prefix(&error);
            let text = error.to_string();
            assert!(!text.contains("Resolved plan until failure"), "{text}");
            let classified = prefix.is_some_and(|prefix| text.starts_with(prefix));
            assert!(classified, "not an engine-message variant: {text}");
            assert!(text.ends_with(CAUSE), "{text}");
        }
    }

    #[test]
    fn diagnostics_without_a_plan_dump_are_unchanged() {
        let error = ExecutorError::TransformationFailed("plain failure".to_string());

        assert_eq!(error.to_string(), "Transformation failed: plain failure");
    }
}
