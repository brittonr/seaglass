//! Configuration structures for pipelines
//!
//! Tiger Style: All numeric configuration values use explicit types (u32/u64)
//! and include units in their names for clarity.

use crate::parsed::ParsedFileFormat;
use serde::{Deserialize, Serialize};

// Tiger Style: Named constants for default values with explicit types and units.
// These document the expected ranges and make configuration discoverable.

/// Default batch size for pipeline processing (number of rows per batch).
const DEFAULT_BATCH_SIZE_ROWS: u32 = 1000;

/// Default memory limit for transformations (in megabytes).
const DEFAULT_MEMORY_LIMIT_MB: u32 = 512;

/// Default timeout for transformation execution (in seconds).
const DEFAULT_TIMEOUT_SECS: u32 = 300;

/// Default maximum errors to collect before stopping.
const DEFAULT_MAX_ERRORS_COUNT: u32 = 100;

/// Default maximum warnings to collect.
const DEFAULT_MAX_WARNINGS_COUNT: u32 = 1000;

/// Pipeline metadata
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Metadata {
    /// When the pipeline was created
    #[serde(default = "default_empty_string")]
    pub created_at: String,

    /// Description of the pipeline
    #[serde(default = "default_empty_string")]
    pub description: String,

    /// Pipeline author
    #[serde(default = "default_empty_string")]
    pub author: String,

    /// Optional tags for categorization
    #[serde(default = "default_string_list")]
    pub tags: Vec<String>,
}

/// Input/output configuration
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct IoConfig {
    /// Input file paths
    #[serde(default = "default_string_list")]
    pub input_files: Vec<String>,

    /// Output file path
    #[serde(default = "default_optional_string")]
    pub output_file: Option<String>,

    /// Input format (csv, excel, parquet, etc.)
    #[serde(default = "default_format")]
    pub input_format: ParsedFileFormat,

    /// Output format (csv, excel, parquet, etc.)
    #[serde(default = "default_format")]
    pub output_format: ParsedFileFormat,

    /// CSV delimiter
    #[serde(default = "default_delimiter")]
    pub delimiter: String,

    /// Excel sheet name (None = first sheet)
    #[serde(default = "default_optional_string")]
    pub excel_sheet_name: Option<String>,

    /// Whether the input file has a header
    #[serde(default = "default_true")]
    pub has_header: bool,
}

/// Execution configuration.
/// Tiger Style: All numeric fields use explicit types (u32) and include units in names.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct ExecutionConfig {
    /// Whether to use parallel execution
    #[serde(default)]
    pub parallel: bool,

    /// Batch size for processing (number of rows per batch).
    /// Tiger Style: Use u32 for explicit size, units in name.
    #[serde(default = "default_batch_size_rows")]
    pub batch_size_rows: u32,

    /// Logging level
    #[serde(default = "default_log_level")]
    pub log_level: String,

    /// Whether to cache intermediate results
    #[serde(default)]
    pub cache_enabled: bool,

    /// Memory limit for transformations (in megabytes).
    /// Tiger Style: Use u32 for explicit size, units in name.
    #[serde(default = "default_memory_limit_mb")]
    pub memory_limit_mb: u32,

    /// Timeout for transformation execution (in seconds).
    /// Tiger Style: Use u32 for explicit size, units in name.
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u32,

    /// Whether to validate input data
    #[serde(default = "default_true")]
    pub validate_input: bool,

    /// Whether to validate output data
    #[serde(default = "default_true")]
    pub validate_output: bool,

    /// Whether to use type inference for automatic type conversion
    #[serde(default)]
    pub enable_type_inference: bool,
}

/// Validation configuration.
/// Tiger Style: All numeric fields use explicit types (u32) and include units/purpose in names.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ValidationConfig {
    /// Whether to validate data
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Whether to stop on first error
    #[serde(default)]
    pub stop_on_error: bool,

    /// Maximum number of errors to collect before stopping.
    /// Tiger Style: Use u32 for explicit size.
    #[serde(default = "default_max_errors_count")]
    pub max_errors_count: u32,

    /// Maximum number of warnings to collect.
    /// Tiger Style: Use u32 for explicit size.
    #[serde(default = "default_max_warnings_count")]
    pub max_warnings_count: u32,

    /// Whether to validate data types
    #[serde(default = "default_true")]
    pub validate_types: bool,

    /// Whether to validate data ranges
    #[serde(default = "default_true")]
    pub validate_ranges: bool,

    /// Whether to validate data formats
    #[serde(default = "default_true")]
    pub validate_formats: bool,

    /// Whether to validate business rules
    #[serde(default = "default_true")]
    pub validate_business_rules: bool,

    /// Whether to validate references
    #[serde(default = "default_true")]
    pub validate_references: bool,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self {
            enabled: default_true(),
            stop_on_error: false,
            max_errors_count: default_max_errors_count(),
            max_warnings_count: default_max_warnings_count(),
            validate_types: default_true(),
            validate_ranges: default_true(),
            validate_formats: default_true(),
            validate_business_rules: default_true(),
            validate_references: default_true(),
        }
    }
}

// Default value functions

fn default_empty_string() -> String {
    String::new()
}

fn default_string_list() -> Vec<String> {
    Vec::new()
}

fn default_optional_string() -> Option<String> {
    Option::None
}

fn default_format() -> ParsedFileFormat {
    ParsedFileFormat::Csv
}

fn default_delimiter() -> String {
    ",".to_string()
}

fn default_true() -> bool {
    true
}

/// Tiger Style: Return named constant for default batch size.
fn default_batch_size_rows() -> u32 {
    DEFAULT_BATCH_SIZE_ROWS
}

fn default_log_level() -> String {
    "info".to_string()
}

/// Tiger Style: Return named constant for default memory limit.
fn default_memory_limit_mb() -> u32 {
    DEFAULT_MEMORY_LIMIT_MB
}

/// Tiger Style: Return named constant for default timeout.
fn default_timeout_secs() -> u32 {
    DEFAULT_TIMEOUT_SECS
}

/// Tiger Style: Return named constant for default max errors.
fn default_max_errors_count() -> u32 {
    DEFAULT_MAX_ERRORS_COUNT
}

/// Tiger Style: Return named constant for default max warnings.
fn default_max_warnings_count() -> u32 {
    DEFAULT_MAX_WARNINGS_COUNT
}
