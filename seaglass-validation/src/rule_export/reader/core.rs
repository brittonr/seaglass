use super::*;

impl ValidationRuleImportService {
    /// Functional core: create a new import service
    pub fn new() -> Self {
        Self {
            current_version: "1.0.0".to_string(),
        }
    }

    /// Functional core + shell boundary: import validation rules with explicit backup timestamp.
    pub fn import_rules_at(
        &self,
        data: &str,
        format: crate::rule_export::ExportFormat,
        options: &crate::rule_export::ImportOptions,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::rule_export::ImportResult, crate::rule_export::ValidationRuleExportError>
    {
        self.import_rules_with_applied_output_at(
            data,
            format,
            options,
            existing_rules,
            backup_timestamp,
        )
        .map(|(result, _)| result)
    }

    /// Functional core + shell boundary: import validation rules and return merged output.
    pub fn import_rules_with_applied_output_at(
        &self,
        data: &str,
        format: crate::rule_export::ExportFormat,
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
        let rules_payload = self.parse_export_data(data, format)?;

        if options.validate_compatibility {
            self.validate_compatibility(&rules_payload.metadata)?;
        }

        let mut result = self.create_import_result();
        self.create_backup_if_requested_at(options, existing_rules, &mut result, backup_timestamp);

        let existing_rule_ids = self.collect_existing_rule_ids(existing_rules);
        self.process_rules(
            &rules_payload.rules,
            &existing_rule_ids,
            options,
            &mut result,
        )?;
        let merged_rules = self.merge_rules(&rules_payload.rules, existing_rules, options)?;

        Ok((result, merged_rules))
    }

    /// Functional core: apply imported rules to existing rules based on merge strategy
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
        let rules_payload = self.parse_export_data(data, format)?;

        if options.validate_compatibility {
            self.validate_compatibility(&rules_payload.metadata)?;
        }

        self.merge_rules(&rules_payload.rules, existing_rules, options)
    }

    /// Imperative shell: import rules from file with explicit backup timestamp.
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    pub fn import_from_file_at(
        &self,
        file_path: &str,
        options: &crate::rule_export::ImportOptions,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::rule_export::ImportResult, crate::rule_export::ValidationRuleExportError>
    {
        self.import_from_file_with_applied_output_at(
            file_path,
            options,
            existing_rules,
            backup_timestamp,
        )
        .map(|(result, _)| result)
    }

    /// Imperative shell: import rules from file and return merged output.
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    pub fn import_from_file_with_applied_output_at(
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
        #[cfg(target_arch = "wasm32")]
        {
            Err(
                crate::rule_export::ValidationRuleExportError::FileOperation(
                    "File import in browser requires UI integration".to_string(),
                ),
            )
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let content = self.read_file(file_path)?;
            let format = self.detect_format_from_path(file_path)?;
            self.import_rules_with_applied_output_at(
                &content,
                format,
                options,
                existing_rules,
                backup_timestamp,
            )
        }
    }

    /// Imperative shell: import rules from URL with explicit backup timestamp.
    pub async fn import_from_url_at(
        &self,
        url: &str,
        options: &crate::rule_export::ImportOptions,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::rule_export::ImportResult, crate::rule_export::ValidationRuleExportError>
    {
        let content = self.fetch_url_content(url).await?;
        let format = self.detect_format_from_url(url)?;

        self.import_rules_at(&content, format, options, existing_rules, backup_timestamp)
    }
}
