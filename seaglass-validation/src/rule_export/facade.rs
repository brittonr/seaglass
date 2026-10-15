//! Unified validation rule export/import service
//!
//! Imperative shell: orchestrates export/import by delegating to specialized services.

/// Unified validation rule import/export service
#[derive(Clone)]
pub struct ValidationRuleExportService {
    export_service: super::export_service::ValidationRuleExportService,
    import_service: super::import_service::ValidationRuleImportService,
}

impl ValidationRuleExportService {
    pub fn new() -> Self {
        Self {
            export_service: super::export_service::ValidationRuleExportService::new(),
            import_service: super::import_service::ValidationRuleImportService::new(),
        }
    }

    // Export operations - delegate to export service

    /// Export validation rules to string format with an explicit timestamp.
    pub fn export_rules_at(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        self.export_service
            .export_rules_at(rules, options, exported_at)
    }

    /// Export rules to file (platform-specific implementation) with an explicit timestamp.
    pub fn export_to_file_at(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        file_path: &str,
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        self.export_service
            .export_to_file_at(rules, file_path, options, exported_at)
    }

    /// Bulk export multiple rule collections with an explicit timestamp.
    pub fn bulk_export_at(
        &self,
        rule_collections: &std::collections::HashMap<
            String,
            Vec<crate::advanced::AdvancedValidationRule>,
        >,
        base_path: &str,
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<String>, crate::rule_export::ValidationRuleExportError> {
        self.export_service
            .bulk_export_at(rule_collections, base_path, options, exported_at)
    }

    /// Get export preview/summary
    pub fn get_export_preview(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        options: &crate::rule_export::ExportOptions,
    ) -> crate::rule_export::ExportPreview {
        self.export_service.get_export_preview(rules, options)
    }

    // Import operations - delegate to import service

    /// Import validation rules from string format with explicit backup timestamp.
    pub fn import_rules_at(
        &self,
        data: &str,
        format: crate::rule_export::ExportFormat,
        options: &crate::rule_export::ImportOptions,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::rule_export::ImportResult, crate::rule_export::ValidationRuleExportError>
    {
        self.import_service
            .import_rules_at(data, format, options, existing_rules, backup_timestamp)
    }

    /// Apply imported rules to existing rules based on merge strategy
    pub fn apply_imported_rules(
        &self,
        data: &str,
        format: crate::rule_export::ExportFormat,
        options: &crate::rule_export::ImportOptions,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
    ) -> Result<
        Vec<crate::advanced::AdvancedValidationRule>,
        crate::rule_export::ValidationRuleExportError,
    > {
        self.import_service
            .apply_imported_rules(data, format, options, existing_rules)
    }

    /// Import rules from file with explicit backup timestamp.
    pub fn import_from_file_at(
        &self,
        file_path: &str,
        options: &crate::rule_export::ImportOptions,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::rule_export::ImportResult, crate::rule_export::ValidationRuleExportError>
    {
        self.import_service.import_from_file_at(
            file_path,
            options,
            existing_rules,
            backup_timestamp,
        )
    }

    /// Import rules from file and return merged output.
    pub(crate) fn import_from_file_with_applied_output_at(
        &self,
        file_path: &str,
        options: &crate::rule_export::ImportOptions,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<
        (
            crate::rule_export::ImportResult,
            Vec<crate::advanced::AdvancedValidationRule>,
        ),
        crate::rule_export::ValidationRuleExportError,
    > {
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
        options: &crate::rule_export::ImportOptions,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::rule_export::ImportResult, crate::rule_export::ValidationRuleExportError>
    {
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
