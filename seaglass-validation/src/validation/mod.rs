//! Validation management — CRUD for validation rules, templates, export/import, and column tracking.
//!
//! This is the UI-facing service layer. It delegates execution to `seaglass-pipeline::validation`
//! and consumes advanced rule types from `services::advanced_validation`. Web components interact
//! with this module through `ValidationService` and its sub-services.
//!
//! Mixed: pure validation logic (functional core) and validation orchestration (imperative shell).

pub mod converters;
#[path = "column_validation/mod.rs"]
pub mod fields;
#[path = "export.rs"]
pub mod packaging;
pub mod reports;
pub mod rules;
#[path = "execution.rs"]
pub mod runner;
pub mod templates;

pub mod column_validation {
    pub use super::fields::*;
}

pub mod execution {
    pub use super::runner::*;
}

pub mod export {
    pub use super::packaging::*;
}

// Re-export main services
pub use column_validation::{
    ColumnDependency, ColumnReferenceType, ColumnValidationService, ValidationIssue,
    ValidationResult,
};
pub use converters::{
    issue_to_rule_at, issue_to_rule_with_index, result_to_rules_at, IssueToRuleOptions,
    ToAdvancedRule, ToAdvancedRules,
};
pub use execution::ValidationExecutionService;
pub use export::ValidationExportService;
pub use reports::ValidationReportService;
pub use rules::ValidationRuleService;
pub use seaglass_ui_model::Severity;
pub use templates::{ValidationTemplate, ValidationTemplateService};

/// Unified validation domain errors
#[derive(thiserror::Error, Debug)]
pub enum ValidationDomainError {
    #[error("Rule validation error: {0}")]
    Rule(String),

    #[error("Report generation error: {0}")]
    Report(String),

    #[error("Execution error: {0}")]
    Execution(String),

    #[error("Export error: {0}")]
    Export(String),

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
    rules: ValidationRuleService,
    reports: ValidationReportService,
    execution: ValidationExecutionService,
    export: ValidationExportService,
    templates: ValidationTemplateService,
}

impl ValidationService {
    /// Create a new validation service with default configurations
    pub fn new() -> Self {
        Self {
            rules: ValidationRuleService::new(),
            reports: ValidationReportService::new(),
            execution: ValidationExecutionService::new(),
            export: ValidationExportService::new(),
            templates: ValidationTemplateService::new(),
        }
    }

    // AIDEV-NOTE: with_cache removed during extraction — was unused (param was `_cache_service`)

    /// Validate a pipeline using all configured rules with explicit shell-owned metadata.
    pub async fn validate_pipeline_at(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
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
    pub fn rules(&self) -> &ValidationRuleService {
        &self.rules
    }

    /// Get access to report generation
    pub fn reports(&self) -> &ValidationReportService {
        &self.reports
    }

    /// Get access to validation execution
    pub fn execution(&self) -> &ValidationExecutionService {
        &self.execution
    }

    /// Get access to export functionality
    pub fn export(&self) -> &ValidationExportService {
        &self.export
    }

    /// Get access to template management
    pub fn templates(&self) -> &ValidationTemplateService {
        &self.templates
    }
}

impl Default for ValidationService {
    fn default() -> Self {
        Self::new()
    }
}

// Common validation types used across the domain
pub use crate::advanced::{AdvancedValidationRule, RuleCategory, ValidationRuleResult};

// Re-export report types
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct ValidationReport {
    pub metadata: ReportMetadata,
    pub summary: ValidationSummary,
    pub rule_results: Vec<ValidationRuleResult>,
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
