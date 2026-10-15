//! Validation rule editor service
//!
//! Consolidates editor functionality from validation_editor_service.rs

#![allow(dead_code)]
#[cfg(target_arch = "wasm32")]
use dioxus::prelude::spawn;
use dioxus::prelude::Signal;
use dioxus_radio::prelude::Radio;
#[cfg(target_arch = "wasm32")]
use dioxus_signals::WritableExt;
use seaglass_validation_core::advanced::{AdvancedValidationRule, RuleCategory};
use seaglass_validation_viewmodel::validation_editor_logic::{RuleChanges, RuleTemplate};
use seaglass_validation_viewmodel::validation_editor_models::{
    import_validation_rules, parse_validation_rules, ValidationRule, ValidationRulesExport,
};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ValidationEditorError {
    #[error("Editor operation failed: {0}")]
    Operation(String),

    #[error("Rule validation failed: {0}")]
    RuleValidation(String),

    #[error("Template error: {0}")]
    Template(String),
}

/// Service for editing and creating validation rules
pub struct ValidationEditorService {
    // Future: editor configuration, templates, validation schemas
}

impl ValidationEditorService {
    pub fn new() -> Self {
        Self {}
    }

    /// Get validation rules from a specific node (static method for compatibility)
    pub fn get_validation_rules_from_node(
        node_id: &str,
        global_radio: &Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>,
    ) -> Vec<ValidationRule> {
        let state = global_radio.read();
        if let Some(node) = state.pipeline.iter().find(|n| n.id == node_id) {
            parse_validation_rules(&node.validations)
        } else {
            vec![]
        }
    }

    /// Apply validation rules (static method for compatibility)
    ///
    /// This function updates validations on a node through the command history system
    /// to support undo/redo functionality.
    pub fn apply_validation_rules(
        node_id: &str,
        rules: Vec<ValidationRule>,
        mut global_radio: Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>,
        mut command_history: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
    ) -> Result<(), String> {
        use crate::commands::validation_commands::{AddValidationCommand, DeleteValidationCommand};
        use seaglass_validation_viewmodel::validation_editor_models::validation_rules_to_validations;

        // Convert UI rules to core validations
        let new_validations = validation_rules_to_validations(rules);

        // Get existing validation count to delete old ones
        let state = global_radio.read();
        let existing_count = state
            .pipeline
            .iter()
            .find(|n| n.id == node_id)
            .map(|n| n.validations.len())
            .unwrap_or(0);
        drop(state);

        // Delete existing validations in reverse order
        for i in (0..existing_count).rev() {
            let validation_index = match u64::try_from(i) {
                Ok(index) => index,
                Err(_) => {
                    return Err(format!("Validation index {i} does not fit in u64"));
                }
            };
            let cmd = DeleteValidationCommand::new_at(
                node_id.to_string(),
                validation_index,
                crate::time::command_timestamp(),
            );
            if let Err(e) = crate::commands::execute_command(
                Box::new(cmd),
                &mut global_radio,
                &mut command_history,
            ) {
                return Err(format!("Failed to delete validation {i}: {e}"));
            }
        }

        // Add new validations
        for validation in new_validations {
            let cmd = AddValidationCommand::new_at(
                node_id.to_string(),
                validation,
                crate::time::command_timestamp(),
            );
            if let Err(e) = crate::commands::execute_command(
                Box::new(cmd),
                &mut global_radio,
                &mut command_history,
            ) {
                return Err(format!("Failed to add validation: {e}"));
            }
        }

        Ok(())
    }

    /// Clear status after delay (static method)
    ///
    /// Uses Dioxus spawn to asynchronously clear the status signal after a delay.
    /// AIDEV-NOTE: Only works in WASM where gloo_timers is available.
    /// For native builds, this is a no-op (the caller should handle status clearing).
    #[allow(unused_variables)]
    pub fn clear_status_after_delay(
        #[allow(unused_mut)] mut status_signal: Signal<Option<String>>,
        delay_ms: u64,
    ) {
        #[cfg(target_arch = "wasm32")]
        {
            spawn(async move {
                gloo_timers::future::sleep(std::time::Duration::from_millis(delay_ms)).await;
                status_signal.set(None);
            });
        }
        // Native: no-op - Signal requires Dioxus runtime context
        // Callers in native should use alternative approaches if needed
    }

    /// Functional core: build the export structure with explicit metadata.
    pub fn build_rules_export(
        rules: Vec<ValidationRule>,
        exported_at: String,
        node_name: Option<String>,
    ) -> ValidationRulesExport {
        seaglass_validation_viewmodel::validation_editor_logic::build_rules_export(
            rules,
            exported_at,
            node_name,
        )
    }

    /// Imperative shell: export rules to JSON with the current timestamp.
    pub fn export_rules_to_json(rules: Vec<ValidationRule>) -> Result<String, String> {
        let payload = Self::build_rules_export(rules, crate::time::rfc3339_timestamp(), None);
        serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("Failed to serialize rules to JSON: {e}"))
    }

    /// Functional core: format an export filename from parts.
    pub fn format_export_filename(node_name: &str, timestamp: &str) -> String {
        seaglass_validation_viewmodel::validation_editor_logic::format_export_filename(
            node_name, timestamp,
        )
    }

    /// Imperative shell: generate export filename with the current timestamp.
    pub fn generate_export_filename(node_name: &str) -> String {
        let timestamp = crate::time::filename_timestamp();
        Self::format_export_filename(node_name, &timestamp)
    }

    /// Parse import rules (static method)
    ///
    /// Parses validation rules from TOML or JSON format (supports multiple formats).
    pub fn parse_import_rules(import_text: &str) -> Result<Vec<ValidationRule>, String> {
        import_validation_rules(import_text)
            .map(|result| result.rules)
            .map_err(|e| e.to_string())
    }

    /// Count unsaved changes in editor (static method for compatibility)
    ///
    /// Compares current rules with last applied rules to count differences.
    /// Counts additions, deletions, and modifications.
    pub fn count_unsaved_changes(
        validation_rules: &[ValidationRule],
        last_applied_rules: &[ValidationRule],
    ) -> u64 {
        seaglass_validation_viewmodel::validation_editor_logic::count_unsaved_changes(
            validation_rules,
            last_applied_rules,
        )
    }

    /// Get persisted validation rules from localStorage.
    ///
    /// Returns an empty vec if no rules are stored or deserialization fails.
    pub fn get_validation_rules(&self) -> Vec<AdvancedValidationRule> {
        const STORAGE_KEY: &str = "seaglass_validation_rules";
        crate::services::storage::storage::get::<Vec<AdvancedValidationRule>>(STORAGE_KEY)
            .unwrap_or_default()
    }

    /// Import validation rules from JSON
    pub fn import_validation_rules(
        &self,
        json_content: &str,
    ) -> Result<Vec<AdvancedValidationRule>, ValidationEditorError> {
        serde_json::from_str(json_content)
            .map_err(|e| ValidationEditorError::Operation(e.to_string()))
    }

    /// Persist validation rules to localStorage.
    pub fn save_validation_rules(
        &self,
        rules: &[AdvancedValidationRule],
    ) -> Result<(), ValidationEditorError> {
        const STORAGE_KEY: &str = "seaglass_validation_rules";
        crate::services::storage::storage::set(STORAGE_KEY, &rules.to_vec())
            .map_err(|e| ValidationEditorError::Operation(format!("Failed to save rules: {e}")))
    }

    /// Imperative shell: create a rule from template with helper-backed ID and current time.
    pub fn create_rule_from_template(
        &self,
        rule_type: RuleCategory,
        name: String,
        description: String,
    ) -> Result<AdvancedValidationRule, ValidationEditorError> {
        Ok(
            seaglass_validation_viewmodel::validation_editor_logic::build_rule_from_template(
                crate::ids::validation_rule_id(),
                rule_type,
                name,
                description,
                crate::time::command_timestamp(),
            ),
        )
    }

    /// Validate a rule configuration
    pub fn validate_rule(
        &self,
        rule: &AdvancedValidationRule,
    ) -> Result<(), ValidationEditorError> {
        seaglass_validation_viewmodel::validation_editor_logic::validate_rule(rule)
            .map_err(|msg| ValidationEditorError::RuleValidation(msg))
    }

    /// Get available rule templates
    pub fn get_rule_templates(&self) -> Vec<RuleTemplate> {
        seaglass_validation_viewmodel::validation_editor_logic::get_rule_templates()
    }

    /// Clone a rule with modifications
    pub fn clone_rule_with_changes(
        &self,
        original: &AdvancedValidationRule,
        changes: RuleChanges,
    ) -> Result<AdvancedValidationRule, ValidationEditorError> {
        let mut cloned =
            seaglass_validation_viewmodel::validation_editor_logic::clone_rule_with_changes(
                original, changes,
            );
        cloned.id = crate::ids::validation_rule_id();
        self.validate_rule(&cloned)?; // Validate through service (error conversion)
        Ok(cloned)
    }
}

impl Default for ValidationEditorService {
    fn default() -> Self {
        Self::new()
    }
}
