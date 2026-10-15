use super::*;

impl ValidationRuleImportService {
    // Merge strategy implementation

    /// Functional core: merge imported rules with existing rules based on strategy
    pub(super) fn merge_rules(
        &self,
        imported_rules: &[crate::advanced::AdvancedValidationRule],
        existing_rules: &[crate::advanced::AdvancedValidationRule],
        options: &crate::rule_export::ImportOptions,
    ) -> Result<
        Vec<crate::advanced::AdvancedValidationRule>,
        crate::rule_export::ValidationRuleExportError,
    > {
        match options.merge_strategy {
            crate::rule_export::MergeStrategy::Replace => Ok(imported_rules.to_vec()),
            crate::rule_export::MergeStrategy::Merge => {
                self.merge_strategy_merge(imported_rules, existing_rules)
            }
            crate::rule_export::MergeStrategy::AddOnly => {
                self.merge_strategy_add_only(imported_rules, existing_rules)
            }
            crate::rule_export::MergeStrategy::UpdateOnly => {
                self.merge_strategy_update_only(imported_rules, existing_rules)
            }
        }
    }

    /// Functional core: merge strategy — update existing, add new
    pub(super) fn merge_strategy_merge(
        &self,
        imported_rules: &[crate::advanced::AdvancedValidationRule],
        existing_rules: &[crate::advanced::AdvancedValidationRule],
    ) -> Result<
        Vec<crate::advanced::AdvancedValidationRule>,
        crate::rule_export::ValidationRuleExportError,
    > {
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
    pub(super) fn merge_strategy_add_only(
        &self,
        imported_rules: &[crate::advanced::AdvancedValidationRule],
        existing_rules: &[crate::advanced::AdvancedValidationRule],
    ) -> Result<
        Vec<crate::advanced::AdvancedValidationRule>,
        crate::rule_export::ValidationRuleExportError,
    > {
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
    pub(super) fn merge_strategy_update_only(
        &self,
        imported_rules: &[crate::advanced::AdvancedValidationRule],
        existing_rules: &[crate::advanced::AdvancedValidationRule],
    ) -> Result<
        Vec<crate::advanced::AdvancedValidationRule>,
        crate::rule_export::ValidationRuleExportError,
    > {
        let mut final_rules = existing_rules.to_vec();

        for imported_rule in imported_rules {
            if let Some(existing_index) = self.find_rule_index(&final_rules, &imported_rule.id) {
                final_rules[existing_index] = imported_rule.clone();
            }
        }

        Ok(final_rules)
    }
}
