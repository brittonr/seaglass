use seaglass_platform_core::download::payload::CsvFormulaPolicy;

#[derive(thiserror::Error, Debug)]
pub enum FileExportError {
    #[error("Export failed: {0}")]
    Export(String),

    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("File write error: {0}")]
    FileWrite(String),
}

/// Excel worksheet naming rules: at most 31 characters, none of `[]:*?/\\`,
/// and not empty. The writer would otherwise reject the name with a message
/// that quotes its own API call.
pub fn validate_worksheet_name(name: &str) -> Result<(), String> {
    const MAX_WORKSHEET_NAME_CHARS: usize = 31;
    const FORBIDDEN_WORKSHEET_NAME_CHARS: [char; 7] = ['[', ']', ':', '*', '?', '/', '\\'];
    if name.is_empty() {
        return Err("worksheet name must not be empty".to_string());
    }
    if name.chars().count() > MAX_WORKSHEET_NAME_CHARS {
        return Err(format!(
            "worksheet name must be at most {MAX_WORKSHEET_NAME_CHARS} characters"
        ));
    }
    if let Some(found) = name
        .chars()
        .find(|character| FORBIDDEN_WORKSHEET_NAME_CHARS.contains(character))
    {
        return Err(format!(
            "worksheet name must not contain any of []:*?/\\ (found '{found}')"
        ));
    }
    Ok(())
}

/// Export configuration options
#[derive(Debug, Clone)]
pub struct ExportOptions {
    /// Parsed by the one `crate::formats::CsvDelimiter::from_string`, shared with `io.delimiter`.
    pub csv_delimiter: crate::formats::CsvDelimiter,
    pub csv_formula_policy: CsvFormulaPolicy,
    pub include_header: bool,
    pub date_format: Option<String>,
    pub null_value: String,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            csv_delimiter: crate::formats::CsvDelimiter::Comma,
            csv_formula_policy: CsvFormulaPolicy::Escape,
            include_header: true,
            date_format: None,
            null_value: String::new(),
        }
    }
}
