//! Unified validation facade and report records.

/// Completed pipeline facts required by validation policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineValidationFacts {
    pub has_nodes: bool,
    pub report_name: String,
}

impl PipelineValidationFacts {
    pub fn new(has_nodes: bool, report_name: impl Into<String>) -> Self {
        Self {
            has_nodes,
            report_name: report_name.into(),
        }
    }
}

/// Unified validation domain errors
#[derive(thiserror::Error, Debug)]
pub enum ValidationDomainError {
    #[error("Rule validation error: {0}")]
    Rule(String),

    #[error("Report generation error: {0}")]
    Report(String),

    #[error("Execution error: {0}")]
    Execution(String),

    #[error("Template error: {0}")]
    Template(String),

    #[error("Editor operation error: {0}")]
    Editor(String),
}

/// Main validation facade service that coordinates all validation operations
///
/// This service provides a unified interface to all validation functionality,
/// replacing the previous pattern of importing multiple validation services.
pub struct ValidationService {
    rules: crate::catalog::ValidationRuleService,
    reports: crate::publication::ValidationReportService,
    execution: crate::runner::ValidationExecutionService,
    templates: crate::presets::ValidationTemplateService,
}

impl ValidationService {
    /// Create a new validation service with default configurations
    pub fn new() -> Self {
        Self {
            rules: crate::catalog::ValidationRuleService::new(),
            reports: crate::publication::ValidationReportService::new(),
            execution: crate::runner::ValidationExecutionService::new(),
            templates: crate::presets::ValidationTemplateService::new(),
        }
    }

    // AIDEV-NOTE: with_cache removed during extraction — was unused (param was `_cache_service`)

    /// Validate a pipeline using all configured rules with explicit shell-owned metadata.
    pub async fn validate_pipeline_at(
        &self,
        pipeline: &PipelineValidationFacts,
        generated_at: chrono::DateTime<chrono::Utc>,
        report_id: &str,
    ) -> Result<ValidationReport, ValidationDomainError> {
        // Execute all validation rules
        let results = self
            .execution
            .execute_all_rules(pipeline)
            .await
            .map_err(|e| ValidationDomainError::Execution(e.to_string()))?;

        // Generate comprehensive report
        self.reports
            .generate_comprehensive_report_at(pipeline, &results, generated_at, report_id)
            .await
            .map_err(|e| ValidationDomainError::Report(e.to_string()))
    }

    /// Get access to rule management
    pub fn rules(&self) -> &crate::catalog::ValidationRuleService {
        &self.rules
    }

    /// Get access to report generation
    pub fn reports(&self) -> &crate::publication::ValidationReportService {
        &self.reports
    }

    /// Get access to validation execution
    pub fn execution(&self) -> &crate::runner::ValidationExecutionService {
        &self.execution
    }

    /// Get access to template management
    pub fn templates(&self) -> &crate::presets::ValidationTemplateService {
        &self.templates
    }
}

impl Default for ValidationService {
    fn default() -> Self {
        Self::new()
    }
}

// Re-export report types
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct ValidationReport {
    pub metadata: ReportMetadata,
    pub summary: ValidationSummary,
    pub rule_results: Vec<crate::advanced::results::ValidationRuleResult>,
    pub recommendations: Vec<Recommendation>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ReportMetadata {
    pub report_id: String,
    pub generated_at: chrono::DateTime<chrono::Utc>,
    pub pipeline_name: String,
    pub total_rules_executed: usize,
}

impl Default for ReportMetadata {
    fn default() -> Self {
        Self {
            report_id: "default".to_string(),
            generated_at: chrono::DateTime::UNIX_EPOCH,
            pipeline_name: "Untitled Pipeline".to_string(),
            total_rules_executed: 0,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct ValidationSummary {
    pub total_validations: usize,
    pub passed_count: usize,
    pub failed: usize,
    pub warnings: usize,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Recommendation {
    pub severity: RecommendationSeverity,
    pub category: String,
    pub description: String,
    pub suggested_action: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum RecommendationSeverity {
    Low,
    Medium,
    High,
    Critical,
}
