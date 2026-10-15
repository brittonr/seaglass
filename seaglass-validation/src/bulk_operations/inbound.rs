//! Service for handling rule import operations
//!
//! Imperative shell: rule import orchestration with format parsing and merging.

#[derive(thiserror::Error, Debug)]
pub enum ImportError {
    #[error("Import failed: {0}")]
    ImportFailed(String),
    #[error("Invalid format")]
    InvalidFormat,
}

#[derive(Clone)]
pub struct ImportHandler {
    export_service: crate::rule_export::ValidationRuleExportService,
}

impl Default for ImportHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl ImportHandler {
    pub fn new() -> Self {
        Self {
            export_service: crate::rule_export::ValidationRuleExportService::new(),
        }
    }

    /// Import validation rules from content string.
    ///
    /// Tiger Style: Use apply_imported_rules which properly returns merged rules.
    pub fn import_rules(
        &self,
        content: &str,
        format: crate::rule_export::ExportFormat,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        merge_strategy: crate::rule_export::MergeStrategy,
    ) -> Result<Vec<crate::advanced::AdvancedValidationRule>, ImportError> {
        let options = crate::rule_export::ImportOptions {
            merge_strategy,
            validate_compatibility: true,
            skip_invalid: false,
            preserve_ids: false,
            update_existing: true,
            create_backup: true,
        };

        // Tiger Style: Use apply_imported_rules to get the properly merged rules
        let merged_rules = self
            .export_service
            .apply_imported_rules(content, format, &options, existing_rules)
            .map_err(|e| ImportError::ImportFailed(e.to_string()))?;

        Ok(merged_rules)
    }

    pub fn detect_format(content: &str) -> crate::rule_export::ExportFormat {
        // Simple format detection based on content
        if content.trim().starts_with('{') && content.contains(": ") {
            crate::rule_export::ExportFormat::Json
        } else if content.trim().starts_with('[') {
            crate::rule_export::ExportFormat::Json
        } else if content.contains(" = ") || content.contains("let ") || content.contains("fun ") {
            crate::rule_export::ExportFormat::Nickel
        } else if content.contains("---") || content.contains(": ") {
            crate::rule_export::ExportFormat::Yaml
        } else if content.contains("# ") || content.contains("## ") {
            crate::rule_export::ExportFormat::Markdown
        } else {
            crate::rule_export::ExportFormat::Nickel // Default
        }
    }
}
