//! Structured error types for CLI operations
//!
//! Functional core: pure error type definitions with no side effects.

/// CLI-specific errors with structured context and user-friendly messages
#[derive(thiserror::Error, Debug)]
#[allow(dead_code)]
pub enum Error {
    #[error("Failed to load pipeline from '{path}': {source}")]
    PipelineLoad {
        path: std::path::PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Failed to parse pipeline configuration: {reason}")]
    PipelineConfig { reason: String },

    #[error("Pipeline validation failed: {details}")]
    PipelineValidation { details: String },

    #[error("Input file not found: '{path}'")]
    InputFileNotFound { path: std::path::PathBuf },

    #[error("Input file format not supported: '{path}' (expected CSV, JSON, Parquet, or Excel)")]
    UnsupportedInputFormat { path: std::path::PathBuf },

    #[error("Failed to read input data from '{path}': {source}")]
    InputDataRead {
        path: std::path::PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Failed to write output to '{path}': {source}")]
    OutputWrite {
        path: std::path::PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Pipeline execution failed at node '{node_id}': {reason}")]
    ExecutionFailure { node_id: String, reason: String },

    #[error("Failed to setup logging to '{path}': {source}")]
    LoggingSetup {
        path: std::path::PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Invalid command line arguments: {message}")]
    InvalidArguments { message: String },

    #[error("Cache directory operation failed: {operation} at '{path}': {source}")]
    CacheOperation {
        operation: String,
        path: std::path::PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Memory budget exceeded: requested {requested_mb}MB, limit {limit_mb}MB")]
    MemoryBudgetExceeded {
        requested_mb: usize,
        limit_mb: usize,
    },

    #[error("Validation report generation failed: {reason}")]
    ValidationReportFailed { reason: String },

    #[error("Type inference failed for column '{column}': {reason}")]
    TypeInferenceFailed { column: String, reason: String },

    #[error("Streaming execution not supported for this pipeline configuration: {reason}")]
    StreamingNotSupported { reason: String },

    #[error("I/O error: {source}")]
    Io {
        #[from]
        source: std::io::Error,
    },

    #[error("Config parsing error: {source}")]
    ConfigParse {
        #[from]
        source: seaglass_config_nickel::NickelError,
    },

    #[error("JSON serialization error: {source}")]
    JsonSerialization {
        #[from]
        source: serde_json::Error,
    },
}

fn memory_budget_suggestions() -> Vec<&'static str> {
    vec![
        "Increase the memory budget with --memory-budget-mb",
        "Process data in smaller chunks",
        "Enable streaming mode if available",
    ]
}

fn execution_failure_is_memory_budget(reason: &str) -> bool {
    reason.contains("Memory budget exceeded:")
}

impl Error {
    /// Create a pipeline load error with context
    #[allow(dead_code)]
    pub fn pipeline_load<E>(path: impl Into<std::path::PathBuf>, source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::PipelineLoad {
            path: path.into(),
            source: Box::new(source),
        }
    }

    /// Create an input data read error with context
    #[cfg(test)]
    pub fn input_data_read<E>(path: impl Into<std::path::PathBuf>, source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::InputDataRead {
            path: path.into(),
            source: Box::new(source),
        }
    }

    /// Create an output write error with context
    pub fn output_write<E>(path: impl Into<std::path::PathBuf>, source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::OutputWrite {
            path: path.into(),
            source: Box::new(source),
        }
    }

    /// Create a logging setup error with context
    pub fn logging_setup<E>(path: impl Into<std::path::PathBuf>, source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::LoggingSetup {
            path: path.into(),
            source: Box::new(source),
        }
    }

    /// Create a cache operation error with context
    #[allow(dead_code)]
    pub fn cache_operation<E>(
        operation: &str,
        path: impl Into<std::path::PathBuf>,
        source: E,
    ) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::CacheOperation {
            operation: operation.to_string(),
            path: path.into(),
            source: Box::new(source),
        }
    }

    /// Check if this error is recoverable (user can fix the issue)
    pub fn is_recoverable(&self) -> bool {
        matches!(
            self,
            Error::PipelineConfig { .. }
                | Error::PipelineValidation { .. }
                | Error::InputFileNotFound { .. }
                | Error::UnsupportedInputFormat { .. }
                | Error::InvalidArguments { .. }
                | Error::MemoryBudgetExceeded { .. }
        ) || matches!(
            self,
            Error::ExecutionFailure { reason, .. }
                if execution_failure_is_memory_budget(reason)
        )
    }

    /// Get user-friendly suggestions for fixing the error
    pub fn suggestions(&self) -> Vec<&'static str> {
        match self {
            Error::PipelineConfig { .. } => vec![
                "Check the syntax in your pipeline file (.ncl, .json, or .sg)",
                "Ensure all required fields are present",
                "Validate the pipeline structure",
            ],
            Error::InputFileNotFound { .. } => vec![
                "Verify the input file path is correct",
                "Check file permissions",
                "Ensure the file exists",
            ],
            Error::UnsupportedInputFormat { .. } => vec![
                "Use a supported format: CSV, JSON, Parquet, or Excel",
                "Check the file extension matches the content",
                "Convert the file to a supported format",
            ],
            Error::MemoryBudgetExceeded { .. } => memory_budget_suggestions(),
            Error::ExecutionFailure { reason, .. }
                if execution_failure_is_memory_budget(reason) =>
            {
                memory_budget_suggestions()
            }
            Error::InvalidArguments { .. } => vec![
                "Check the command syntax with --help",
                "Verify all required arguments are provided",
                "Ensure argument values are in the correct format",
            ],
            _ => vec![
                "Check the logs for more details",
                "Verify your configuration",
            ],
        }
    }

    /// Get the error category for metrics and logging
    pub fn category(&self) -> &'static str {
        match self {
            Error::PipelineLoad { .. }
            | Error::PipelineConfig { .. }
            | Error::PipelineValidation { .. } => "pipeline",
            Error::InputFileNotFound { .. }
            | Error::UnsupportedInputFormat { .. }
            | Error::InputDataRead { .. } => "input",
            Error::OutputWrite { .. } => "output",
            Error::ExecutionFailure { .. } => "execution",
            Error::LoggingSetup { .. } => "logging",
            Error::InvalidArguments { .. } => "arguments",
            Error::CacheOperation { .. } => "cache",
            Error::MemoryBudgetExceeded { .. } => "memory",
            Error::ValidationReportFailed { .. } => "validation",
            Error::TypeInferenceFailed { .. } => "type_inference",
            Error::StreamingNotSupported { .. } => "streaming",
            Error::Io { .. } => "io",
            Error::ConfigParse { .. } => "parsing",
            Error::JsonSerialization { .. } => "serialization",
        }
    }
}

/// Result type alias for CLI operations
pub type Result<T> = std::result::Result<T, Error>;

pub mod handling;

#[cfg(test)]
mod tests;
