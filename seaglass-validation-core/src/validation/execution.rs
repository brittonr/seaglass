//! Backend-neutral validation execution service.

#[derive(thiserror::Error, Debug)]
pub enum ValidationExecutionError {
    #[error("Execution failed: {0}")]
    Execution(String),

    #[error("Rule evaluation error: {0}")]
    RuleEvaluation(String),

    #[error("Pipeline access error: {0}")]
    PipelineAccess(String),
}

/// Create a passing result with an explicit timestamp.
pub fn create_passing_result(
    rule_id: &str,
    severity: seaglass_kernel::validation::Severity,
    executed_at: chrono::DateTime<chrono::Utc>,
) -> crate::advanced::results::ValidationRuleResult {
    crate::advanced::results::ValidationRuleResult {
        rule_id: rule_id.to_string(),
        passed: true,
        severity,
        violation_count: 0,
        executed_at,
        duration_ms: 0,
        details: None,
    }
}

#[derive(Debug, Default)]
pub struct ValidationExecutionService;

impl ValidationExecutionService {
    pub fn new() -> Self {
        Self
    }

    pub async fn execute_all_rules(
        &self,
        _pipeline: &crate::validation::PipelineValidationFacts,
    ) -> Result<Vec<crate::advanced::results::ValidationRuleResult>, ValidationExecutionError> {
        Ok(Vec::new())
    }

    pub async fn execute_rule_at(
        &self,
        rule: &crate::criteria::AdvancedValidationRule,
        _pipeline: &crate::validation::PipelineValidationFacts,
        executed_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::advanced::results::ValidationRuleResult, ValidationExecutionError> {
        Ok(create_passing_result(
            &rule.id,
            seaglass_kernel::validation::Severity::Info,
            executed_at,
        ))
    }

    pub async fn execute_rules_parallel_at(
        &self,
        rules: &[crate::criteria::AdvancedValidationRule],
        pipeline: &crate::validation::PipelineValidationFacts,
        executed_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<crate::advanced::results::ValidationRuleResult>, ValidationExecutionError> {
        let mut results = Vec::with_capacity(rules.len());
        for rule in rules {
            results.push(self.execute_rule_at(rule, pipeline, executed_at).await?);
        }
        Ok(results)
    }

    pub fn is_pipeline_ready(&self, pipeline: &crate::validation::PipelineValidationFacts) -> bool {
        pipeline.has_nodes
    }

    pub fn execute_pipeline_validation_at(
        &self,
        rules: &[crate::criteria::AdvancedValidationRule],
        _pipeline: &crate::validation::PipelineValidationFacts,
        executed_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<crate::advanced::results::ValidationRuleResult>, ValidationExecutionError> {
        let mut results = Vec::with_capacity(rules.len());
        for rule in rules {
            results.push(create_passing_result(&rule.id, rule.severity, executed_at));
        }
        Ok(results)
    }
}
