//! Format converters for validation rule export/import
//!
//! Functional core: pure format conversion between TOML, JSON, YAML, and Markdown.

#[path = "js.rs"]
pub mod json_converter;
#[path = "md.rs"]
pub mod markdown_converter;
#[path = "nc.rs"]
pub mod nickel_converter;
#[path = "ym.rs"]
pub mod yaml_converter;

// Re-export converter types
pub use json_converter::*;
pub use markdown_converter::*;
pub use nickel_converter::*;
pub use yaml_converter::*;

use super::*;

/// Trait for format-specific converters
pub trait FormatConverter {
    /// Convert export data to string format
    fn to_string(
        &self,
        data: &ValidationRuleExport,
        pretty_print: bool,
    ) -> Result<String, ValidationRuleExportError>;

    /// Parse string data to export format
    fn parse_string(&self, data: &str) -> Result<ValidationRuleExport, ValidationRuleExportError>;

    /// Get the format this converter handles
    fn format(&self) -> ExportFormat;

    /// Validate format-specific constraints
    fn validate(&self, _data: &ValidationRuleExport) -> Result<(), ValidationRuleExportError> {
        // Default implementation - no validation
        Ok(())
    }
}

/// Factory for creating format converters
pub struct FormatConverterFactory;

impl FormatConverterFactory {
    pub fn create_converter(format: ExportFormat) -> Box<dyn FormatConverter> {
        match format {
            ExportFormat::Json => Box::new(JsonConverter::new()),
            ExportFormat::Yaml => Box::new(YamlConverter::new()),
            ExportFormat::Markdown => Box::new(MarkdownConverter::new()),
            ExportFormat::Nickel => Box::new(NickelConverter::new()),
        }
    }
}
