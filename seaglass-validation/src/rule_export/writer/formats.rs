use super::*;

impl ValidationRuleExportService {
    // Format-specific export methods

    /// Functional core: serialize export data to JSON
    pub(super) fn export_json(
        &self,
        rules_payload: &crate::rule_export::ValidationRuleExport,
        pretty_print: bool,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        if pretty_print {
            serde_json::to_string_pretty(rules_payload)
        } else {
            serde_json::to_string(rules_payload)
        }
        .map_err(|e| crate::rule_export::ValidationRuleExportError::Serialization(e.to_string()))
    }

    /// Functional core: serialize export data to YAML (not yet implemented)
    pub(super) fn export_yaml(
        &self,
        _rules_payload: &crate::rule_export::ValidationRuleExport,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        // Future implementation with serde_yaml
        Err(
            crate::rule_export::ValidationRuleExportError::UnsupportedFormat(
                "YAML export not yet implemented".to_string(),
            ),
        )
    }

    /// Functional core: serialize export data to Nickel
    pub(super) fn export_nickel(
        &self,
        rules_payload: &crate::rule_export::ValidationRuleExport,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        seaglass_nickel_eval::to_nickel(rules_payload).map_err(|e| {
            crate::rule_export::ValidationRuleExportError::Serialization(e.to_string())
        })
    }

    /// Functional core: render rules as Markdown
    pub(super) fn export_markdown(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
    ) -> String {
        let mut markdown = String::new();

        markdown = self.add_markdown_header(markdown, rules.len());

        for (rule_index, rule) in rules.iter().enumerate() {
            let display_rule_index = rule_index.saturating_add(1);
            markdown = self.add_rule_section(markdown, rule, display_rule_index);
        }

        markdown
    }

    /// Functional core: add Markdown header section
    pub(super) fn add_markdown_header(&self, mut markdown: String, rule_count: usize) -> String {
        markdown.push_str("# Validation Rules\n\n");
        markdown.push_str(&format!("Total rules: {rule_count}\n\n"));
        markdown
    }

    /// Functional core: add a rule section to Markdown output
    pub(super) fn add_rule_section(
        &self,
        mut markdown: String,
        rule: &crate::advanced::AdvancedValidationRule,
        index: usize,
    ) -> String {
        markdown.push_str(&format!("## Rule {} - {}\n\n", index, rule.name));
        markdown.push_str(&format!("**Type:** {:?}\n\n", rule.rule_type));
        markdown.push_str(&format!("**Description:** {}\n\n", rule.description));
        markdown.push_str(&format!(
            "**seaglass_ui_model::Severity:** {:?}\n\n",
            rule.severity
        ));
        markdown.push_str(&format!("**Enabled:** {}\n\n", rule.enabled));

        markdown = self.add_optional_fields(markdown, rule);
        markdown.push_str("---\n\n");
        markdown
    }

    /// Functional core: add optional rule fields to Markdown output
    pub(super) fn add_optional_fields(
        &self,
        mut markdown: String,
        rule: &crate::advanced::AdvancedValidationRule,
    ) -> String {
        if let Some(author) = &rule.author {
            markdown.push_str(&format!("**Author:** {author}\n\n"));
        }

        if !rule.tags.is_empty() {
            markdown.push_str(&format!("**Tags:** {}\n\n", rule.tags.join(", ")));
        }

        if !rule.applies_to_nodes.is_empty() {
            markdown.push_str(&format!(
                "**Applies to nodes:** {}\n\n",
                rule.applies_to_nodes.join(", ")
            ));
        }

        if !rule.applies_to_columns.is_empty() {
            markdown.push_str(&format!(
                "**Applies to columns:** {}\n\n",
                rule.applies_to_columns.join(", ")
            ));
        }
        markdown
    }
}
