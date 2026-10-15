//! Polars shell for the backend-neutral advanced validation engine.

use seaglass_validation_core::validation::ValidationTable;

/// Concrete Polars validation engine.
pub struct AdvancedValidationEngine {
    core: seaglass_validation_core::advanced::AdvancedValidationEngine,
}

impl AdvancedValidationEngine {
    pub fn new() -> Self {
        Self {
            core: seaglass_validation_core::advanced::AdvancedValidationEngine::new(),
        }
    }

    pub fn add_rule(
        &mut self,
        rule: seaglass_validation_core::advanced::AdvancedValidationRule,
    ) -> Result<(), seaglass_validation_core::advanced::AdvancedValidationError> {
        self.core.add_rule(rule)
    }

    pub fn remove_rule(
        &mut self,
        rule_id: &str,
    ) -> Option<seaglass_validation_core::advanced::AdvancedValidationRule> {
        self.core.remove_rule(rule_id)
    }

    pub fn update_rule(
        &mut self,
        rule: seaglass_validation_core::advanced::AdvancedValidationRule,
    ) -> Result<(), seaglass_validation_core::advanced::AdvancedValidationError> {
        self.core.update_rule(rule)
    }

    pub fn get_rules(&self) -> Vec<&seaglass_validation_core::advanced::AdvancedValidationRule> {
        self.core.get_rules()
    }

    pub fn get_rules_by_type(
        &self,
        rule_type: seaglass_validation_core::advanced::RuleCategory,
    ) -> Vec<&seaglass_validation_core::advanced::AdvancedValidationRule> {
        self.core.get_rules_by_type(rule_type)
    }

    pub fn validate_pipeline_at(
        &self,
        pipeline_facts: &seaglass_validation_core::validation::PipelineValidationFacts,
        context: seaglass_validation_core::advanced::ExecutionContext,
        node_name: Option<&str>,
        data: Option<&polars::prelude::DataFrame>,
        executed_at: chrono::DateTime<chrono::Utc>,
    ) -> Vec<seaglass_validation_core::advanced::ValidationRuleResult> {
        let table = data.map(crate::tabular::PolarsValidationTable::new);
        let table_ref = table
            .as_ref()
            .map(|adapter| adapter as &dyn ValidationTable);
        self.core
            .validate_pipeline_at(pipeline_facts, context, node_name, table_ref, executed_at)
    }

    pub fn suggest_rules_at(
        &self,
        dataframe: &polars::prelude::DataFrame,
        created_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<
        Vec<seaglass_validation_core::advanced::AdvancedValidationRule>,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        let table = crate::tabular::PolarsValidationTable::new(dataframe);
        self.core.suggest_rules_at(&table, created_at)
    }
}

impl Default for AdvancedValidationEngine {
    fn default() -> Self {
        Self::new()
    }
}
