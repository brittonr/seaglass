use super::*;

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
        rules: &[crate::advanced::AdvancedValidationRule],
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        let rules_payload = self.create_export_data(rules, options, exported_at)?;

        match options.format {
            crate::rule_export::ExportFormat::Json => {
                self.export_json(&rules_payload, options.pretty_print)
            }
            crate::rule_export::ExportFormat::Yaml => self.export_yaml(&rules_payload),
            crate::rule_export::ExportFormat::Markdown => Ok(self.export_markdown(rules)),
            crate::rule_export::ExportFormat::Nickel => self.export_nickel(&rules_payload),
        }
    }

    /// Export rules to file with an explicit timestamp.
    pub fn export_to_file_at(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        file_path: &str,
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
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
        rule_collections: &std::collections::HashMap<
            String,
            Vec<crate::advanced::AdvancedValidationRule>,
        >,
        base_path: &str,
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<String>, crate::rule_export::ValidationRuleExportError> {
        let plan = self.plan_bulk_export(rule_collections, base_path, options);

        for entry in &plan.entries {
            let rules = rule_collections
                .get(&entry.collection_name)
                .ok_or_else(|| {
                    crate::rule_export::ValidationRuleExportError::Validation(format!(
                        "Bulk export plan referenced missing collection: {}",
                        entry.collection_name
                    ))
                })?;

            self.export_to_file_at(rules, &entry.file_path, &entry.options, exported_at)?;
        }

        Ok(plan.written_file_paths())
    }

    /// Functional core: plan deterministic bulk export targets before file effects.
    pub(super) fn plan_bulk_export(
        &self,
        rule_collections: &std::collections::HashMap<
            String,
            Vec<crate::advanced::AdvancedValidationRule>,
        >,
        base_path: &str,
        options: &crate::rule_export::ExportOptions,
    ) -> BulkExportPlan {
        let mut collection_names: Vec<_> = rule_collections.keys().collect();
        collection_names.sort();

        let entries = collection_names
            .into_iter()
            .map(|collection_name| BulkExportPlanEntry {
                collection_name: (*collection_name).clone(),
                file_path: self.generate_collection_path(base_path, collection_name, options),
                options: self.create_collection_options(options, collection_name),
            })
            .collect();

        BulkExportPlan { entries }
    }

    /// Functional core: get export preview/summary
    pub fn get_export_preview(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        options: &crate::rule_export::ExportOptions,
    ) -> crate::rule_export::ExportPreview {
        let rule_types = self.count_rule_types(rules);
        let estimated_size_bytes = self.estimate_export_size(rules, options);

        crate::rule_export::ExportPreview {
            rule_count: rules.len(),
            rule_types,
            estimated_size_bytes,
            format: options.format,
            includes_metadata: options.include_metadata,
            includes_dependencies: options.include_dependencies,
        }
    }
}
