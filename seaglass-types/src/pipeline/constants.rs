//! Constants for pipeline configuration

/// Default pipeline version
pub const DEFAULT_VERSION: &str = "0.1.0";

/// Default node spacing in pixels
pub const DEFAULT_NODE_SPACING: f32 = 150.0;

/// Default starting position for nodes
pub const DEFAULT_START_X: f32 = 100.0;
pub const DEFAULT_START_Y: f32 = 100.0;

/// Default batch size for processing
pub const DEFAULT_BATCH_SIZE: usize = 1000;

/// Default memory limit in MB
pub const DEFAULT_MEMORY_LIMIT: usize = 512;

/// Default timeout in seconds
pub const DEFAULT_TIMEOUT: usize = 300;

/// Default maximum errors to collect
pub const DEFAULT_MAX_ERRORS: usize = 100;

/// Default maximum warnings to collect
pub const DEFAULT_MAX_WARNINGS: usize = 1000;

/// Supported input formats
pub const SUPPORTED_INPUT_FORMATS: &[&str] = &["csv", "excel", "parquet", "json"];

/// Supported output formats
pub const SUPPORTED_OUTPUT_FORMATS: &[&str] = &["csv", "excel", "parquet", "json"];

/// Default CSV delimiter
pub const DEFAULT_CSV_DELIMITER: &str = ",";

/// Default log level
pub const DEFAULT_LOG_LEVEL: &str = "info";

/// Row indices used for debug/sample data inspection
pub const DEBUG_SAMPLE_ROW_INDICES: &[usize] = &[0, 1, 42, 47, 48, 49];

/// Row indices used for sample data validation (rows with known invalid values)
pub const SAMPLE_DATA_ROW_INDICES: &[usize] = &[42, 47, 48];
