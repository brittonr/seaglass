//! Validation rule management service
//!
//! Imperative shell: rule CRUD operations with collection service coordination.

#[derive(thiserror::Error, Debug)]
pub enum ValidationRuleError {
    #[error("Rule not found: {0}")]
    RuleNotFound(String),

    #[error("Invalid rule configuration: {0}")]
    InvalidConfiguration(String),

    #[error("Rule collection error: {0}")]
    Collection(String),
}

/// Service for managing validation rules
#[derive(Debug)]
pub struct ValidationRuleService {
    rules: std::collections::HashMap<String, crate::criteria::AdvancedValidationRule>,
    rule_groups: std::collections::HashMap<String, Vec<String>>,
}

impl ValidationRuleService {
    pub fn new() -> Self {
        Self {
            rules: std::collections::HashMap::new(),
            rule_groups: std::collections::HashMap::new(),
        }
    }

    fn sort_rules(
        mut rules: Vec<&crate::criteria::AdvancedValidationRule>,
    ) -> Vec<&crate::criteria::AdvancedValidationRule> {
        rules.sort_unstable_by(|left, right| {
            left.name
                .cmp(&right.name)
                .then_with(|| left.id.cmp(&right.id))
        });
        rules
    }

    /// Add a new validation rule
    pub fn add_rule(
        &mut self,
        rule: crate::criteria::AdvancedValidationRule,
    ) -> Result<(), ValidationRuleError> {
        let rule_id = rule.id.clone();
        self.rules.insert(rule_id, rule);
        Ok(())
    }

    /// Remove a validation rule
    pub fn remove_rule(
        &mut self,
        rule_id: &str,
    ) -> Result<crate::criteria::AdvancedValidationRule, ValidationRuleError> {
        self.rules
            .remove(rule_id)
            .ok_or_else(|| ValidationRuleError::RuleNotFound(rule_id.to_string()))
    }

    /// Get a rule by ID
    pub fn get_rule(
        &self,
        rule_id: &str,
    ) -> Result<&crate::criteria::AdvancedValidationRule, ValidationRuleError> {
        self.rules
            .get(rule_id)
            .ok_or_else(|| ValidationRuleError::RuleNotFound(rule_id.to_string()))
    }

    /// Get all rules
    pub fn get_all_rules(&self) -> Vec<&crate::criteria::AdvancedValidationRule> {
        Self::sort_rules(self.rules.values().collect())
    }

    /// Get rules by type
    pub fn get_rules_by_type(
        &self,
        rule_type: &crate::definitions::RuleCategory,
    ) -> Vec<&crate::criteria::AdvancedValidationRule> {
        let rules = self
            .rules
            .values()
            .filter(|rule| &rule.rule_type == rule_type)
            .collect();
        Self::sort_rules(rules)
    }

    /// Create a rule group
    pub fn create_rule_group(
        &mut self,
        group_name: String,
        rule_ids: Vec<String>,
    ) -> Result<(), ValidationRuleError> {
        // Verify all rules exist
        for rule_id in &rule_ids {
            if !self.rules.contains_key(rule_id) {
                return Err(ValidationRuleError::RuleNotFound(rule_id.clone()));
            }
        }

        self.rule_groups.insert(group_name, rule_ids);
        Ok(())
    }

    /// Get rules in a group
    pub fn get_rule_group(
        &self,
        group_name: &str,
    ) -> Option<Vec<&crate::criteria::AdvancedValidationRule>> {
        self.rule_groups.get(group_name).map(|rule_ids| {
            rule_ids
                .iter()
                .filter_map(|id| self.rules.get(id))
                .collect()
        })
    }

    /// List all rule groups
    pub fn list_rule_groups(&self) -> Vec<&String> {
        let mut groups: Vec<_> = self.rule_groups.keys().collect();
        groups.sort_unstable();
        groups
    }

    /// Validate rules — structural check only (no data execution).
    ///
    /// Returns an empty result set. Rule execution against actual data is handled
    /// by `ValidationExecutionService`. This method exists for DI compatibility
    /// with callers that need a rule-level validation pass.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn validate_rules(
        &self,
        _rules: &[crate::criteria::AdvancedValidationRule],
    ) -> Result<Vec<crate::advanced::results::ValidationRuleResult>, ValidationRuleError> {
        Ok(vec![])
    }
}

impl Default for ValidationRuleService {
    fn default() -> Self {
        Self::new()
    }
}
