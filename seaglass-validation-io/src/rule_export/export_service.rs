//! Export service for validation rules
//!
//! Functional core + imperative shell: pure rule serialization with file I/O operations.

use super::*;
use crate::rule_export::markdown_escape::escape_markdown_text;
use chrono::{DateTime, Utc};
use seaglass_validation_core::advanced::{AdvancedValidationRule, RuleCategory};
use std::collections::{BTreeMap, HashMap};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

const DATA_QUALITY_DEPENDENCY_COUNT: usize = 1;
const CROSS_PIPELINE_DEPENDENCY_COUNT: usize = 4;
const METADATA_ESTIMATE_BYTES: usize = 500;
const DEPENDENCY_ESTIMATE_PER_RULE_BYTES: usize = 50;
const JSON_RULE_ESTIMATE_BYTES: usize = 250;
const YAML_RULE_ESTIMATE_BYTES: usize = 280;
const MARKDOWN_RULE_ESTIMATE_BYTES: usize = 200;
const NICKEL_RULE_ESTIMATE_BYTES: usize = 300;

/// Service for exporting validation rules
#[derive(Clone)]
pub struct ValidationRuleExportService {
    current_version: String,
}

impl ValidationRuleExportService {
    /// Functional core: create a new export service
    pub fn new() -> Self {
        Self {
            current_version: "1.0.0".to_string(),
        }
    }

    /// Export validation rules to string format with an explicit timestamp.
    pub fn export_rules_at(
        &self,
        rules: &[AdvancedValidationRule],
        options: &ExportOptions,
        exported_at: DateTime<Utc>,
    ) -> Result<String, ValidationRuleExportError> {
        let rules_payload = self.create_export_data(rules, options, exported_at)?;

        match options.format {
            ExportFormat::Json => self.export_json(&rules_payload, options.pretty_print),
            ExportFormat::Yaml => self.export_yaml(&rules_payload),
            ExportFormat::Markdown => Ok(self.export_markdown(rules)),
            ExportFormat::Nickel => self.export_nickel(&rules_payload),
        }
    }

    /// Export rules to file with an explicit timestamp.
    pub fn export_to_file_at(
        &self,
        rules: &[AdvancedValidationRule],
        file_path: &str,
        options: &ExportOptions,
        exported_at: DateTime<Utc>,
    ) -> Result<(), ValidationRuleExportError> {
        let content = self.export_rules_at(rules, options, exported_at)?;

        #[cfg(target_arch = "wasm32")]
        {
            self.download_file(&content, file_path, options.format)?;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.write_file(&content, file_path)?;
        }

        Ok(())
    }

    /// Bulk export multiple rule collections to files with an explicit timestamp.
    pub fn bulk_export_at(
        &self,
        rule_collections: &HashMap<String, Vec<AdvancedValidationRule>>,
        base_path: &str,
        options: &ExportOptions,
        exported_at: DateTime<Utc>,
    ) -> Result<Vec<String>, ValidationRuleExportError> {
        let collection_count = rule_collections.len();
        let mut written_file_paths = Vec::with_capacity(collection_count);

        let mut collections: Vec<_> = rule_collections.iter().collect();
        collections.sort_by_key(|(name, _)| *name);

        for (collection_name, rules) in collections {
            let file_path = self.generate_collection_path(base_path, collection_name, options);
            let collection_options = self.create_collection_options(options, collection_name);

            self.export_to_file_at(rules, &file_path, &collection_options, exported_at)?;
            written_file_paths.push(file_path);
        }

        Ok(written_file_paths)
    }

    /// Functional core: get export preview/summary
    pub fn get_export_preview(
        &self,
        rules: &[AdvancedValidationRule],
        options: &ExportOptions,
    ) -> ExportPreview {
        let rule_types = self.count_rule_types(rules);
        let estimated_size_bytes = self.estimate_export_size(rules, options);

        ExportPreview {
            rule_count: rules.len(),
            rule_types,
            estimated_size_bytes,
            format: options.format,
            includes_metadata: options.include_metadata,
            includes_dependencies: options.include_dependencies,
        }
    }

    // Private helper methods for export data creation

    /// Functional core: create export data structure from rules and options
    fn create_export_data(
        &self,
        rules: &[AdvancedValidationRule],
        options: &ExportOptions,
        exported_at: DateTime<Utc>,
    ) -> Result<ValidationRuleExport, ValidationRuleExportError> {
        let metadata = self.create_metadata(rules, options, exported_at);

        Ok(ValidationRuleExport {
            metadata,
            rules: rules.to_vec(),
            collections: self.extract_collections(rules),
            dependencies: self.analyze_dependencies(rules),
        })
    }

    /// Functional core: create export metadata from rules and options
    fn create_metadata(
        &self,
        rules: &[AdvancedValidationRule],
        options: &ExportOptions,
        exported_at: DateTime<Utc>,
    ) -> ExportMetadata {
        let rule_types = self.count_rule_types(rules);
        let checksum = self.compute_checksum(rules);

        ExportMetadata {
            version: self.current_version.clone(),
            created_at: exported_at,
            seaglass_version: option_env!("CARGO_PKG_VERSION")
                .unwrap_or("0.1.0")
                .to_string(),
            description: options.description.clone(),
            tags: options.tags.clone(),
            source: options.source.clone(),
            author: options.author.clone(),
            rule_count: rules.len(),
            rule_types: rule_types
                .into_iter()
                .map(|(k, v)| (format!("{k:?}"), v))
                .collect::<BTreeMap<_, _>>(),
            checksum: Some(checksum),
        }
    }

    /// Functional core: compute a checksum of the rules for integrity verification.
    ///
    /// Uses BLAKE3 for deterministic hashing of rule IDs and key fields to detect
    /// changes or corruption. Stable across platforms and Rust versions.
    fn compute_checksum(&self, rules: &[AdvancedValidationRule]) -> String {
        let mut hasher = blake3::Hasher::new();

        // Hash each rule's essential fields in a deterministic order
        for rule in rules {
            hasher.update(rule.id.as_bytes());
            hasher.update(rule.name.as_bytes());
            hasher.update(rule.description.as_bytes());
            // Hash rule_type via Debug repr (stable enum discriminant)
            hasher.update(format!("{:?}", std::mem::discriminant(&rule.rule_type)).as_bytes());
            hasher.update(&[u8::from(rule.enabled)]);
            // Hash tags
            for tag in &rule.tags {
                hasher.update(tag.as_bytes());
            }
        }

        // Format as hex string (truncate to u64 for compatibility)
        let hash = hasher.finalize();
        let bytes: [u8; 8] = match hash.as_bytes()[..8].try_into() {
            Ok(b) => b,
            Err(_) => [0; 8],
        };
        let val = u64::from_le_bytes(bytes);
        format!("{val:016x}")
    }

    /// Functional core: extract tag-based collections from rules
    fn extract_collections(
        &self,
        rules: &[AdvancedValidationRule],
    ) -> BTreeMap<String, Vec<String>> {
        let mut collections = BTreeMap::new();

        for rule in rules {
            for tag in &rule.tags {
                collections
                    .entry(tag.clone())
                    .or_insert_with(Vec::new)
                    .push(rule.id.clone());
            }
        }

        collections
    }

    /// Functional core: analyze dependencies for each rule.
    /// Returns a map of rule_id -> dependencies.
    /// Dependencies include columns, nodes, and pipelines that a rule references.
    fn analyze_dependencies(
        &self,
        rules: &[AdvancedValidationRule],
    ) -> BTreeMap<String, Vec<String>> {
        let mut dependency_entries = Vec::with_capacity(rules.len());

        for rule in rules {
            let column_dependency_count = rule.applies_to_columns.len();
            let node_dependency_count = rule.applies_to_nodes.len();
            let data_quality_dependency_count = if rule.data_quality_rule.is_some() {
                DATA_QUALITY_DEPENDENCY_COUNT
            } else {
                0
            };
            let cross_pipeline_dependency_count = if rule.cross_pipeline_rule.is_some() {
                CROSS_PIPELINE_DEPENDENCY_COUNT
            } else {
                0
            };
            let dependency_count = column_dependency_count
                .saturating_add(node_dependency_count)
                .saturating_add(data_quality_dependency_count)
                .saturating_add(cross_pipeline_dependency_count);
            let mut rule_deps = Vec::with_capacity(dependency_count);

            // Add column dependencies
            for column in &rule.applies_to_columns {
                rule_deps.push(format!("column:{column}"));
            }

            // Add node dependencies
            for node in &rule.applies_to_nodes {
                rule_deps.push(format!("node:{node}"));
            }

            // Add data quality rule column dependency
            if let Some(ref dq_rule) = rule.data_quality_rule {
                rule_deps.push(format!("column:{}", dq_rule.column));
            }

            // Add cross-pipeline dependencies
            if let Some(ref cp_rule) = rule.cross_pipeline_rule {
                rule_deps.push(format!("pipeline:{}", cp_rule.source_pipeline));
                rule_deps.push(format!("pipeline:{}", cp_rule.target_pipeline));
                rule_deps.push(format!(
                    "column:{}:{}",
                    cp_rule.source_pipeline, cp_rule.source_column
                ));
                rule_deps.push(format!(
                    "column:{}:{}",
                    cp_rule.target_pipeline, cp_rule.target_column
                ));
            }

            // Deduplicate and sort for consistent output
            rule_deps.sort();
            rule_deps.dedup();

            if !rule_deps.is_empty() {
                dependency_entries.push((rule.id.clone(), rule_deps));
            }
        }

        dependency_entries.into_iter().collect()
    }

    // Format-specific export methods

    /// Functional core: serialize export data to JSON
    fn export_json(
        &self,
        rules_payload: &ValidationRuleExport,
        pretty_print: bool,
    ) -> Result<String, ValidationRuleExportError> {
        if pretty_print {
            serde_json::to_string_pretty(rules_payload)
        } else {
            serde_json::to_string(rules_payload)
        }
        .map_err(|e| ValidationRuleExportError::Serialization(e.to_string()))
    }

    /// Functional core: serialize export data to YAML.
    fn export_yaml(
        &self,
        rules_payload: &ValidationRuleExport,
    ) -> Result<String, ValidationRuleExportError> {
        serde_yaml::to_string(rules_payload)
            .map_err(|e| ValidationRuleExportError::Serialization(e.to_string()))
    }

    /// Functional core: serialize export data to Nickel
    fn export_nickel(
        &self,
        rules_payload: &ValidationRuleExport,
    ) -> Result<String, ValidationRuleExportError> {
        seaglass_nickel_eval::to_nickel(rules_payload)
            .map_err(|e| ValidationRuleExportError::Serialization(e.to_string()))
    }

    /// Functional core: render rules as Markdown
    fn export_markdown(&self, rules: &[AdvancedValidationRule]) -> String {
        let mut markdown = String::new();

        self.add_markdown_header(&mut markdown, rules.len());

        for (rule_index, rule) in rules.iter().enumerate() {
            let display_rule_index = rule_index.saturating_add(1);
            self.add_rule_section(&mut markdown, rule, display_rule_index);
        }

        markdown
    }

    /// Functional core: add Markdown header section
    fn add_markdown_header(&self, markdown: &mut String, rule_count: usize) {
        markdown.push_str("# Validation Rules\n\n");
        markdown.push_str(&format!("Total rules: {rule_count}\n\n"));
    }

    /// Functional core: add a rule section to Markdown output
    fn add_rule_section(
        &self,
        markdown: &mut String,
        rule: &AdvancedValidationRule,
        rule_index: usize,
    ) {
        markdown.push_str(&format!(
            "## Rule {} - {}\n\n",
            rule_index,
            escape_markdown_text(&rule.name)
        ));
        markdown.push_str(&format!("**Type:** {:?}\n\n", rule.rule_type));
        markdown.push_str(&format!(
            "**Description:** {}\n\n",
            escape_markdown_text(&rule.description)
        ));
        markdown.push_str(&format!("**Severity:** {:?}\n\n", rule.severity));
        markdown.push_str(&format!("**Enabled:** {}\n\n", rule.enabled));

        self.add_optional_fields(markdown, rule);
        markdown.push_str("---\n\n");
    }

    /// Functional core: add optional rule fields to Markdown output
    fn add_optional_fields(&self, markdown: &mut String, rule: &AdvancedValidationRule) {
        if let Some(author) = &rule.author {
            markdown.push_str(&format!("**Author:** {}\n\n", escape_markdown_text(author)));
        }

        if !rule.tags.is_empty() {
            let escaped_tags = rule
                .tags
                .iter()
                .map(|tag| escape_markdown_text(tag))
                .collect::<Vec<_>>()
                .join(", ");
            markdown.push_str(&format!("**Tags:** {escaped_tags}\n\n"));
        }

        if !rule.applies_to_nodes.is_empty() {
            let escaped_nodes = rule
                .applies_to_nodes
                .iter()
                .map(|node| escape_markdown_text(node))
                .collect::<Vec<_>>()
                .join(", ");
            markdown.push_str(&format!("**Applies to nodes:** {escaped_nodes}\n\n"));
        }

        if !rule.applies_to_columns.is_empty() {
            let escaped_columns = rule
                .applies_to_columns
                .iter()
                .map(|column| escape_markdown_text(column))
                .collect::<Vec<_>>()
                .join(", ");
            markdown.push_str(&format!("**Applies to columns:** {escaped_columns}\n\n"));
        }
    }

    // File operation helpers

    /// Imperative shell: write content to file on disk
    #[cfg(not(target_arch = "wasm32"))]
    fn write_file(&self, content: &str, file_path: &str) -> Result<(), ValidationRuleExportError> {
        std::fs::write(file_path, content)
            .map_err(|e| ValidationRuleExportError::FileOperation(e.to_string()))
    }

    /// Imperative shell: trigger browser download of exported content
    #[cfg(target_arch = "wasm32")]
    fn download_file(
        &self,
        content: &str,
        filename: &str,
        format: ExportFormat,
    ) -> Result<(), ValidationRuleExportError> {
        let window = self.get_window()?;
        let document = self.get_document(&window)?;
        let blob = self.create_blob(content, format)?;
        let url = self.create_object_url(&blob)?;

        self.trigger_download(&document, &url, filename)?;
        self.cleanup_url(&url)?;

        Ok(())
    }

    /// Imperative shell: get browser window object
    #[cfg(target_arch = "wasm32")]
    fn get_window(&self) -> Result<web_sys::Window, ValidationRuleExportError> {
        web_sys::window()
            .ok_or_else(|| ValidationRuleExportError::FileOperation("No window object".to_string()))
    }

    /// Imperative shell: get browser document object
    #[cfg(target_arch = "wasm32")]
    fn get_document(
        &self,
        window: &web_sys::Window,
    ) -> Result<web_sys::Document, ValidationRuleExportError> {
        window.document().ok_or_else(|| {
            ValidationRuleExportError::FileOperation("No document object".to_string())
        })
    }

    /// Imperative shell: create a browser Blob from content
    #[cfg(target_arch = "wasm32")]
    fn create_blob(
        &self,
        content: &str,
        format: ExportFormat,
    ) -> Result<web_sys::Blob, ValidationRuleExportError> {
        let array = js_sys::Uint8Array::new_with_length(content.len() as u32);
        array.copy_from(content.as_bytes());

        let blob_parts = js_sys::Array::new();
        blob_parts.push(&array);

        let blob_options = web_sys::BlobPropertyBag::new();
        blob_options.set_type(format.content_type());

        web_sys::Blob::new_with_u8_array_sequence_and_options(&blob_parts, &blob_options).map_err(
            |_| ValidationRuleExportError::FileOperation("Failed to create blob".to_string()),
        )
    }

    /// Imperative shell: create a browser object URL from a Blob
    #[cfg(target_arch = "wasm32")]
    fn create_object_url(&self, blob: &web_sys::Blob) -> Result<String, ValidationRuleExportError> {
        web_sys::Url::create_object_url_with_blob(blob).map_err(|_| {
            ValidationRuleExportError::FileOperation("Failed to create object URL".to_string())
        })
    }

    /// Imperative shell: trigger a download via anchor element click
    #[cfg(target_arch = "wasm32")]
    fn trigger_download(
        &self,
        document: &web_sys::Document,
        url: &str,
        filename: &str,
    ) -> Result<(), ValidationRuleExportError> {
        let anchor = document
            .create_element("a")
            .map_err(|_| {
                ValidationRuleExportError::FileOperation("Failed to create anchor".to_string())
            })?
            .dyn_into::<web_sys::HtmlAnchorElement>()
            .map_err(|_| {
                ValidationRuleExportError::FileOperation("Failed to cast to anchor".to_string())
            })?;

        anchor.set_href(url);
        anchor.set_download(filename);
        anchor.click();

        Ok(())
    }

    /// Imperative shell: revoke browser object URL to free memory
    #[cfg(target_arch = "wasm32")]
    fn cleanup_url(&self, url: &str) -> Result<(), ValidationRuleExportError> {
        web_sys::Url::revoke_object_url(url).map_err(|_| {
            ValidationRuleExportError::FileOperation("Failed to revoke URL".to_string())
        })
    }

    // Utility methods

    /// Functional core: generate file path for a collection export
    fn generate_collection_path(
        &self,
        base_path: &str,
        collection_name: &str,
        options: &ExportOptions,
    ) -> String {
        format!(
            "{}_{}.{}",
            base_path,
            collection_name.replace(' ', "_").to_lowercase(),
            options.format.to_extension()
        )
    }

    /// Functional core: create export options for a named collection
    fn create_collection_options(
        &self,
        options: &ExportOptions,
        collection_name: &str,
    ) -> ExportOptions {
        let mut collection_options = options.clone();
        collection_options.description = Some(format!("Rules for {collection_name}"));
        collection_options.tags.push(collection_name.to_string());
        collection_options
    }

    /// Functional core: count rules by type
    fn count_rule_types(&self, rules: &[AdvancedValidationRule]) -> HashMap<RuleCategory, usize> {
        let mut rule_type_counts = HashMap::new();
        for rule in rules {
            let rule_type_count = rule_type_counts.entry(rule.rule_type).or_insert(0_usize);
            *rule_type_count = (*rule_type_count).saturating_add(1);
        }
        rule_type_counts
    }

    /// Functional core: estimate export size in bytes
    fn estimate_export_size(
        &self,
        rules: &[AdvancedValidationRule],
        options: &ExportOptions,
    ) -> usize {
        let base_rule_size_bytes = self.get_base_rule_size_bytes(options.format);
        let rule_count = rules.len();
        let metadata_size_bytes = if options.include_metadata {
            METADATA_ESTIMATE_BYTES
        } else {
            0
        };
        let dependency_size_bytes = if options.include_dependencies {
            rule_count.saturating_mul(DEPENDENCY_ESTIMATE_PER_RULE_BYTES)
        } else {
            0
        };
        let rules_size_bytes = rule_count.saturating_mul(base_rule_size_bytes);

        rules_size_bytes
            .saturating_add(metadata_size_bytes)
            .saturating_add(dependency_size_bytes)
    }

    /// Functional core: get estimated base size per rule for a format
    fn get_base_rule_size_bytes(&self, format: ExportFormat) -> usize {
        match format {
            ExportFormat::Json => JSON_RULE_ESTIMATE_BYTES,
            ExportFormat::Yaml => YAML_RULE_ESTIMATE_BYTES,
            ExportFormat::Markdown => MARKDOWN_RULE_ESTIMATE_BYTES,
            ExportFormat::Nickel => NICKEL_RULE_ESTIMATE_BYTES,
        }
    }
}

impl Default for ValidationRuleExportService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use seaglass_validation_core::advanced::{ExecutionContext, RuleCategory, Severity};
    use std::collections::HashMap;

    fn fixed_time() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 5, 5, 12, 0, 0)
            .single()
            .expect("fixed timestamp")
    }

    fn rule(id: &str, category: RuleCategory, tags: Vec<&str>) -> AdvancedValidationRule {
        AdvancedValidationRule {
            id: id.to_string(),
            name: format!("Rule {id}"),
            description: format!("Description for {id}"),
            rule_type: category,
            severity: Severity::Warning,
            enabled: true,
            created_at: fixed_time(),
            updated_at: fixed_time(),
            author: None,
            tags: tags.into_iter().map(str::to_string).collect(),
            custom_expression: None,
            data_quality_rule: None,
            cross_pipeline_rule: None,
            applies_to_nodes: vec![format!("node_{id}")],
            applies_to_columns: vec![format!("column_{id}")],
            execution_context: ExecutionContext::PostNode,
        }
    }

    #[test]
    fn export_json_maps_use_canonical_key_order() {
        let service = ValidationRuleExportService::new();
        let options = ExportOptions {
            format: ExportFormat::Json,
            pretty_print: true,
            ..ExportOptions::default()
        };
        let rules = vec![
            rule("rule-z", RuleCategory::DataQuality, vec!["zeta", "alpha"]),
            rule("rule-a", RuleCategory::BusinessLogic, vec!["beta"]),
        ];

        let json = service
            .export_rules_at(&rules, &options, fixed_time())
            .expect("export json");

        assert!(
            json.contains(
                "\"rule_types\": {\n      \"BusinessLogic\": 1,\n      \"DataQuality\": 1\n    }"
            ),
            "rule type keys should be lexical in JSON: {json}"
        );
        assert!(
            json.contains(
                "\"collections\": {\n    \"alpha\": [\n      \"rule-z\"\n    ],\n    \"beta\": [\n      \"rule-a\"\n    ],\n    \"zeta\": [\n      \"rule-z\"\n    ]\n  }"
            ),
            "collection keys should be lexical in JSON: {json}"
        );
        assert!(
            json.contains(
                "\"dependencies\": {\n    \"rule-a\": [\n      \"column:column_rule-a\",\n      \"node:node_rule-a\"\n    ],\n    \"rule-z\": [\n      \"column:column_rule-z\",\n      \"node:node_rule-z\"\n    ]\n  }"
            ),
            "dependency keys should be lexical in JSON: {json}"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn remove_file_if_present(path: &str) {
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("failed to remove {path}: {error}"),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn bulk_export_returns_collection_paths_in_canonical_order() {
        let service = ValidationRuleExportService::new();
        let options = ExportOptions {
            format: ExportFormat::Json,
            pretty_print: true,
            ..ExportOptions::default()
        };
        let mut collections = HashMap::new();
        collections.insert(
            "zeta".to_string(),
            vec![rule("rule-z", RuleCategory::DataQuality, vec!["zeta"])],
        );
        collections.insert(
            "alpha".to_string(),
            vec![rule("rule-a", RuleCategory::BusinessLogic, vec!["alpha"])],
        );
        let base_path = std::env::temp_dir()
            .join("seaglass-validation-io-export-order")
            .to_string_lossy()
            .into_owned();
        let alpha_path = format!("{base_path}_alpha.json");
        let zeta_path = format!("{base_path}_zeta.json");
        remove_file_if_present(&alpha_path);
        remove_file_if_present(&zeta_path);

        let paths = service
            .bulk_export_at(&collections, &base_path, &options, fixed_time())
            .expect("bulk export");

        assert_eq!(paths, vec![alpha_path.clone(), zeta_path.clone()]);
        assert!(std::path::Path::new(&alpha_path).exists());
        assert!(std::path::Path::new(&zeta_path).exists());
        remove_file_if_present(&alpha_path);
        remove_file_if_present(&zeta_path);
    }
}
