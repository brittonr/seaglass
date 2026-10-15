impl AdvancedValidationEngine {
    pub fn new() -> Self {
        Self {
            rules: std::collections::HashMap::new(),
        }
    }

    fn sort_rules(
        mut rules: Vec<&super::rules::AdvancedValidationRule>,
    ) -> Vec<&super::rules::AdvancedValidationRule> {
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
        rule: super::rules::AdvancedValidationRule,
    ) -> Result<(), super::validation_types::AdvancedValidationError> {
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
    pub fn remove_rule(&mut self, rule_id: &str) -> Option<super::rules::AdvancedValidationRule> {
        debug_assert!(!rule_id.is_empty(), "Rule ID cannot be empty");
        debug_assert!(rule_id.len() <= 255, "Rule ID too long: {}", rule_id.len());

        self.rules.remove(rule_id)
    }

    /// Update an existing validation rule
    pub fn update_rule(
        &mut self,
        rule: super::rules::AdvancedValidationRule,
    ) -> Result<(), super::validation_types::AdvancedValidationError> {
        debug_assert!(!rule.id.is_empty(), "Rule ID cannot be empty");

        if !self.rules.contains_key(&rule.id) {
            return Err(
                super::validation_types::AdvancedValidationError::RuleParsing(format!(
                    "Rule with ID '{}' does not exist",
                    rule.id
                )),
            );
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
    pub fn get_rules(&self) -> Vec<&super::rules::AdvancedValidationRule> {
        Self::sort_rules(self.rules.values().collect())
    }

    /// Get rules filtered by type
    pub fn get_rules_by_type(
        &self,
        rule_type: super::validation_types::RuleCategory,
    ) -> Vec<&super::rules::AdvancedValidationRule> {
        let rules = self
            .rules
            .values()
            .filter(|rule| rule.rule_type == rule_type)
            .collect();
        Self::sort_rules(rules)
    }

    /// Filter rules that apply to the current context and node
    fn get_applicable_rules(
        &self,
        context: super::validation_types::ExecutionContext,
        node_name: Option<&str>,
    ) -> Vec<&super::rules::AdvancedValidationRule> {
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

    /// Execute a single rule and return the result
    fn execute_rule(
        &self,
        rule: &super::rules::AdvancedValidationRule,
        pipeline: &seaglass_types::pipeline::Pipeline,
        data: Option<&polars::prelude::DataFrame>,
    ) -> Result<
        (bool, usize, Option<super::results::ValidationRuleDetails>),
        super::validation_types::AdvancedValidationError,
    > {
        debug_assert!(!rule.id.is_empty(), "Rule ID cannot be empty");
        debug_assert!(
            !pipeline.pipeline.is_empty(),
            "seaglass_types::pipeline::Pipeline cannot be empty"
        );

        match rule.rule_type {
            super::validation_types::RuleCategory::Custom => {
                self.execute_custom_rule(rule, pipeline, data)
            }
            super::validation_types::RuleCategory::DataQuality => {
                self.execute_data_quality_rule(rule, data)
            }
            super::validation_types::RuleCategory::CrossPipeline => {
                self.execute_cross_pipeline_rule(rule, pipeline, data)
            }
            super::validation_types::RuleCategory::Schema => {
                self.execute_schema_rule(rule, pipeline, data)
            }
            super::validation_types::RuleCategory::BusinessLogic => {
                self.execute_business_logic_rule(rule, pipeline, data)
            }
        }
    }

    /// Create a validation result from execution outcome
    fn create_validation_result(
        rule: &super::rules::AdvancedValidationRule,
        outcome: Result<
            (bool, usize, Option<super::results::ValidationRuleDetails>),
            super::validation_types::AdvancedValidationError,
        >,
        duration_ms: u64,
        executed_at: chrono::DateTime<chrono::Utc>,
    ) -> super::results::ValidationRuleResult {
        match outcome {
            Ok((passed, violation_count, details)) => super::results::ValidationRuleResult {
                rule_id: rule.id.clone(),
                passed,
                severity: rule.severity,
                violation_count,
                executed_at,
                duration_ms,
                details,
            },
            Err(e) => super::results::ValidationRuleResult {
                rule_id: rule.id.clone(),
                passed: false,
                severity: rule.severity,
                violation_count: 1,
                executed_at,
                duration_ms,
                details: Some(super::results::ValidationRuleDetails::Custom {
                    expression: format!("Error: {e}"),
                    violations: vec![e.to_string()],
                }),
            },
        }
    }

    /// Validate a pipeline against all active rules with an explicit timestamp.
    pub fn validate_pipeline_at(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
        context: super::validation_types::ExecutionContext,
        node_name: Option<&str>,
        data: Option<&polars::prelude::DataFrame>,
        executed_at: chrono::DateTime<chrono::Utc>,
    ) -> Vec<super::results::ValidationRuleResult> {
        debug_assert!(
            !pipeline.pipeline.is_empty(),
            "seaglass_types::pipeline::Pipeline cannot be empty"
        );
        debug_assert!(
            node_name.is_none_or(|name| !name.is_empty()),
            "Node name cannot be empty if provided"
        );

        let applicable_rules = self.get_applicable_rules(context, node_name);

        let results: Vec<super::results::ValidationRuleResult> = applicable_rules
            .into_iter()
            .map(|rule| {
                let outcome = self.execute_rule(rule, pipeline, data);
                Self::create_validation_result(
                    rule,
                    outcome,
                    EXECUTION_DURATION_UNKNOWN_MS,
                    executed_at,
                )
            })
            .collect();

        debug_assert!(
            results.len() <= 1000,
            "Too many validation results: {}",
            results.len()
        );
        results
    }
}
