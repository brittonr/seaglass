//! Fail-closed unsupported rule categories.

impl crate::orchestration::AdvancedValidationEngine {
    /// Execute a cross-pipeline validation rule
    pub(crate) fn execute_cross_pipeline_rule(
        &self,
        rule: &crate::criteria::AdvancedValidationRule,
        _pipeline: &crate::validation::PipelineValidationFacts,
        data: Option<&dyn crate::tabularfacts::ValidationTable>,
    ) -> Result<
        (
            bool,
            usize,
            Option<crate::advanced::results::ValidationRuleDetails>,
        ),
        crate::definitions::AdvancedValidationError,
    > {
        if let Some(cp_rule) = &rule.cross_pipeline_rule {
            if let Some(_df) = data {
                // Cross-pipeline validation requires loading the target pipeline's data,
                // which is an I/O operation not available in the validation engine.
                // Return an error indicating this rule category is not yet implemented.
                Err(crate::definitions::AdvancedValidationError::RuleParsing(
                    format!(
                        "Cross-pipeline validation not implemented: cannot load target pipeline '{}' data",
                        cp_rule.target_pipeline
                    ),
                ))
            } else {
                Ok((true, 0, None))
            }
        } else {
            Err(crate::definitions::AdvancedValidationError::RuleParsing(
                "Cross-pipeline rule missing configuration".to_string(),
            ))
        }
    }

    /// Execute a schema validation rule
    pub(crate) fn execute_schema_rule(
        &self,
        _rule: &crate::criteria::AdvancedValidationRule,
        _pipeline: &crate::validation::PipelineValidationFacts,
        _data: Option<&dyn crate::tabularfacts::ValidationTable>,
    ) -> Result<
        (
            bool,
            usize,
            Option<crate::advanced::results::ValidationRuleDetails>,
        ),
        crate::definitions::AdvancedValidationError,
    > {
        // Schema validation requires a schema definition to validate against.
        // The current rule model has no schema attachment point.
        Err(crate::definitions::AdvancedValidationError::RuleParsing(
            "Schema validation not implemented: no schema definition in rule configuration"
                .to_string(),
        ))
    }

    /// Execute a business logic validation rule
    pub(crate) fn execute_business_logic_rule(
        &self,
        _rule: &crate::criteria::AdvancedValidationRule,
        _pipeline: &crate::validation::PipelineValidationFacts,
        _data: Option<&dyn crate::tabularfacts::ValidationTable>,
    ) -> Result<
        (
            bool,
            usize,
            Option<crate::advanced::results::ValidationRuleDetails>,
        ),
        crate::definitions::AdvancedValidationError,
    > {
        // Business logic rules require domain-specific evaluation that
        // is not yet defined in the rule model.
        Err(crate::definitions::AdvancedValidationError::RuleParsing(
            "Business logic validation not implemented: no evaluator configured".to_string(),
        ))
    }
}
