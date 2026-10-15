//! Compatibility shims for validation rule export/import format converters.
//!
//! The canonical converter behavior lives in `seaglass-validation-io`. This
//! module preserves the historical `seaglass-validation::rule_export` import
//! path while delegating serialization, parsing, validation, Markdown escaping,
//! and Nickel import sandboxing to the canonical implementation.

pub mod js;
pub mod md;
pub mod nc;
pub mod ym;

pub mod json_converter {
    pub use super::js::*;
}

pub mod markdown_converter {
    pub use super::md::*;
}

pub mod nickel_converter {
    pub use super::nc::*;
}

pub mod yaml_converter {
    pub use super::ym::*;
}

// Re-export converter types
pub use js::*;
pub use md::*;
pub use nc::*;
pub use ym::*;

/// Trait for format-specific converters.
///
/// This compatibility trait keeps the historical facade types while converter
/// behavior delegates to `seaglass-validation-io`.
pub trait FormatConverter {
    /// Convert export data to string format
    fn to_string(
        &self,
        data: &super::ValidationRuleExport,
        pretty_print: bool,
    ) -> Result<String, super::ValidationRuleExportError>;

    /// Parse string data to export format
    fn parse_string(
        &self,
        data: &str,
    ) -> Result<super::ValidationRuleExport, super::ValidationRuleExportError>;

    /// Get the format this converter handles
    fn format(&self) -> super::ExportFormat;

    /// Validate format-specific constraints
    fn validate(
        &self,
        _data: &super::ValidationRuleExport,
    ) -> Result<(), super::ValidationRuleExportError> {
        Ok(())
    }
}

/// Factory for creating facade-compatible format converters.
pub struct FormatConverterFactory;

impl FormatConverterFactory {
    pub fn create_converter(format: super::ExportFormat) -> Box<dyn FormatConverter> {
        match format {
            super::ExportFormat::Json => Box::new(JsonConverter::new()),
            super::ExportFormat::Yaml => Box::new(YamlConverter::new()),
            super::ExportFormat::Markdown => Box::new(MarkdownConverter::new()),
            super::ExportFormat::Nickel => Box::new(NickelConverter::new()),
        }
    }
}

pub(crate) fn to_string_with_canonical<C>(
    converter: &C,
    data: &super::ValidationRuleExport,
    pretty_print: bool,
) -> Result<String, super::ValidationRuleExportError>
where
    C: seaglass_validation_io::rule_export::format_converters::FormatConverter,
{
    let canonical_data = to_canonical_payload(data)?;
    converter
        .to_string(&canonical_data, pretty_print)
        .map_err(from_canonical_error)
}

pub(crate) fn parse_with_canonical<C>(
    converter: &C,
    data: &str,
) -> Result<super::ValidationRuleExport, super::ValidationRuleExportError>
where
    C: seaglass_validation_io::rule_export::format_converters::FormatConverter,
{
    let canonical_data = converter.parse_string(data).map_err(from_canonical_error)?;
    from_canonical_payload(canonical_data)
}

pub(crate) fn validate_with_canonical<C>(
    converter: &C,
    data: &super::ValidationRuleExport,
) -> Result<(), super::ValidationRuleExportError>
where
    C: seaglass_validation_io::rule_export::format_converters::FormatConverter,
{
    let canonical_data = to_canonical_payload(data)?;
    converter
        .validate(&canonical_data)
        .map_err(from_canonical_error)
}

pub(crate) fn to_canonical_payload(
    data: &super::ValidationRuleExport,
) -> Result<
    seaglass_validation_io::rule_export::ValidationRuleExport,
    super::ValidationRuleExportError,
> {
    let value = serde_json::to_value(data)
        .map_err(|error| super::ValidationRuleExportError::Serialization(error.to_string()))?;
    serde_json::from_value(value)
        .map_err(|error| super::ValidationRuleExportError::Serialization(error.to_string()))
}

fn from_canonical_payload(
    data: seaglass_validation_io::rule_export::ValidationRuleExport,
) -> Result<super::ValidationRuleExport, super::ValidationRuleExportError> {
    let value = serde_json::to_value(data)
        .map_err(|error| super::ValidationRuleExportError::Deserialization(error.to_string()))?;
    serde_json::from_value(value)
        .map_err(|error| super::ValidationRuleExportError::Deserialization(error.to_string()))
}

fn from_canonical_error(
    error: seaglass_validation_io::rule_export::ValidationRuleExportError,
) -> super::ValidationRuleExportError {
    match error {
        seaglass_validation_io::rule_export::ValidationRuleExportError::Preserves(message) => {
            super::ValidationRuleExportError::Preserves(message)
        }
        seaglass_validation_io::rule_export::ValidationRuleExportError::Serialization(message) => {
            super::ValidationRuleExportError::Serialization(message)
        }
        seaglass_validation_io::rule_export::ValidationRuleExportError::Deserialization(
            message,
        ) => super::ValidationRuleExportError::Deserialization(message),
        seaglass_validation_io::rule_export::ValidationRuleExportError::FileOperation(message) => {
            super::ValidationRuleExportError::FileOperation(message)
        }
        seaglass_validation_io::rule_export::ValidationRuleExportError::UnsupportedFormat(
            message,
        ) => super::ValidationRuleExportError::UnsupportedFormat(message),
        seaglass_validation_io::rule_export::ValidationRuleExportError::Validation(message) => {
            super::ValidationRuleExportError::Validation(message)
        }
        seaglass_validation_io::rule_export::ValidationRuleExportError::VersionCompatibility(
            message,
        ) => super::ValidationRuleExportError::VersionCompatibility(message),
    }
}

#[cfg(test)]
mod tests {
    const PRESERVES_ERROR_MESSAGE: &str = "invalid Preserves envelope";
    const SERIALIZATION_ERROR_MESSAGE: &str = "invalid JSON projection";

    #[test]
    fn canonical_serialization_error_preserves_its_facade_category() {
        let error = super::from_canonical_error(
            seaglass_validation_io::rule_export::ValidationRuleExportError::Serialization(
                SERIALIZATION_ERROR_MESSAGE.to_string(),
            ),
        );

        assert!(matches!(
            error,
            crate::rule_export::ValidationRuleExportError::Serialization(message)
                if message == SERIALIZATION_ERROR_MESSAGE
        ));
    }

    #[test]
    fn canonical_preserves_error_does_not_fall_through_to_an_unrelated_category() {
        let error = super::from_canonical_error(
            seaglass_validation_io::rule_export::ValidationRuleExportError::Preserves(
                PRESERVES_ERROR_MESSAGE.to_string(),
            ),
        );

        assert!(matches!(
            error,
            crate::rule_export::ValidationRuleExportError::Preserves(message)
                if message == PRESERVES_ERROR_MESSAGE
        ));
    }
}
