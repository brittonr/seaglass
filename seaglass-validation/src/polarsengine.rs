//! Compatibility shell that converts pipeline models into validation facts.

/// Facade-compatible Polars validation engine.
pub struct AdvancedValidationEngine {
    adapter: seaglass_validation_polars::AdvancedValidationEngine,
}

impl AdvancedValidationEngine {
    pub fn new() -> Self {
        Self {
            adapter: seaglass_validation_polars::AdvancedValidationEngine::new(),
        }
    }

    pub fn add_rule(
        &mut self,
        rule: seaglass_validation_core::advanced::AdvancedValidationRule,
    ) -> Result<(), seaglass_validation_core::advanced::AdvancedValidationError> {
        self.adapter.add_rule(rule)
    }

    pub fn remove_rule(
        &mut self,
        rule_id: &str,
    ) -> Option<seaglass_validation_core::advanced::AdvancedValidationRule> {
        self.adapter.remove_rule(rule_id)
    }

    pub fn update_rule(
        &mut self,
        rule: seaglass_validation_core::advanced::AdvancedValidationRule,
    ) -> Result<(), seaglass_validation_core::advanced::AdvancedValidationError> {
        self.adapter.update_rule(rule)
    }

    pub fn get_rules(&self) -> Vec<&seaglass_validation_core::advanced::AdvancedValidationRule> {
        self.adapter.get_rules()
    }

    pub fn get_rules_by_type(
        &self,
        rule_type: seaglass_validation_core::advanced::RuleCategory,
    ) -> Vec<&seaglass_validation_core::advanced::AdvancedValidationRule> {
        self.adapter.get_rules_by_type(rule_type)
    }

    pub fn validate_pipeline_at(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
        context: seaglass_validation_core::advanced::ExecutionContext,
        node_name: Option<&str>,
        data: Option<&polars::prelude::DataFrame>,
        executed_at: chrono::DateTime<chrono::Utc>,
    ) -> Vec<seaglass_validation_core::advanced::ValidationRuleResult> {
        let pipeline_facts = seaglass_validation_core::validation::PipelineValidationFacts::new(
            !pipeline.pipeline.is_empty(),
            "Pipeline",
        );
        self.adapter
            .validate_pipeline_at(&pipeline_facts, context, node_name, data, executed_at)
    }

    pub fn suggest_rules_at(
        &self,
        dataframe: &polars::prelude::DataFrame,
        created_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<
        Vec<seaglass_validation_core::advanced::AdvancedValidationRule>,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        self.adapter.suggest_rules_at(dataframe, created_at)
    }
}

impl Default for AdvancedValidationEngine {
    fn default() -> Self {
        Self::new()
    }
}
