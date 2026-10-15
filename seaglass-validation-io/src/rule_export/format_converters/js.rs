//! JSON format converter for validation rules
//!
//! Functional core: pure JSON serialization/deserialization of validation rules.

use super::*;

/// JSON format converter
pub struct JsonConverter;

impl JsonConverter {
    pub fn new() -> Self {
        Self
    }
}

impl FormatConverter for JsonConverter {
    fn to_string(
        &self,
        data: &ValidationRuleExport,
        pretty_print: bool,
    ) -> Result<String, ValidationRuleExportError> {
        if pretty_print {
            serde_json::to_string_pretty(data)
        } else {
            serde_json::to_string(data)
        }
        .map_err(|e| ValidationRuleExportError::Serialization(e.to_string()))
    }

    fn parse_string(&self, data: &str) -> Result<ValidationRuleExport, ValidationRuleExportError> {
        serde_json::from_str(data)
            .map_err(|e| ValidationRuleExportError::Deserialization(e.to_string()))
    }

    fn format(&self) -> ExportFormat {
        ExportFormat::Json
    }

    fn validate(&self, data: &ValidationRuleExport) -> Result<(), ValidationRuleExportError> {
        // JSON-specific validation
        if data.metadata.version.is_empty() {
            return Err(ValidationRuleExportError::Validation(
                "JSON export requires version in metadata".to_string(),
            ));
        }

        // Check for JSON serialization constraints
        for rule in &data.rules {
            if rule.name.len() > 1000 {
                return Err(ValidationRuleExportError::Validation(format!(
                    "Rule '{}' name too long for efficient JSON serialization",
                    rule.id
                )));
            }
        }

        Ok(())
    }
}

impl Default for JsonConverter {
    fn default() -> Self {
        Self::new()
    }
}
