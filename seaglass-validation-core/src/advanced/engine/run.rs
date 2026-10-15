//! Rule dispatch and result planning.

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::type_accumulation,
        reason = "bounded engine capability files keep rule dispatch separate from report, parser, and analysis owners"
    )
)]
impl crate::orchestration::AdvancedValidationEngine {
    /// Execute a single rule and return the result
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "runtime table-port dispatch is non-const and new rule categories require explicit execution semantics"
        )
    )]
    fn execute_rule(
        &self,
        rule: &crate::criteria::AdvancedValidationRule,
        pipeline: &crate::validation::PipelineValidationFacts,
        data: Option<&dyn crate::tabularfacts::ValidationTable>,
    ) -> Result<
        (
            bool,
            usize,
            Option<crate::advanced::results::ValidationRuleDetails>,
        ),
        crate::definitions::AdvancedValidationError,
    > {
        debug_assert!(!rule.id.is_empty(), "Rule ID cannot be empty");
        debug_assert!(pipeline.has_nodes, "Pipeline facts must contain nodes");

        match rule.rule_type {
            crate::definitions::RuleCategory::Custom => {
                self.execute_custom_rule(rule, pipeline, data)
            }
            crate::definitions::RuleCategory::DataQuality => {
                self.execute_data_quality_rule(rule, data)
            }
            crate::definitions::RuleCategory::CrossPipeline => {
                self.execute_cross_pipeline_rule(rule, pipeline, data)
            }
            crate::definitions::RuleCategory::Schema => {
                self.execute_schema_rule(rule, pipeline, data)
            }
            crate::definitions::RuleCategory::BusinessLogic => {
                self.execute_business_logic_rule(rule, pipeline, data)
            }
        }
    }

    /// Create a validation result from execution outcome
    fn create_validation_result(
        rule: &crate::criteria::AdvancedValidationRule,
        outcome: Result<
            (
                bool,
                usize,
                Option<crate::advanced::results::ValidationRuleDetails>,
            ),
            crate::definitions::AdvancedValidationError,
        >,
        duration_ms: u64,
        executed_at: chrono::DateTime<chrono::Utc>,
    ) -> crate::advanced::results::ValidationRuleResult {
        match outcome {
            Ok((passed, violation_count, details)) => {
                crate::advanced::results::ValidationRuleResult {
                    rule_id: rule.id.clone(),
                    passed,
                    severity: rule.severity,
                    violation_count,
                    executed_at,
                    duration_ms,
                    details,
                }
            }
            Err(e) => crate::advanced::results::ValidationRuleResult {
                rule_id: rule.id.clone(),
                passed: false,
                severity: rule.severity,
                violation_count: 1,
                executed_at,
                duration_ms,
                details: Some(crate::advanced::results::ValidationRuleDetails::Custom {
                    expression: format!("Error: {e}"),
                    violations: vec![e.to_string()],
                }),
            },
        }
    }

    /// Validate a pipeline against all active rules with an explicit timestamp.
    pub fn validate_pipeline_at(
        &self,
        pipeline: &crate::validation::PipelineValidationFacts,
        context: crate::definitions::ExecutionContext,
        node_name: Option<&str>,
        data: Option<&dyn crate::tabularfacts::ValidationTable>,
        executed_at: chrono::DateTime<chrono::Utc>,
    ) -> Vec<crate::advanced::results::ValidationRuleResult> {
        debug_assert!(pipeline.has_nodes, "Pipeline facts must contain nodes");
        debug_assert!(
            node_name.is_none_or(|name| !name.is_empty()),
            "Node name cannot be empty if provided"
        );

        let applicable_rules = self.get_applicable_rules(context, node_name);

        let results: Vec<crate::advanced::results::ValidationRuleResult> = applicable_rules
            .into_iter()
            .map(|rule| {
                let outcome = self.execute_rule(rule, pipeline, data);
                Self::create_validation_result(
                    rule,
                    outcome,
                    super::EXECUTION_DURATION_UNKNOWN_MS,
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

    /// Validate rule configuration.
    pub(crate) fn validate_rule(
        &self,
        rule: &crate::criteria::AdvancedValidationRule,
    ) -> Result<(), crate::definitions::AdvancedValidationError> {
        crate::criteria::validate_advanced_rule(rule)
    }
}
