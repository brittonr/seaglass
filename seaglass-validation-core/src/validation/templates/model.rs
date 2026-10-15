//! Validation template records.

/// Template for creating validation rules.
#[derive(Debug, Clone)]
pub struct ValidationTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub rule_type: crate::definitions::RuleCategory,
    pub expression_template: String,
    pub parameters: Vec<String>,
    pub severity: String,
    pub tags: std::collections::HashSet<String>,
    // For backwards compatibility
    pub rule_template: RuleTemplate,
}

#[derive(Debug, Clone)]
pub struct RuleTemplate {
    pub rule_type: crate::definitions::RuleCategory,
    pub severity: seaglass_kernel::validation::Severity,
    pub execution_context: crate::advanced::ExecutionContext,
    pub data_quality_template: Option<DataQualityTemplate>,
    pub cross_pipeline_template: Option<CrossPipelineTemplate>,
    pub template_expression: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CrossPipelineTemplate {
    pub source_pipeline: String,
    pub target_pipeline: String,
    pub comparison_mode: String,
    pub validation_type: String,
    pub tolerance: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct DataQualityTemplate {
    pub min_completeness: Option<f64>,
    pub max_null_rate: Option<f64>,
    pub min_unique_rate: Option<f64>,
    pub max_outlier_rate: Option<f64>,
    pub value_range: Option<(f64, f64)>,
    pub pattern: Option<String>,
    pub statistical_bounds: Option<StatisticalBounds>,
}

#[derive(Debug, Clone)]
pub struct StatisticalBounds {
    pub mean_range: Option<(f64, f64)>,
    pub std_dev_range: Option<(f64, f64)>,
    pub percentile_ranges: Option<std::collections::HashMap<u8, (f64, f64)>>,
    pub z_score_threshold: Option<f64>,
}
