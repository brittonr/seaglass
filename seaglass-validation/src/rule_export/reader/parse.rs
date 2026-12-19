use super::*;

impl ValidationRuleImportService {
    // Private helper methods for parsing and validation

    /// Functional core: parse export data from string by format
    pub(super) fn parse_export_data(
        &self,
        data: &str,
        format: crate::rule_export::ExportFormat,
    ) -> Result<
        crate::rule_export::ValidationRuleExport,
        crate::rule_export::ValidationRuleExportError,
    > {
        match format {
            crate::rule_export::ExportFormat::Json => self.parse_json(data),
            crate::rule_export::ExportFormat::Yaml => self.parse_yaml(data),
            crate::rule_export::ExportFormat::Markdown => self.parse_markdown(data),
            crate::rule_export::ExportFormat::Nickel => self.parse_nickel(data),
        }
    }

    /// Functional core: parse Nickel export data
    pub(super) fn parse_nickel(
        &self,
        data: &str,
    ) -> Result<
        crate::rule_export::ValidationRuleExport,
        crate::rule_export::ValidationRuleExportError,
    > {
        seaglass_config_nickel::evaluate_str::<crate::rule_export::ValidationRuleExport>(data).map_err(
            |e| crate::rule_export::ValidationRuleExportError::Deserialization(e.to_string()),
        )
    }

    /// Functional core: parse JSON export data
    pub(super) fn parse_json(
        &self,
        data: &str,
    ) -> Result<
        crate::rule_export::ValidationRuleExport,
        crate::rule_export::ValidationRuleExportError,
    > {
        serde_json::from_str(data).map_err(|e| {
            crate::rule_export::ValidationRuleExportError::Deserialization(e.to_string())
        })
    }

    /// Functional core: parse YAML export data (not yet implemented)
    pub(super) fn parse_yaml(
        &self,
        _data: &str,
    ) -> Result<
        crate::rule_export::ValidationRuleExport,
        crate::rule_export::ValidationRuleExportError,
    > {
        Err(
            crate::rule_export::ValidationRuleExportError::UnsupportedFormat(
                "YAML import not yet implemented".to_string(),
            ),
        )
    }

    /// Functional core: parse Markdown export data (not supported)
    pub(super) fn parse_markdown(
        &self,
        _data: &str,
    ) -> Result<
        crate::rule_export::ValidationRuleExport,
        crate::rule_export::ValidationRuleExportError,
    > {
        Err(
            crate::rule_export::ValidationRuleExportError::UnsupportedFormat(
                "Markdown import not supported".to_string(),
            ),
        )
    }

    /// Functional core: validate version compatibility of export metadata
    pub(super) fn validate_compatibility(
        &self,
        metadata: &crate::rule_export::ExportMetadata,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        if metadata.version != self.current_version {
            return Err(
                crate::rule_export::ValidationRuleExportError::VersionCompatibility(format!(
                    "Export version {} not compatible with current version {}",
                    metadata.version, self.current_version
                )),
            );
        }

        Ok(())
    }
}
