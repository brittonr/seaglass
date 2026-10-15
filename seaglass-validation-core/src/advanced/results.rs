//! Functional core: result types for validation rule execution.

/// Result of executing a validation rule
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ValidationRuleResult {
    /// Rule ID that was executed
    pub rule_id: String,
    /// Whether the validation passed
    pub passed: bool,
    /// Severity of the validation
    pub severity: seaglass_kernel::validation::Severity,
    /// Number of violations found
    pub violation_count: usize,
    /// Execution timestamp
    pub executed_at: chrono::DateTime<chrono::Utc>,
    /// Execution duration in milliseconds
    pub duration_ms: u64,
    /// Detailed results
    pub details: Option<ValidationRuleDetails>,
}

/// Detailed validation results based on rule type
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum ValidationRuleDetails {
    /// Details for custom validation rules
    Custom {
        expression: String,
        violations: Vec<String>,
    },
    /// Details for data quality rules
    DataQuality {
        metrics: crate::analysisfacts::StatisticalMetrics,
        violations: Vec<DataQualityViolation>,
    },
    /// Details for cross-pipeline rules
    CrossPipeline {
        comparison_result: CrossPipelineComparisonResult,
    },
}

/// Data quality violation detail
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DataQualityViolation {
    pub violation_type: String,
    pub column: String,
    pub expected: String,
    pub actual: String,
    pub row_indices: Option<Vec<u64>>,
}

/// Cross-pipeline comparison result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CrossPipelineComparisonResult {
    pub matches: bool,
    pub mismatch_count: usize,
    pub total_compared: usize,
    pub details: Option<String>,
}
