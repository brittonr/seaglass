//! Import service for validation rules
//!
//! Functional core + imperative shell: pure rule deserialization/merge with file I/O operations.
#![allow(dead_code)]

use super::*;
use chrono::{DateTime, Utc};
use seaglass_validation_core::advanced::AdvancedValidationRule;
use std::collections::HashSet;
#[cfg(not(target_arch = "wasm32"))]
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

const MAX_RULE_URL_IMPORT_BYTES: usize = 1024 * 1024;

/// Service for importing validation rules
#[derive(Clone)]
pub struct ValidationRuleImportService {
    current_version: String,
}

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
        format: ExportFormat,
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: DateTime<Utc>,
    ) -> Result<ImportResult, ValidationRuleExportError> {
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
        format: ExportFormat,
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: DateTime<Utc>,
    ) -> Result<(ImportResult, Vec<AdvancedValidationRule>), ValidationRuleExportError> {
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
        format: ExportFormat,
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
    ) -> Result<Vec<AdvancedValidationRule>, ValidationRuleExportError> {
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
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: DateTime<Utc>,
    ) -> Result<ImportResult, ValidationRuleExportError> {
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
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: DateTime<Utc>,
    ) -> Result<(ImportResult, Vec<AdvancedValidationRule>), ValidationRuleExportError> {
        #[cfg(target_arch = "wasm32")]
        {
            Err(ValidationRuleExportError::FileOperation(
                "File import in browser requires UI integration".to_string(),
            ))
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
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: DateTime<Utc>,
    ) -> Result<ImportResult, ValidationRuleExportError> {
        validate_rule_import_url(url)?;
        let content = self.fetch_url_content(url).await?;
        let format = self.detect_format_from_url(url)?;

        self.import_rules_at(&content, format, options, existing_rules, backup_timestamp)
    }

    // Private helper methods for parsing and validation

    /// Functional core: parse export data from string by format
    fn parse_export_data(
        &self,
        data: &str,
        format: ExportFormat,
    ) -> Result<ValidationRuleExport, ValidationRuleExportError> {
        match format {
            ExportFormat::Json => self.parse_json(data),
            ExportFormat::Yaml => self.parse_yaml(data),
            ExportFormat::Markdown => self.parse_markdown(data),
            ExportFormat::Nickel => self.parse_nickel(data),
        }
    }

    /// Functional core: parse Nickel export data
    fn parse_nickel(&self, data: &str) -> Result<ValidationRuleExport, ValidationRuleExportError> {
        validate_nickel_rule_import_source(data)?;
        seaglass_config_nickel::evaluate_str::<ValidationRuleExport>(data)
            .map_err(|e| ValidationRuleExportError::Deserialization(e.to_string()))
    }

    /// Functional core: parse JSON export data
    fn parse_json(&self, data: &str) -> Result<ValidationRuleExport, ValidationRuleExportError> {
        serde_json::from_str(data)
            .map_err(|e| ValidationRuleExportError::Deserialization(e.to_string()))
    }

    /// Functional core: parse YAML export data.
    fn parse_yaml(&self, data: &str) -> Result<ValidationRuleExport, ValidationRuleExportError> {
        serde_yaml::from_str(data)
            .map_err(|e| ValidationRuleExportError::Deserialization(e.to_string()))
    }

    /// Functional core: parse Markdown export data (not supported)
    fn parse_markdown(
        &self,
        _data: &str,
    ) -> Result<ValidationRuleExport, ValidationRuleExportError> {
        Err(ValidationRuleExportError::UnsupportedFormat(
            "Markdown import not supported".to_string(),
        ))
    }

    /// Functional core: validate version compatibility of export metadata
    fn validate_compatibility(
        &self,
        metadata: &ExportMetadata,
    ) -> Result<(), ValidationRuleExportError> {
        if metadata.version != self.current_version {
            return Err(ValidationRuleExportError::VersionCompatibility(format!(
                "Export version {} not compatible with current version {}",
                metadata.version, self.current_version
            )));
        }

        Ok(())
    }

    // Merge strategy implementation

    /// Functional core: merge imported rules with existing rules based on strategy
    fn merge_rules(
        &self,
        imported_rules: &[AdvancedValidationRule],
        existing_rules: &[AdvancedValidationRule],
        options: &ImportOptions,
    ) -> Result<Vec<AdvancedValidationRule>, ValidationRuleExportError> {
        match options.merge_strategy {
            MergeStrategy::Replace => Ok(imported_rules.to_vec()),
            MergeStrategy::Merge => self.merge_strategy_merge(imported_rules, existing_rules),
            MergeStrategy::AddOnly => self.merge_strategy_add_only(imported_rules, existing_rules),
            MergeStrategy::UpdateOnly => {
                self.merge_strategy_update_only(imported_rules, existing_rules)
            }
        }
    }

    /// Functional core: merge strategy — update existing, add new
    fn merge_strategy_merge(
        &self,
        imported_rules: &[AdvancedValidationRule],
        existing_rules: &[AdvancedValidationRule],
    ) -> Result<Vec<AdvancedValidationRule>, ValidationRuleExportError> {
        let mut final_rules = existing_rules.to_vec();

        for imported_rule in imported_rules {
            if let Some(existing_index) = self.find_rule_index(&final_rules, &imported_rule.id) {
                final_rules[existing_index] = imported_rule.clone();
            } else {
                final_rules.push(imported_rule.clone());
            }
        }

        Ok(final_rules)
    }

    /// Functional core: merge strategy — only add new rules
    fn merge_strategy_add_only(
        &self,
        imported_rules: &[AdvancedValidationRule],
        existing_rules: &[AdvancedValidationRule],
    ) -> Result<Vec<AdvancedValidationRule>, ValidationRuleExportError> {
        let mut final_rules = existing_rules.to_vec();
        let existing_rule_ids = self.collect_existing_rule_ids(existing_rules);

        for imported_rule in imported_rules {
            if !existing_rule_ids.contains(&imported_rule.id) {
                final_rules.push(imported_rule.clone());
            }
        }

        Ok(final_rules)
    }

    /// Functional core: merge strategy — only update existing rules
    fn merge_strategy_update_only(
        &self,
        imported_rules: &[AdvancedValidationRule],
        existing_rules: &[AdvancedValidationRule],
    ) -> Result<Vec<AdvancedValidationRule>, ValidationRuleExportError> {
        let mut final_rules = existing_rules.to_vec();

        for imported_rule in imported_rules {
            if let Some(existing_index) = self.find_rule_index(&final_rules, &imported_rule.id) {
                final_rules[existing_index] = imported_rule.clone();
            }
        }

        Ok(final_rules)
    }

    // Import result processing

    /// Functional core: create an empty import result
    fn create_import_result(&self) -> ImportResult {
        ImportResult {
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
    fn create_backup_if_requested_at(
        &self,
        options: &ImportOptions,
        existing_rules: &[AdvancedValidationRule],
        result: &mut ImportResult,
        backup_timestamp: DateTime<Utc>,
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
    fn create_backup_file_at(
        &self,
        existing_rules: &[AdvancedValidationRule],
        backup_timestamp: DateTime<Utc>,
    ) -> Result<String, ValidationRuleExportError> {
        let backup_filename_timestamp =
            seaglass_validation_core::time::filename_timestamp(&backup_timestamp);
        let backup_data = serialize_rules_json(existing_rules)?;
        let backup_path = write_backup_file_atomically(BackupWriteRequest {
            timestamp: &backup_filename_timestamp,
            backup_data: &backup_data,
        })?;

        Ok(backup_path.to_string_lossy().to_string())
    }

    /// Functional core: collect existing rule IDs into a set
    fn collect_existing_rule_ids(
        &self,
        existing_rules: &[AdvancedValidationRule],
    ) -> HashSet<String> {
        existing_rules.iter().map(|r| r.id.clone()).collect()
    }

    /// Functional core: process imported rules and update result counts
    fn process_rules(
        &self,
        imported_rules: &[AdvancedValidationRule],
        existing_rule_ids: &HashSet<String>,
        options: &ImportOptions,
        result: &mut ImportResult,
    ) -> Result<(), ValidationRuleExportError> {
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
    fn process_single_rule(
        &self,
        rule: &AdvancedValidationRule,
        existing_ids: &HashSet<String>,
        options: &ImportOptions,
    ) -> Result<ImportAction, ValidationRuleExportError> {
        let is_existing = existing_ids.contains(&rule.id);

        match (is_existing, options.merge_strategy) {
            (false, MergeStrategy::Replace | MergeStrategy::Merge | MergeStrategy::AddOnly) => {
                Ok(ImportAction::Added)
            }
            (true, MergeStrategy::Replace | MergeStrategy::Merge | MergeStrategy::UpdateOnly)
                if options.update_existing =>
            {
                Ok(ImportAction::Updated)
            }
            (true, MergeStrategy::AddOnly) => Ok(ImportAction::Skipped),
            (false, MergeStrategy::UpdateOnly) => Ok(ImportAction::Skipped),
            _ => Ok(ImportAction::Skipped),
        }
    }

    /// Functional core: update import result counters for an action
    fn update_result_for_action(&self, result: &mut ImportResult, action: ImportAction) {
        match action {
            ImportAction::Added => {
                result.imported_count = result.imported_count.saturating_add(1);
            }
            ImportAction::Updated => {
                result.updated_count = result.updated_count.saturating_add(1);
            }
            ImportAction::Skipped => {
                result.skipped_count = result.skipped_count.saturating_add(1);
            }
        }
    }

    /// Functional core: handle a rule processing error
    fn handle_rule_error(
        &self,
        result: &mut ImportResult,
        rule: &AdvancedValidationRule,
        error: ValidationRuleExportError,
        options: &ImportOptions,
    ) -> Result<(), ValidationRuleExportError> {
        result.failed_count = result.failed_count.saturating_add(1);
        result.errors.push(format!("Rule {}: {}", rule.id, error));

        if !options.skip_invalid {
            result.success = false;
            return Err(error);
        }

        Ok(())
    }

    // File operations and format detection

    /// Imperative shell: read file from disk
    #[cfg(not(target_arch = "wasm32"))]
    fn read_file(&self, file_path: &str) -> Result<String, ValidationRuleExportError> {
        std::fs::read_to_string(file_path)
            .map_err(|e| ValidationRuleExportError::FileOperation(e.to_string()))
    }

    /// Functional core: detect export format from file extension
    fn detect_format_from_path(
        &self,
        path: &str,
    ) -> Result<ExportFormat, ValidationRuleExportError> {
        let extension = std::path::Path::new(path)
            .extension()
            .and_then(|ext| ext.to_str())
            .ok_or_else(|| {
                ValidationRuleExportError::UnsupportedFormat("No file extension found".to_string())
            })?;

        ExportFormat::from_extension(extension)
    }

    /// Functional core: detect export format from URL extension
    fn detect_format_from_url(&self, url: &str) -> Result<ExportFormat, ValidationRuleExportError> {
        if url.ends_with(".ncl") {
            Ok(ExportFormat::Nickel)
        } else if url.ends_with(".json") {
            Ok(ExportFormat::Json)
        } else if url.ends_with(".yaml") || url.ends_with(".yml") {
            Ok(ExportFormat::Yaml)
        } else {
            // Default to JSON for URLs without clear extension
            Ok(ExportFormat::Json)
        }
    }

    /// Imperative shell: fetch content from a URL
    async fn fetch_url_content(&self, _url: &str) -> Result<String, ValidationRuleExportError> {
        #[cfg(target_arch = "wasm32")]
        {
            self.fetch_url_wasm(_url).await
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            Err(ValidationRuleExportError::FileOperation(
                "URL import not implemented for native platforms".to_string(),
            ))
        }
    }

    /// Imperative shell: fetch URL content via browser fetch API
    #[cfg(target_arch = "wasm32")]
    async fn fetch_url_wasm(&self, url: &str) -> Result<String, ValidationRuleExportError> {
        let window = self.get_window()?;
        let response = self.fetch_response(&window, url).await?;
        validate_wasm_response(&response)?;
        let text = self.extract_text_from_response(response).await?;
        validate_url_import_body_size(text.as_bytes().len())?;

        Ok(text)
    }

    /// Imperative shell: get browser window object
    #[cfg(target_arch = "wasm32")]
    fn get_window(&self) -> Result<web_sys::Window, ValidationRuleExportError> {
        web_sys::window()
            .ok_or_else(|| ValidationRuleExportError::FileOperation("No window object".to_string()))
    }

    /// Imperative shell: fetch HTTP response from browser
    #[cfg(target_arch = "wasm32")]
    async fn fetch_response(
        &self,
        window: &web_sys::Window,
        url: &str,
    ) -> Result<web_sys::Response, ValidationRuleExportError> {
        use wasm_bindgen_futures::JsFuture;

        let resp_value = JsFuture::from(window.fetch_with_str(url))
            .await
            .map_err(|_| ValidationRuleExportError::FileOperation("Fetch failed".to_string()))?;

        resp_value
            .dyn_into()
            .map_err(|_| ValidationRuleExportError::FileOperation("Invalid response".to_string()))
    }

    /// Imperative shell: extract text content from browser response
    #[cfg(target_arch = "wasm32")]
    async fn extract_text_from_response(
        &self,
        resp: web_sys::Response,
    ) -> Result<String, ValidationRuleExportError> {
        use wasm_bindgen_futures::JsFuture;

        let text_promise = resp.text().map_err(|_| {
            ValidationRuleExportError::FileOperation("Failed to get text".to_string())
        })?;

        let text_value = JsFuture::from(text_promise).await.map_err(|_| {
            ValidationRuleExportError::FileOperation("Failed to read text".to_string())
        })?;

        text_value.as_string().ok_or_else(|| {
            ValidationRuleExportError::FileOperation("Invalid text content".to_string())
        })
    }

    // Utility methods

    /// Functional core: find index of a rule by ID
    fn find_rule_index(&self, rules: &[AdvancedValidationRule], id: &str) -> Option<usize> {
        rules.iter().position(|r| r.id == id)
    }
}

fn validate_rule_import_url(url: &str) -> Result<(), ValidationRuleExportError> {
    if url.trim().len() != url.len() || url.contains(['\n', '\r']) {
        return Err(ValidationRuleExportError::FileOperation(
            "Rule URL import rejected malformed URL".to_string(),
        ));
    }

    let lowercase_url = url.to_ascii_lowercase();
    let is_allowed_scheme =
        lowercase_url.starts_with("https://") || lowercase_url.starts_with("http://");
    if !is_allowed_scheme {
        return Err(ValidationRuleExportError::FileOperation(
            "Rule URL import only supports http:// and https:// URLs".to_string(),
        ));
    }

    Ok(())
}

fn validate_url_import_body_size(body_bytes: usize) -> Result<(), ValidationRuleExportError> {
    if body_bytes > MAX_RULE_URL_IMPORT_BYTES {
        return Err(ValidationRuleExportError::FileOperation(format!(
            "Rule URL import response exceeds {MAX_RULE_URL_IMPORT_BYTES} byte limit"
        )));
    }

    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn validate_wasm_response(resp: &web_sys::Response) -> Result<(), ValidationRuleExportError> {
    if !resp.ok() {
        return Err(ValidationRuleExportError::FileOperation(format!(
            "Rule URL import failed with HTTP status {}",
            resp.status()
        )));
    }

    let content_type = resp
        .headers()
        .get("content-type")
        .map_err(|_| {
            ValidationRuleExportError::FileOperation(
                "Rule URL import could not read response content type".to_string(),
            )
        })?
        .unwrap_or_default();

    validate_rule_import_content_type(&content_type)
}

fn validate_rule_import_content_type(content_type: &str) -> Result<(), ValidationRuleExportError> {
    debug_assert!(!MAX_RULE_URL_IMPORT_BYTES.eq(&0));
    let normalized = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    debug_assert!(normalized.len() <= content_type.len());
    let is_accepted = matches!(
        normalized.as_str(),
        "application/json"
            | "application/yaml"
            | "application/x-yaml"
            | "text/yaml"
            | "application/x-nickel"
            | "text/plain"
    );

    if !is_accepted {
        return Err(ValidationRuleExportError::FileOperation(format!(
            "Rule URL import rejected content type: {content_type}"
        )));
    }

    Ok(())
}

impl Default for ValidationRuleImportService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
static BACKUP_UNIQUE_SUFFIX: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
const BACKUP_LINK_ATTEMPTS: usize = 16;

/// Imperative shell: atomically write a validation-rule backup in the platform temp directory.
/// Reads `std::env::temp_dir()` which is an environment I/O operation.
#[cfg(not(target_arch = "wasm32"))]
struct BackupWriteRequest<'a> {
    timestamp: &'a str,
    backup_data: &'a str,
}

#[cfg(not(target_arch = "wasm32"))]
fn write_backup_file_atomically(
    request: BackupWriteRequest<'_>,
) -> Result<PathBuf, ValidationRuleExportError> {
    let backup_dir = std::env::temp_dir();
    write_backup_file_atomically_in(&backup_dir, request)
}

#[cfg(not(target_arch = "wasm32"))]
fn write_backup_file_atomically_in(
    backup_dir: &Path,
    request: BackupWriteRequest<'_>,
) -> Result<PathBuf, ValidationRuleExportError> {
    debug_assert!(BACKUP_LINK_ATTEMPTS > 0);
    debug_assert!(!request.timestamp.is_empty());
    fs::create_dir_all(backup_dir)
        .map_err(|error| backup_file_error("create backup directory", backup_dir, error))?;

    let data_hash = backup_data_hash(request.backup_data);
    for _ in 0..BACKUP_LINK_ATTEMPTS {
        let unique_suffix = next_backup_unique_suffix();
        let parts = BackupPathParts {
            timestamp: request.timestamp,
            data_hash: &data_hash,
            unique_suffix: &unique_suffix,
        };
        let backup_path = build_backup_path(backup_dir, parts);
        let staging_path = build_staging_backup_path(backup_dir, parts);

        write_staging_backup(&staging_path, request.backup_data)?;
        match fs::hard_link(&staging_path, &backup_path) {
            Ok(()) => {
                remove_staging_backup(&staging_path)?;
                return Ok(backup_path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                remove_staging_backup(&staging_path)?;
            }
            Err(error) => {
                if let Err(cleanup_error) = fs::remove_file(&staging_path) {
                    return Err(backup_file_error(
                        "remove staging backup after publish failure",
                        &staging_path,
                        cleanup_error,
                    ));
                }
                return Err(backup_file_error("publish backup", &backup_path, error));
            }
        }
    }

    Err(ValidationRuleExportError::FileOperation(format!(
        "Failed to create unique validation-rule backup after {BACKUP_LINK_ATTEMPTS} attempts"
    )))
}

#[cfg(not(target_arch = "wasm32"))]
fn write_staging_backup(
    staging_path: &Path,
    backup_data: &str,
) -> Result<(), ValidationRuleExportError> {
    debug_assert!(staging_path.file_name().is_some());
    debug_assert!(!backup_data.is_empty());
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staging_path)
        .map_err(|error| backup_file_error("create staging backup", staging_path, error))?;

    let write_result = file
        .write_all(backup_data.as_bytes())
        .and_then(|()| file.sync_all());
    if let Err(error) = write_result {
        if let Err(cleanup_error) = fs::remove_file(staging_path) {
            return Err(backup_file_error(
                "remove staging backup after write failure",
                staging_path,
                cleanup_error,
            ));
        }
        return Err(backup_file_error(
            "write staging backup",
            staging_path,
            error,
        ));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn remove_staging_backup(staging_path: &Path) -> Result<(), ValidationRuleExportError> {
    fs::remove_file(staging_path)
        .map_err(|error| backup_file_error("remove staging backup", staging_path, error))
}

#[cfg(not(target_arch = "wasm32"))]
fn backup_file_error(
    action: &str,
    path: &Path,
    error: std::io::Error,
) -> ValidationRuleExportError {
    ValidationRuleExportError::FileOperation(format!(
        "Failed to {action} at {}: {error}",
        path.display()
    ))
}

#[derive(Clone, Copy)]
struct BackupPathParts<'a> {
    timestamp: &'a str,
    data_hash: &'a str,
    unique_suffix: &'a str,
}

/// Functional core: generate a collision-resistant backup file path.
#[cfg(not(target_arch = "wasm32"))]
fn build_backup_path(backup_dir: &Path, parts: BackupPathParts<'_>) -> PathBuf {
    backup_dir.join(format!(
        "validation_rules_backup_{}_{}_{}.json",
        parts.timestamp, parts.data_hash, parts.unique_suffix
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn build_staging_backup_path(backup_dir: &Path, parts: BackupPathParts<'_>) -> PathBuf {
    backup_dir.join(format!(
        ".validation_rules_backup_{}_{}_{}.tmp",
        parts.timestamp, parts.data_hash, parts.unique_suffix
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn backup_data_hash(backup_data: &str) -> String {
    let hash = blake3::hash(backup_data.as_bytes());
    hash.to_hex().as_str()[..16].to_string()
}

#[cfg(not(target_arch = "wasm32"))]
fn next_backup_unique_suffix() -> String {
    let counter = BACKUP_UNIQUE_SUFFIX.fetch_add(1, Ordering::Relaxed);
    format!("{:x}_{counter:x}", std::process::id())
}

/// Functional core: serialize validation rules to pretty-printed JSON
fn serialize_rules_json(
    rules: &[AdvancedValidationRule],
) -> Result<String, ValidationRuleExportError> {
    serde_json::to_string_pretty(rules)
        .map_err(|e| ValidationRuleExportError::Serialization(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn backup_writer_creates_unique_recovery_files_for_same_timestamp() {
        let backup_dir = std::env::temp_dir().join(format!(
            "seaglass_validation_backup_test_{}",
            next_backup_unique_suffix()
        ));
        fs::create_dir_all(&backup_dir).expect("test backup directory should be created");
        let backup_data = r#"[{"id":"rule-1","name":"Existing rule"}]"#;
        let timestamp = "20260505T123736Z";

        let first_path = write_backup_file_atomically_in(
            &backup_dir,
            BackupWriteRequest {
                timestamp,
                backup_data,
            },
        )
        .expect("first backup should be written");
        let second_path = write_backup_file_atomically_in(
            &backup_dir,
            BackupWriteRequest {
                timestamp,
                backup_data,
            },
        )
        .expect("second backup should be written");

        assert_ne!(first_path, second_path);
        assert_eq!(
            fs::read_to_string(&first_path).expect("first backup should be readable"),
            backup_data
        );
        assert_eq!(
            fs::read_to_string(&second_path).expect("second backup should be readable"),
            backup_data
        );
        let data_hash = backup_data_hash(backup_data);
        assert!(first_path.to_string_lossy().contains(&data_hash));
        assert!(second_path.to_string_lossy().contains(&data_hash));
        let staging_entries = fs::read_dir(&backup_dir)
            .expect("test backup directory should be readable")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(staging_entries, 0);

        fs::remove_dir_all(&backup_dir).expect("test backup directory should be removed");
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn staging_backup_creation_is_exclusive() {
        let backup_dir = std::env::temp_dir().join(format!(
            "seaglass_validation_backup_test_{}",
            next_backup_unique_suffix()
        ));
        fs::create_dir_all(&backup_dir).expect("test backup directory should be created");
        let staging_path = backup_dir.join("exclusive.tmp");

        write_staging_backup(&staging_path, "original").expect("staging backup should be written");
        let error = write_staging_backup(&staging_path, "replacement")
            .expect_err("existing staging file should not be overwritten");

        assert!(error.to_string().contains("create staging backup"));
        assert_eq!(
            fs::read_to_string(&staging_path).expect("staging backup should be readable"),
            "original"
        );

        fs::remove_dir_all(&backup_dir).expect("test backup directory should be removed");
    }

    #[test]
    fn rule_import_url_policy_accepts_http_and_https() {
        assert!(validate_rule_import_url("https://example.test/rules.json").is_ok());
        assert!(validate_rule_import_url("http://localhost/rules.ncl").is_ok());
    }

    #[test]
    fn rule_import_url_policy_rejects_unsupported_schemes() {
        let error = validate_rule_import_url("file:///tmp/rules.json").unwrap_err();

        assert!(error
            .to_string()
            .contains("only supports http:// and https://"));
    }

    #[test]
    fn rule_import_url_policy_rejects_malformed_urls() {
        let error = validate_rule_import_url(" https://example.test/rules.json").unwrap_err();

        assert!(error.to_string().contains("malformed URL"));
    }

    #[test]
    fn rule_import_body_budget_rejects_oversized_responses() {
        let error =
            validate_url_import_body_size(MAX_RULE_URL_IMPORT_BYTES.saturating_add(1)).unwrap_err();

        assert!(error.to_string().contains("exceeds"));
    }

    #[test]
    fn rule_import_body_budget_accepts_limit_boundary() {
        assert!(validate_url_import_body_size(MAX_RULE_URL_IMPORT_BYTES).is_ok());
    }

    #[test]
    fn rule_import_content_type_policy_accepts_export_formats() {
        assert!(validate_rule_import_content_type("application/json; charset=utf-8").is_ok());
        assert!(validate_rule_import_content_type("application/x-nickel").is_ok());
        assert!(validate_rule_import_content_type("application/yaml").is_ok());
    }

    #[test]
    fn rule_import_content_type_policy_rejects_html_and_missing_types() {
        let html_error = validate_rule_import_content_type("text/html").unwrap_err();
        let missing_error = validate_rule_import_content_type("").unwrap_err();

        assert!(html_error.to_string().contains("rejected content type"));
        assert!(missing_error.to_string().contains("rejected content type"));
    }
}
