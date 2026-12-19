//! Structured error types for CLI operations
//!
//! Functional core: pure error type definitions with no side effects.

/// What the CLI was doing when a run failed. The runtime reports which backend failed but
/// not which node, so failures name the stage rather than a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailedStage {
    /// Running the pipeline.
    Execution,
    /// Registering the built-in transformations.
    Registry,
    /// Computing `--profile` column statistics.
    Profile,
    /// Writing the `.sg` document for `--save-sg`.
    SaveDocument,
}

impl std::fmt::Display for FailedStage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Execution => "Pipeline execution",
            Self::Registry => "Transformation registry setup",
            Self::Profile => "Column profiling",
            Self::SaveDocument => "Saving the .sg document",
        })
    }
}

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

    #[error("Failed to write run report to '{path}': {source}")]
    RunReportWrite {
        path: std::path::PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Failed to write audit receipt to '{path}': {source}")]
    AuditReceiptWrite {
        path: std::path::PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Output file '{path}' already exists; choose a different output path")]
    OutputExists { path: std::path::PathBuf },

    #[error("Failed to write output to '{path}': {source}")]
    OutputWrite {
        path: std::path::PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Invalid runtime options: {reason}")]
    InvalidRuntimeOptions { reason: String },

    #[error("{stage} failed: {reason}")]
    ExecutionFailure { stage: FailedStage, reason: String },

    #[error("Failed to setup logging to '{path}': {source}")]
    LoggingSetup {
        path: std::path::PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Invalid command line arguments: {message}")]
    InvalidArguments { message: String },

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

    #[error("Table diff detected drift: {summary}")]
    DiffDriftDetected { summary: String },
}

/// Drop the stage name the caller adds again.
///
/// `ExecutorError::PipelineExecution` renders as `Pipeline execution failed: <message>`, and
/// `Error::ExecutionFailure` renders as `<stage> failed: <reason>` with the same stage, so
/// the CLI printed `Pipeline execution failed: Pipeline execution failed: Node 'left' has a
/// Join transformation mixed with 1 other transform(s)`.
fn strip_repeated_stage_prefix(reason: String) -> String {
    const STAGE: &str = "Pipeline execution failed: ";
    match reason.strip_prefix(STAGE) {
        Some(rest) if !rest.trim().is_empty() => rest.to_string(),
        _ => reason,
    }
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

/// Pure: whether an engine message says a text column reached an operation that needs
/// numbers, dates, or times (`year` on text, `+` of text and days, a sum of text).
fn text_column_where_typed_value_needed(reason: &str) -> bool {
    reason.contains("for dtype `str`")
        || reason.contains("not allowed on str and")
        || reason.contains("arithmetic on dtypes str and")
}

/// Pure: whether the planner refused a run that asked for streaming (a whole-table step or
/// rule, a join source, a provider endpoint, a JSON/XML selector, or an Excel input).
fn streaming_refused(reason: &str) -> bool {
    let unsupported = reason.contains("Unsupported feature:")
        && (reason.contains("streaming") || reason.contains("bounded in-memory execution"));
    unsupported || reason.contains("don't support streaming")
}

/// Say how to get past a tripped output row limit, whole-file read limit,
/// existing output file, input that is not valid UTF-8, a column whose type
/// does not suit the operation, or a pipeline that cannot stream.
fn limit_hint(reason: String) -> String {
    let hint = if reason.contains("Output row limit exceeded:") {
        "raise the limit with --max-output-rows <ROWS>, or filter or aggregate earlier in the \
         pipeline so fewer rows reach the output"
    } else if reason.contains("read limit exceeded") {
        "JSON and XML inputs are read whole and bounded by this limit; convert a large input \
         to CSV, which loads without it"
    } else if reason.contains("existing output requires explicit overwrite policy")
        && !reason.contains("overwrite=true")
    {
        // An `Export` side file names its own `overwrite=true` parameter in the reason.
        "pass --overwrite to replace the existing output file"
    } else if reason.contains("output parent is unavailable") {
        "create the output file's parent directory first; only --log-file and generate-data \
         create missing parents"
    } else if reason.contains("output path is a directory") {
        "choose a file path for the output, not an existing directory"
    } else if reason.contains("Not a directory") || reason.contains("not a directory") {
        "the output path's parent is a file; choose a path under a directory"
    } else if reason.contains("output path traversal is not allowed")
        || reason.contains("output path escapes the allowed output root")
    {
        "choose an output path inside the working directory"
    } else if reason.contains("invalid utf-8 sequence") {
        // Polars names no row or byte offset; the usual cause is a Latin-1 or Windows-1252 export.
        "inputs are read as UTF-8; re-encode the file first, for example \
         `iconv -f WINDOWS-1252 -t UTF-8 input.csv > input-utf8.csv`"
    } else if text_column_where_typed_value_needed(&reason) {
        // The CSV reader loads dates as text, and any column with a non-numeric value as text.
        "the column holds text; convert it first with ParseDate or ToDate for dates, \
         ToDateTime for timestamps, or ToInt or ToFloat for numbers"
    } else if reason.contains("a time zone is part of the input") {
        // Polars cannot infer a time zone for a strict DATE/TIMESTAMP cast or a validation
        // literal; an offset in the text needs an explicit policy the CLI does not take.
        "the date or timestamp text includes a time-zone offset, which this cast cannot infer; \
         remove the offset or parse the column with an explicit format before the comparison"
    } else if reason.contains("could not find an appropriate format to parse dates") {
        "the date text does not match an inferred layout; write it as YYYY-MM-DD or parse the \
         column with ParseDate/ToDate and an explicit format"
    } else if reason.contains("conversion from `str` to `date` failed")
        || reason.contains("conversion from `str` to `datetime` failed")
        || reason.contains("Invalid date format:")
    {
        // Polars suggests `strict = false`, which a typed SQL DATE/TIMESTAMP literal or a
        // validation rule cannot set, and which would turn a typo into a null.
        "the date or timestamp text is not a real calendar value; check the DATE/TIMESTAMP \
         literal (month 01-12 and a day that exists in that month)"
    } else if reason.contains("cannot compare string with numeric type") {
        // The engine does not say which side is text: a text column, or a quoted literal.
        "one side of the comparison is text: write a number without quotes (`amount > 6`, \
         not `amount > '6'`), or convert a text column first with ToInt or ToFloat"
    } else if reason.contains("cannot compare 'date/datetime/time' to a string value") {
        "a quoted value is text, not a date: write `DATE '2024-01-15'` or \
         `TIMESTAMP '2024-01-15 10:00:00'` in the condition"
    } else if reason.contains("Validation") && reason.contains("unable to find column") {
        "a validation rule sees the node's input before its transformations; put a rule that \
         checks a column this node creates on the next node"
    } else if reason.contains("failed to determine supertype of bool and date")
        || reason.contains("failed to determine supertype of bool and datetime")
        || reason.contains("failed to determine supertype of bool and time")
    {
        // ConditionalCast keeps the untouched branch; bool and temporal have no common type.
        "a Boolean conditional cast cannot combine with a date, datetime, or time column in \
         the other branch; render it with FormatDate first, or cast the whole column with \
         ToBoolean"
    } else if reason.contains("expected `String`, got `date`")
        || reason.contains("expected `String`, got `datetime`")
    {
        // A date column reached a text-only step, often a redundant ToDate after ParseDate.
        "the column already holds a date or datetime, not text; remove a redundant ToDate step, \
         or use FormatDate to render it as text for a step that expects text"
    } else if reason.contains("expected `String`, got `") {
        // Text operations on a column the CSV reader inferred as numbers, such as zero-padded IDs.
        "the column is not text; convert it first with ToString"
    } else if streaming_refused(&reason) {
        "run without --enable-streaming to process the whole input in memory"
    } else {
        return reason;
    };
    if hint.contains("a quoted value is text") && reason.contains("Validation") {
        return format!(
            "{reason}\nHint: {hint}. Validation rules run before the node's transformations, \
             so a ParseDate or ToDate in the same node does not change what the rule sees; \
             parse the column in an earlier node"
        );
    }
    format!("{reason}\nHint: {hint}")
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

    /// Classify a failed read of a file the operator named: a missing file is a
    /// missing-file failure, and any other cause is an input read failure.
    pub fn read_failure(path: impl Into<std::path::PathBuf>, source: std::io::Error) -> Self {
        let path = path.into();
        if source.kind() == std::io::ErrorKind::NotFound {
            return Self::InputFileNotFound { path };
        }
        Self::InputDataRead {
            path,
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

    /// Backend validation messages already carry this prefix.
    pub(crate) const PIPELINE_VALIDATION_PREFIX: &'static str = "Pipeline validation failed: ";

    /// Diagnostic text emitted when a declared input file is absent.
    pub(crate) const MISSING_INPUT_FILE_PREFIX: &'static str = "Input file doesn't exist: ";

    /// Strip one backend validation prefix so callers add it once.
    pub(crate) fn without_validation_prefix(message: &str) -> &str {
        message
            .strip_prefix(Self::PIPELINE_VALIDATION_PREFIX)
            .unwrap_or(message)
    }

    /// Extract the missing input path from a backend validation message.
    pub(crate) fn missing_input_path(message: &str) -> Option<&str> {
        let message = Self::without_validation_prefix(message);
        message
            .strip_prefix(Self::MISSING_INPUT_FILE_PREFIX)
            .map(str::trim)
            .filter(|path| !path.is_empty())
    }

    /// Operator-facing reason for an execution failure.
    ///
    /// Receipts must not publish private paths, URLs, or credentials, so the
    /// executor replaces such a reason with a sentinel. Tell the operator what
    /// that means instead of echoing the sentinel. A tripped output row limit or
    /// whole-file read limit says how to get past it.
    pub(crate) fn operator_failure_reason(reason: String) -> String {
        if reason == seaglass_runtime::executor_compat::REDACTED_DIAGNOSTIC {
            return "the detailed diagnostic is withheld because it contains a private path, URL, or credential; check the pipeline's input and output paths and connector references, and keep file paths inside the working directory".to_string();
        }
        limit_hint(strip_repeated_stage_prefix(reason))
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
                | Error::OutputExists { .. }
                | Error::InvalidRuntimeOptions { .. }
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
                "Relative paths resolve from the current working directory",
                "Check file permissions",
                "Ensure the file exists",
            ],
            Error::UnsupportedInputFormat { .. } => vec![
                "Use a supported format: CSV, JSON, Parquet, or Excel",
                "Check the file extension matches the content",
                "Convert the file to a supported format",
            ],
            Error::InvalidRuntimeOptions { .. } => vec![
                "Check numeric option values (chunk size, memory budget, thread count)",
                "Verify every --lib-path names an existing directory",
                "Run --help for supported options",
            ],
            Error::OutputExists { .. } => vec![
                "Pass a different output path",
                "Remove or rename the existing file first",
            ],
            Error::MemoryBudgetExceeded { .. } => memory_budget_suggestions(),
            Error::ExecutionFailure { reason, .. }
                if execution_failure_is_memory_budget(reason) =>
            {
                memory_budget_suggestions()
            }
            // The message names the node, step, or rule; point at the references that list
            // what is valid there instead of generic advice.
            Error::PipelineValidation { .. } => vec![
                "`seaglass-cli contracts <TRANSFORMATION>` shows a transformation's parameters",
                "`seaglass-cli list-sql-functions [TEXT]` lists the SQL functions queries and rules can call",
                "`seaglass-cli validate -p <PIPELINE>` reruns these checks without running the pipeline",
            ],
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
            Error::OutputWrite { .. } | Error::OutputExists { .. } => "output",
            Error::RunReportWrite { .. } => "report",
            Error::AuditReceiptWrite { .. } => "audit",
            Error::InvalidRuntimeOptions { .. } => "runtime",
            Error::ExecutionFailure { .. } => "execution",
            Error::LoggingSetup { .. } => "logging",
            Error::InvalidArguments { .. } => "arguments",
            Error::MemoryBudgetExceeded { .. } => "memory",
            Error::ValidationReportFailed { .. } => "validation",
            Error::TypeInferenceFailed { .. } => "type_inference",
            Error::StreamingNotSupported { .. } => "streaming",
            Error::Io { .. } => "io",
            Error::ConfigParse { .. } => "parsing",
            Error::JsonSerialization { .. } => "serialization",
            Error::DiffDriftDetected { .. } => "diff",
        }
    }
}

/// Result type alias for CLI operations
pub type Result<T> = std::result::Result<T, Error>;

pub mod handling;

#[cfg(test)]
mod tests;
