//! YAML format converter for validation rules
//!
//! Functional core: pure YAML serialization/deserialization of validation rules.

use super::*;

/// YAML format converter
pub struct YamlConverter;

impl YamlConverter {
    pub fn new() -> Self {
        Self
    }
}

impl FormatConverter for YamlConverter {
    fn to_string(
        &self,
        data: &ValidationRuleExport,
        _pretty_print: bool,
    ) -> Result<String, ValidationRuleExportError> {
        // YAML is inherently pretty-printed, so pretty_print flag is ignored
        serde_yaml::to_string(data)
            .map_err(|e| ValidationRuleExportError::Serialization(e.to_string()))
    }

    fn parse_string(&self, data: &str) -> Result<ValidationRuleExport, ValidationRuleExportError> {
        serde_yaml::from_str(data)
            .map_err(|e| ValidationRuleExportError::Deserialization(e.to_string()))
    }

    fn format(&self) -> ExportFormat {
        ExportFormat::Yaml
    }

    fn validate(&self, data: &ValidationRuleExport) -> Result<(), ValidationRuleExportError> {
        // YAML-specific validation
        for rule in &data.rules {
            // Check for YAML document separator in descriptions which could cause parsing issues
            if rule.description.contains("---") {
                return Err(ValidationRuleExportError::Validation(format!(
                    "Rule '{}' description contains YAML document separator '---'",
                    rule.id
                )));
            }

            // Check for unquoted special characters that might cause YAML parsing issues
            if rule.name.starts_with('@')
                || rule.name.starts_with('&')
                || rule.name.starts_with('*')
            {
                return Err(ValidationRuleExportError::Validation(format!(
                    "Rule '{}' name starts with a YAML special character",
                    rule.id
                )));
            }
        }

        Ok(())
    }
}

impl Default for YamlConverter {
    fn default() -> Self {
        Self::new()
    }
}
