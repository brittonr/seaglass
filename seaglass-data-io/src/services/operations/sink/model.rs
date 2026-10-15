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

    #[error("Invalid delimiter: {0}")]
    InvalidDelimiter(String),
}

/// CSV delimiter options for export
#[derive(Debug, Clone, PartialEq)]
pub enum CsvDelimiter {
    Comma,
    Semicolon,
    Tab,
    Pipe,
    Custom(char),
}

impl CsvDelimiter {
    /// Convert delimiter to byte representation for Polars
    pub fn as_byte(&self) -> u8 {
        match self {
            CsvDelimiter::Comma => b',',
            CsvDelimiter::Semicolon => b';',
            CsvDelimiter::Tab => b'\t',
            CsvDelimiter::Pipe => b'|',
            CsvDelimiter::Custom(c) => *c as u8,
        }
    }

    /// Parse delimiter from string parameter
    pub fn from_string(s: &str) -> Result<Self, FileExportError> {
        match s.to_lowercase().as_str() {
            "comma" | "," => Ok(CsvDelimiter::Comma),
            "semicolon" | ";" => Ok(CsvDelimiter::Semicolon),
            "tab" | "\\t" | "\t" => Ok(CsvDelimiter::Tab),
            "pipe" | "|" => Ok(CsvDelimiter::Pipe),
            s if s.len() == 1 => {
                let ch = s.chars().next().ok_or_else(|| {
                    FileExportError::InvalidDelimiter("Unexpected empty character".to_string())
                })?;
                match ch {
                    '"' | '\'' | '\n' | '\r' => Err(FileExportError::InvalidDelimiter(format!(
                        "Invalid delimiter character: '{ch}'"
                    ))),
                    _ => Ok(CsvDelimiter::Custom(ch)),
                }
            }
            _ => Err(FileExportError::InvalidDelimiter(format!(
                "Invalid delimiter: '{s}'"
            ))),
        }
    }
}

/// Export configuration options
#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub csv_delimiter: CsvDelimiter,
    pub include_header: bool,
    pub date_format: Option<String>,
    pub null_value: String,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            csv_delimiter: CsvDelimiter::Comma,
            include_header: true,
            date_format: None,
            null_value: String::new(),
        }
    }
}
