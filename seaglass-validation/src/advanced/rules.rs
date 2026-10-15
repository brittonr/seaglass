//! Functional core: validation rule configuration types.

/// Advanced validation rule configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct AdvancedValidationRule {
    /// Unique identifier for the rule
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description of what the rule validates
    pub description: String,
    /// Type of validation rule
    pub rule_type: super::validation_types::RuleCategory,
    /// Severity level
    pub severity: seaglass_ui_model::Severity,
    /// Whether the rule is currently active
    pub enabled: bool,
    /// Creation timestamp
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// Last update timestamp
    pub updated_at: chrono::DateTime<chrono::Utc>,
    /// Author of the rule
    pub author: Option<String>,
    /// Tags for categorization
    pub tags: Vec<String>,
    /// Custom validation expression (for Custom type)
    pub custom_expression: Option<super::validation_types::ValidationExpression>,
    /// Data quality configuration (for DataQuality type)
    pub data_quality_rule: Option<DataQualityRule>,
    /// Cross-pipeline configuration (for CrossPipeline type)
    pub cross_pipeline_rule: Option<CrossPipelineRule>,
    /// Node names this rule applies to (empty = all nodes)
    pub applies_to_nodes: Vec<String>,
    /// Column names this rule applies to (empty = all columns)
    pub applies_to_columns: Vec<String>,
    /// Execution context
    pub execution_context: super::validation_types::ExecutionContext,
}

/// Configuration for data quality validation rules
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct DataQualityRule {
    /// Column to validate
    pub column: String,
    /// Minimum completeness ratio (0.0 - 1.0)
    pub min_completeness: Option<f64>,
    /// Maximum null rate (0.0 - 1.0)
    pub max_null_rate: Option<f64>,
    /// Minimum unique value ratio
    pub min_unique_rate: Option<f64>,
    /// Maximum outlier rate
    pub max_outlier_rate: Option<f64>,
    /// Value range constraints
    pub value_range: Option<(f64, f64)>,
    /// Allowed values set
    pub allowed_values: Option<Vec<String>>,
    /// Pattern matching (regex)
    pub pattern: Option<String>,
    /// Statistical bounds
    pub statistical_bounds: Option<super::statistical::StatisticalBounds>,
}

/// Configuration for cross-pipeline validation rules
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct CrossPipelineRule {
    /// Source pipeline identifier
    pub source_pipeline: String,
    /// Source column to validate
    pub source_column: String,
    /// Target pipeline identifier
    pub target_pipeline: String,
    /// Target column to compare against
    pub target_column: String,
    /// Type of cross-pipeline validation
    pub validation_type: super::cross_pipeline::CrossPipelineValidationType,
    /// Tolerance for numeric comparisons
    pub tolerance: Option<f64>,
}
