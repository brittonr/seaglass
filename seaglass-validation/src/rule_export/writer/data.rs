use super::*;

impl ValidationRuleExportService {
    // Private helper methods for export data creation

    /// Functional core: create export data structure from rules and options
    pub(super) fn create_export_data(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<
        crate::rule_export::ValidationRuleExport,
        crate::rule_export::ValidationRuleExportError,
    > {
        let metadata = self.create_metadata(rules, options, exported_at);

        Ok(crate::rule_export::ValidationRuleExport {
            metadata,
            rules: rules.to_vec(),
            collections: self.extract_collections(rules),
            dependencies: self.analyze_dependencies(rules),
        })
    }

    /// Functional core: create export metadata from rules and options
    pub(super) fn create_metadata(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> crate::rule_export::ExportMetadata {
        let rule_types = self.count_rule_types(rules);
        let checksum = self.compute_checksum(rules);

        crate::rule_export::ExportMetadata {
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
                .collect::<std::collections::BTreeMap<_, _>>(),
            checksum: Some(checksum),
        }
    }

    /// Functional core: compute a checksum of the rules for integrity verification.
    ///
    /// Uses BLAKE3 for deterministic hashing of rule IDs and key fields to detect
    /// changes or corruption. Stable across platforms and Rust versions.
    pub(super) fn compute_checksum(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
    ) -> String {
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
    pub(super) fn extract_collections(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
    ) -> std::collections::BTreeMap<String, Vec<String>> {
        let mut collections = std::collections::BTreeMap::new();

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
    pub(super) fn analyze_dependencies(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
    ) -> std::collections::BTreeMap<String, Vec<String>> {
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
}
