//! CSV processing configuration
//!
//! Functional core: pure configuration types for CSV processing.

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProcessingConfig {
    #[serde(rename = "delimiter")]
    pub separator_byte: u8,
    pub has_header: bool,
    /// Quote character (`None` disables quote handling).
    pub quote_char: Option<u8>,
    pub skip_rows: usize,
    pub max_rows: Option<usize>,
    pub encoding: String,
    pub delimiter_mode: DelimiterMode,
    /// Required in custom mode: exactly one ASCII byte; tabs and spaces are valid.
    pub custom_delimiter: Option<String>,
    pub override_header_detection: Option<bool>,
    /// `Some(false)` keeps all columns as strings; otherwise use `infer_schema_rows`.
    pub override_type_inference: Option<bool>,
    pub null_values: Vec<String>,
    pub comment_char: Option<u8>,
    /// Schema inference sample size (`None` scans all rows) when inference is enabled.
    pub infer_schema_rows: Option<usize>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum DelimiterMode {
    Auto,
    Comma,
    Tab,
    Semicolon,
    Pipe,
    Custom,
}

impl Default for ProcessingConfig {
    fn default() -> Self {
        Self {
            separator_byte: b',',
            has_header: true,
            quote_char: Some(b'"'),
            skip_rows: 0,
            max_rows: None,
            encoding: "utf-8".to_string(),
            delimiter_mode: DelimiterMode::Auto,
            custom_delimiter: None,
            override_header_detection: None,
            override_type_inference: None,
            null_values: vec![],
            comment_char: None,
            infer_schema_rows: Some(1000),
        }
    }
}
