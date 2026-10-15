use super::*;

impl ValidationRuleExportService {
    /// Functional core: count rules by type
    pub(super) fn count_rule_types(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
    ) -> std::collections::HashMap<crate::advanced::RuleCategory, usize> {
        let mut rule_type_counts = std::collections::HashMap::new();
        for rule in rules {
            let rule_type_count = rule_type_counts.entry(rule.rule_type).or_insert(0_usize);
            *rule_type_count = (*rule_type_count).saturating_add(1);
        }
        rule_type_counts
    }

    /// Functional core: estimate export size in bytes
    pub(super) fn estimate_export_size(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        options: &crate::rule_export::ExportOptions,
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
    pub(super) fn get_base_rule_size_bytes(
        &self,
        format: crate::rule_export::ExportFormat,
    ) -> usize {
        match format {
            crate::rule_export::ExportFormat::Json => JSON_RULE_ESTIMATE_BYTES,
            crate::rule_export::ExportFormat::Yaml => YAML_RULE_ESTIMATE_BYTES,
            crate::rule_export::ExportFormat::Markdown => MARKDOWN_RULE_ESTIMATE_BYTES,
            crate::rule_export::ExportFormat::Nickel => NICKEL_RULE_ESTIMATE_BYTES,
        }
    }
}
