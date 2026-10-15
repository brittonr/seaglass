use super::*;

impl ValidationRuleImportService {
    // Import result processing

    /// Functional core: create an empty import result
    pub(super) fn create_import_result(&self) -> crate::rule_export::ImportResult {
        crate::rule_export::ImportResult {
            success: true,
            imported_count: 0,
            updated_count: 0,
            skipped_count: 0,
            failed_count: 0,
            errors: Vec::new(),
            warnings: Vec::new(),
            backup_path: None,
        }
    }

    /// Imperative shell: create backup file if requested before import.
    pub(super) fn create_backup_if_requested_at(
        &self,
        options: &crate::rule_export::ImportOptions,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        result: &mut crate::rule_export::ImportResult,
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) {
        if options.create_backup && !existing_rules.is_empty() {
            #[cfg(not(target_arch = "wasm32"))]
            {
                match self.create_backup_file_at(existing_rules, backup_timestamp) {
                    Ok(backup_path) => {
                        result.backup_path = Some(backup_path);
                    }
                    Err(e) => {
                        result
                            .warnings
                            .push(format!("Failed to create backup: {e}"));
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                // WASM doesn't support file system operations
                result
                    .warnings
                    .push("Backup creation not supported in browser environment".to_string());
            }
        }
    }

    /// Imperative shell: create a backup file of existing rules before import.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn create_backup_file_at(
        &self,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        backup_timestamp: chrono::DateTime<chrono::Utc>,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        let backup_filename_timestamp = crate::time::filename_timestamp(&backup_timestamp);
        let backup_data = super::archive::serialize_rules_json(existing_rules)?;
        let backup_path =
            super::archive::write_backup_file_atomically(super::archive::BackupWriteRequest {
                timestamp: &backup_filename_timestamp,
                backup_data: &backup_data,
            })?;

        Ok(backup_path.to_string_lossy().to_string())
    }

    /// Functional core: collect existing rule IDs into a set
    pub(super) fn collect_existing_rule_ids(
        &self,
        existing_rules: &[crate::advanced::AdvancedValidationRule],
    ) -> std::collections::HashSet<String> {
        existing_rules.iter().map(|r| r.id.clone()).collect()
    }

    /// Functional core: process imported rules and update result counts
    pub(super) fn process_rules(
        &self,
        imported_rules: &[crate::advanced::AdvancedValidationRule],
        existing_rule_ids: &std::collections::HashSet<String>,
        options: &crate::rule_export::ImportOptions,
        result: &mut crate::rule_export::ImportResult,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        for rule in imported_rules {
            match self.process_single_rule(rule, existing_rule_ids, options) {
                Ok(action) => self.update_result_for_action(result, action),
                Err(e) => {
                    self.handle_rule_error(result, rule, e, options)?;
                }
            }
        }

        Ok(())
    }

    /// Functional core: determine import action for a single rule
    pub(super) fn process_single_rule(
        &self,
        rule: &crate::advanced::AdvancedValidationRule,
        existing_ids: &std::collections::HashSet<String>,
        options: &crate::rule_export::ImportOptions,
    ) -> Result<crate::rule_export::ImportAction, crate::rule_export::ValidationRuleExportError>
    {
        let is_existing = existing_ids.contains(&rule.id);

        match (is_existing, options.merge_strategy) {
            (
                false,
                crate::rule_export::MergeStrategy::Replace
                | crate::rule_export::MergeStrategy::Merge
                | crate::rule_export::MergeStrategy::AddOnly,
            ) => Ok(crate::rule_export::ImportAction::Added),
            (
                true,
                crate::rule_export::MergeStrategy::Replace
                | crate::rule_export::MergeStrategy::Merge
                | crate::rule_export::MergeStrategy::UpdateOnly,
            ) if options.update_existing => Ok(crate::rule_export::ImportAction::Updated),
            (true, crate::rule_export::MergeStrategy::AddOnly) => {
                Ok(crate::rule_export::ImportAction::Skipped)
            }
            (false, crate::rule_export::MergeStrategy::UpdateOnly) => {
                Ok(crate::rule_export::ImportAction::Skipped)
            }
            _ => Ok(crate::rule_export::ImportAction::Skipped),
        }
    }

    /// Functional core: update import result counters for an action
    pub(super) fn update_result_for_action(
        &self,
        result: &mut crate::rule_export::ImportResult,
        action: crate::rule_export::ImportAction,
    ) {
        match action {
            crate::rule_export::ImportAction::Added => result.imported_count += 1,
            crate::rule_export::ImportAction::Updated => result.updated_count += 1,
            crate::rule_export::ImportAction::Skipped => result.skipped_count += 1,
        }
    }

    /// Functional core: handle a rule processing error
    pub(super) fn handle_rule_error(
        &self,
        result: &mut crate::rule_export::ImportResult,
        rule: &crate::advanced::AdvancedValidationRule,
        error: crate::rule_export::ValidationRuleExportError,
        options: &crate::rule_export::ImportOptions,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        result.failed_count += 1;
        result.errors.push(format!("Rule {}: {}", rule.id, error));

        if !options.skip_invalid {
            result.success = false;
            return Err(error);
        }

        Ok(())
    }
}
