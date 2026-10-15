#[derive(thiserror::Error, Debug)]
pub enum ValidationExportError {
    #[error("Export failed: {0}")]
    Export(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Format not supported: {0}")]
    UnsupportedFormat(String),

    #[error("File operation error: {0}")]
    FileOperation(String),
}

/// Export format options
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Nickel,
    Json,
    Yaml,
    Markdown,
    Html,
    Csv,
}

impl std::fmt::Display for ExportFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            ExportFormat::Nickel => "Nickel",
            ExportFormat::Json => "JSON",
            ExportFormat::Yaml => "YAML",
            ExportFormat::Markdown => "Markdown",
            ExportFormat::Html => "HTML",
            ExportFormat::Csv => "CSV",
        };
        write!(f, "{name}")
    }
}

impl ExportFormat {
    pub fn from_extension(ext: &str) -> Result<Self, ValidationExportError> {
        match ext.to_lowercase().as_str() {
            "ncl" => Ok(ExportFormat::Nickel),
            "json" => Ok(ExportFormat::Json),
            "yaml" | "yml" => Ok(ExportFormat::Yaml),
            "md" | "markdown" => Ok(ExportFormat::Markdown),
            "html" | "htm" => Ok(ExportFormat::Html),
            "csv" => Ok(ExportFormat::Csv),
            _ => Err(ValidationExportError::UnsupportedFormat(format!(
                "Unsupported file extension: {ext}"
            ))),
        }
    }

    pub fn file_extension(&self) -> &'static str {
        match self {
            ExportFormat::Nickel => "ncl",
            ExportFormat::Json => "json",
            ExportFormat::Yaml => "yaml",
            ExportFormat::Markdown => "md",
            ExportFormat::Html => "html",
            ExportFormat::Csv => "csv",
        }
    }
}
