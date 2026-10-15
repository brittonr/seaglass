//! Unified validation rule export/import service
//!
//! Imperative shell: orchestrates export/import by delegating to specialized services.

use super::export_service::ValidationRuleExportService as ExportService;
use super::import_service::ValidationRuleImportService as ImportService;
use super::*;
use seaglass_validation_core::advanced::AdvancedValidationRule;
use std::collections::HashMap;

/// Unified validation rule import/export service
#[derive(Clone)]
pub struct ValidationRuleExportService {
    export_service: ExportService,
    import_service: ImportService,
}

impl ValidationRuleExportService {
    pub fn new() -> Self {
        Self {
            export_service: ExportService::new(),
            import_service: ImportService::new(),
        }
    }

    // Export operations - delegate to export service

    /// Export validation rules to string format with an explicit timestamp.
    pub fn export_rules_at(
        &self,
        rules: &[AdvancedValidationRule],
        options: &ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<String, ValidationRuleExportError> {
        self.export_service
            .export_rules_at(rules, options, exported_at)
    }

    /// Export rules to file (platform-specific implementation) with an explicit timestamp.
    pub fn export_to_file_at(
        &self,
        rules: &[AdvancedValidationRule],
        file_path: &str,
        options: &ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), ValidationRuleExportError> {
        self.export_service
            .export_to_file_at(rules, file_path, options, exported_at)
    }

    /// Bulk export multiple rule collections with an explicit timestamp.
    pub fn bulk_export_at(
        &self,
        rule_collections: &HashMap<String, Vec<AdvancedValidationRule>>,
        base_path: &str,
        options: &ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<String>, ValidationRuleExportError> {
        self.export_service
            .bulk_export_at(rule_collections, base_path, options, exported_at)
    }

    /// Get export preview/summary
    pub fn get_export_preview(
        &self,
        rules: &[AdvancedValidationRule],
        options: &ExportOptions,
    ) -> ExportPreview {
        self.export_service.get_export_preview(rules, options)
    }

    // Import operations - delegate to import service

    /// Import validation rules from string format with explicit backup timestamp.
    pub fn import_rules_at(
        &self,
        data: &str,
        format: ExportFormat,
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<ImportResult, ValidationRuleExportError> {
        self.import_service
            .import_rules_at(data, format, options, existing_rules, backup_timestamp)
    }

    /// Apply imported rules to existing rules based on merge strategy
    pub fn apply_imported_rules(
        &self,
        data: &str,
        format: ExportFormat,
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
    ) -> Result<Vec<AdvancedValidationRule>, ValidationRuleExportError> {
        self.import_service
            .apply_imported_rules(data, format, options, existing_rules)
    }

    /// Import rules from file with explicit backup timestamp.
    pub fn import_from_file_at(
        &self,
        file_path: &str,
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<ImportResult, ValidationRuleExportError> {
        self.import_service.import_from_file_at(
            file_path,
            options,
            existing_rules,
            backup_timestamp,
        )
    }

    /// Import rules from file and return merged output.
    pub fn import_from_file_with_applied_output_at(
        &self,
        file_path: &str,
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<(ImportResult, Vec<AdvancedValidationRule>), ValidationRuleExportError> {
        self.import_service.import_from_file_with_applied_output_at(
            file_path,
            options,
            existing_rules,
            backup_timestamp,
        )
    }

    /// Import rules from URL with explicit backup timestamp.
    pub async fn import_from_url_at(
        &self,
        url: &str,
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<ImportResult, ValidationRuleExportError> {
        self.import_service
            .import_from_url_at(url, options, existing_rules, backup_timestamp)
            .await
    }
}

impl Default for ValidationRuleExportService {
    fn default() -> Self {
        Self::new()
    }
}
