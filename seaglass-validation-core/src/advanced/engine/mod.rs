//! Functional core: validation rule execution engine.

mod fallback;
mod predicate;
mod quality;
mod recommendation;
mod run;

const EXECUTION_DURATION_UNKNOWN_MS: u64 = 0;
const AUTO_RULE_SUGGESTIONS_PER_COLUMN: usize = 2;

/// Main validation engine that orchestrates rule execution
pub struct AdvancedValidationEngine {
    rules: std::collections::HashMap<String, crate::criteria::AdvancedValidationRule>,
}

impl Default for AdvancedValidationEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AdvancedValidationEngine {
    pub fn new() -> Self {
        Self {
            rules: std::collections::HashMap::new(),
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
    ) -> Result<(), crate::definitions::AdvancedValidationError> {
        debug_assert!(!rule.id.is_empty(), "Rule ID cannot be empty");
        debug_assert!(
            self.rules.len() < 10_000,
            "Too many rules: {}",
            self.rules.len()
        );

        // Validate rule before adding
        self.validate_rule(&rule)?;
        let rule_id = rule.id.clone();
        self.rules.insert(rule_id.clone(), rule);

        debug_assert!(self.rules.contains_key(&rule_id), "Rule should be inserted");
        Ok(())
    }

    /// Remove a validation rule
    pub fn remove_rule(
        &mut self,
        rule_id: &str,
    ) -> Option<crate::criteria::AdvancedValidationRule> {
        debug_assert!(!rule_id.is_empty(), "Rule ID cannot be empty");
        debug_assert!(rule_id.len() <= 255, "Rule ID too long: {}", rule_id.len());

        self.rules.remove(rule_id)
    }

    /// Update an existing validation rule
    pub fn update_rule(
        &mut self,
        rule: crate::criteria::AdvancedValidationRule,
    ) -> Result<(), crate::definitions::AdvancedValidationError> {
        debug_assert!(!rule.id.is_empty(), "Rule ID cannot be empty");

        if !self.rules.contains_key(&rule.id) {
            return Err(crate::definitions::AdvancedValidationError::RuleParsing(
                format!("Rule with ID '{}' does not exist", rule.id),
            ));
        }

        self.validate_rule(&rule)?;
        let rule_id = rule.id.clone();
        self.rules.insert(rule_id.clone(), rule);

        debug_assert!(
            self.rules.contains_key(&rule_id),
            "Updated rule should exist"
        );
        Ok(())
    }

    /// Get all validation rules
    pub fn get_rules(&self) -> Vec<&crate::criteria::AdvancedValidationRule> {
        Self::sort_rules(self.rules.values().collect())
    }

    /// Get rules filtered by type
    pub fn get_rules_by_type(
        &self,
        rule_type: crate::definitions::RuleCategory,
    ) -> Vec<&crate::criteria::AdvancedValidationRule> {
        let rules = self
            .rules
            .values()
            .filter(|rule| rule.rule_type == rule_type)
            .collect();
        Self::sort_rules(rules)
    }

    /// Filter rules that apply to the current context and node
    pub(crate) fn get_applicable_rules(
        &self,
        context: crate::definitions::ExecutionContext,
        node_name: Option<&str>,
    ) -> Vec<&crate::criteria::AdvancedValidationRule> {
        let rules = self
            .rules
            .values()
            .filter(|rule| {
                rule.enabled
                    && rule.execution_context == context
                    && (rule.applies_to_nodes.is_empty()
                        || node_name
                            .is_some_and(|name| rule.applies_to_nodes.contains(&name.to_string())))
            })
            .collect();
        Self::sort_rules(rules)
    }
}
