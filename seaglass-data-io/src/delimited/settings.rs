//! Functional core: CSV parsing configuration types
/// Advanced CSV parsing configuration
#[derive(Debug, Clone)]
pub struct CsvConfig {
    /// Delimiter character (as byte)
    pub separator_byte: u8,
    /// Quote character (None means no quote handling)
    pub quote_char: Option<u8>,
    /// Whether the first row contains headers
    pub has_header: bool,
    /// Custom null value representations
    pub null_values: Vec<String>,
    /// Whether to truncate ragged lines instead of failing
    pub truncate_ragged_lines: bool,
    /// Number of rows to use for schema inference (`None` = all rows).
    /// `Some(0)` is invalid; configured readers return an error before parsing.
    pub schema_inference_rows: Option<usize>,
    /// Whether to try parsing dates automatically
    pub try_parse_dates: bool,
    /// Literal UTF-8 prefix of comment lines; `None` or an empty string disables comments.
    pub comment_prefix: Option<String>,
    /// Whether to perform advanced type inference during CSV import.
    /// Selected scalar casts trim surrounding Unicode whitespace; text/mixed columns stay unchanged.
    /// Boolean strings accept `true`/`false`, `yes`/`no` (ASCII case-insensitive), and `1`/`0`.
    /// Selected casts reject unconvertible non-null values.
    pub enable_type_inference: bool,
    /// Maximum number of CSV rows to analyze for advanced type detection.
    /// `None` inherits `schema_inference_rows`; both `None` analyze every row.
    /// Null rows count toward the limit; `Some(0)` skips advanced type detection.
    /// Sampling limits type selection only; selected casts validate every value.
    pub type_inference_rows: Option<usize>,
    /// Minimum confidence to attempt conversion (0.0 to 1.0), not permission to lose data.
    pub type_confidence_threshold: f32,
}

impl Default for CsvConfig {
    fn default() -> Self {
        Self {
            separator_byte: b',',
            quote_char: Some(b'"'),
            has_header: true,
            null_values: vec!["".into()], // Only empty strings as null by default
            truncate_ragged_lines: true,  // Be forgiving with malformed data
            schema_inference_rows: Some(1000), // Limit inference for performance
            try_parse_dates: true,
            comment_prefix: None,
            enable_type_inference: false, // Use Polars standard inference by default
            type_inference_rows: None,    // Use same as schema_inference_rows
            type_confidence_threshold: 0.7, // 70% confidence threshold
        }
    }
}

/// CSV format detection result
#[derive(Debug, Clone)]
pub struct CsvDetectionResult {
    /// Detected delimiter character
    pub separator_byte: u8,
    /// Detected quote character (if any)
    pub quote_char: Option<u8>,
    /// Whether the file appears to have headers
    pub has_header: bool,
    /// Detected column types
    pub column_types: Vec<crate::delimited::inference::ColumnTypeInfo>,
    /// Overall confidence score (0.0 to 1.0)
    pub confidence: f32,
    /// Number of nonblank logical CSV records analyzed, including a detected header.
    pub rows_analyzed: usize,
    /// Number of columns detected
    pub columns_detected: usize,
    /// Whether any encoding issues were detected
    pub encoding_issues: bool,
    /// First few encoded logical records; quoted fields may contain newlines.
    pub sample_rows: Vec<String>,
    /// Detected file characteristics
    pub characteristics: CsvCharacteristics,
}

impl Default for CsvDetectionResult {
    fn default() -> Self {
        Self {
            separator_byte: b',',
            quote_char: Some(b'"'),
            has_header: true,
            column_types: Vec::new(),
            confidence: 0.0,
            rows_analyzed: 0,
            columns_detected: 0,
            encoding_issues: false,
            sample_rows: Vec::new(),
            characteristics: CsvCharacteristics::default(),
        }
    }
}

/// CSV file characteristics
#[derive(Debug, Clone)]
pub struct CsvCharacteristics {
    /// Whether the file has consistent column counts
    pub consistent_columns: bool,
    /// Whether any logical record is empty or whitespace-only.
    /// Blank lines inside quoted fields are field content, not blank records.
    pub has_empty_lines: bool,
    /// Whether the file uses escape characters
    pub uses_escape_chars: bool,
    /// Estimated file size category
    pub size_category: FileSizeCategory,
}

impl Default for CsvCharacteristics {
    fn default() -> Self {
        Self {
            consistent_columns: true,
            has_empty_lines: false,
            uses_escape_chars: false,
            size_category: FileSizeCategory::Small,
        }
    }
}

/// File size category for optimization hints
#[derive(Debug, Clone)]
pub enum FileSizeCategory {
    Small,     // < 1MB
    Medium,    // 1-10MB
    Large,     // 10-100MB
    VeryLarge, // > 100MB
}
