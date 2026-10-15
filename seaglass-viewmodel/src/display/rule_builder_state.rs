use crate::adapters::sql_expression::parse_custom_validation_expression;
use crate::ports::sql_expression::{
    SeaglassSqlExpressionAdapter, SqlExpressionPort, SqlWhereClauseRequest,
};
use chrono::Utc;
use seaglass_ui_model::Severity;
use seaglass_validation_core::advanced::{
    AdvancedValidationRule, CrossPipelineRule, CrossPipelineValidationType, DataQualityRule,
    ExecutionContext, RuleCategory, StatisticalBounds, ValidationExpression,
};
use seaglass_validation_core::validation::ValidationTemplate;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomExpressionStatus {
    Missing,
    Valid,
    Invalid(String),
}

pub fn validate_custom_expression_status(status: &CustomExpressionStatus) -> Result<(), String> {
    match status {
        CustomExpressionStatus::Missing => {
            Err("Custom expression is required for custom rules".to_string())
        }
        CustomExpressionStatus::Valid => Ok(()),
        CustomExpressionStatus::Invalid(message) => {
            Err(format!("Invalid expression syntax: {message}"))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuleBuilderState {
    pub rule_id: String,
    pub rule_name: String,
    pub description: String,
    pub rule_type: RuleCategory,
    pub severity: Severity,
    pub execution_context: ExecutionContext,
    pub applies_to_nodes: Vec<String>,
    pub applies_to_columns: Vec<String>,
    pub tags: Vec<String>,

    // Custom rule fields
    pub custom_expression_text: String,

    // Data quality rule fields
    pub dq_column: String,
    pub dq_min_completeness: String,
    pub dq_max_null_rate: String,
    pub dq_min_unique_rate: String,
    pub dq_max_outlier_rate: String,
    pub dq_value_range_min: String,
    pub dq_value_range_max: String,
    pub dq_pattern: String,
    pub dq_z_score_threshold: String,

    // Cross-pipeline rule fields
    pub cp_source_pipeline: String,
    pub cp_source_column: String,
    pub cp_target_pipeline: String,
    pub cp_target_column: String,
    pub cp_validation_type: CrossPipelineValidationType,
    pub cp_tolerance: String,
    pub cp_aggregation_type: String,

    pub errors: HashMap<String, String>,
}

impl RuleBuilderState {
    pub fn new_at(now: chrono::DateTime<Utc>) -> Self {
        Self {
            rule_id: format!("rule_{}", now.timestamp()),
            rule_name: String::new(),
            description: String::new(),
            rule_type: RuleCategory::Custom,
            severity: Severity::Warning,
            execution_context: ExecutionContext::PostExecution,
            applies_to_nodes: Vec::new(),
            applies_to_columns: Vec::new(),
            tags: Vec::new(),
            custom_expression_text: String::new(),
            dq_column: String::new(),
            dq_min_completeness: String::new(),
            dq_max_null_rate: String::new(),
            dq_min_unique_rate: String::new(),
            dq_max_outlier_rate: String::new(),
            dq_value_range_min: String::new(),
            dq_value_range_max: String::new(),
            dq_pattern: String::new(),
            dq_z_score_threshold: "2.0".to_string(),
            cp_source_pipeline: String::new(),
            cp_source_column: String::new(),
            cp_target_pipeline: String::new(),
            cp_target_column: String::new(),
            cp_validation_type: CrossPipelineValidationType::ExactMatch,
            cp_tolerance: "0.01".to_string(),
            cp_aggregation_type: String::new(),
            errors: HashMap::new(),
        }
    }

    pub fn from_rule_at(rule: AdvancedValidationRule, now: chrono::DateTime<Utc>) -> Self {
        let mut state = Self::new_at(now);

        state.rule_id = rule.id;
        state.rule_name = rule.name;
        state.description = rule.description;
        state.rule_type = rule.rule_type;
        state.severity = rule.severity;
        state.execution_context = rule.execution_context;
        state.applies_to_nodes = rule.applies_to_nodes;
        state.applies_to_columns = rule.applies_to_columns;
        state.tags = rule.tags;

        // Populate type-specific fields
        if let Some(dq_rule) = rule.data_quality_rule {
            state.dq_column = dq_rule.column;
            state.dq_min_completeness = dq_rule
                .min_completeness
                .map(|v| v.to_string())
                .unwrap_or_default();
            state.dq_max_null_rate = dq_rule
                .max_null_rate
                .map(|v| v.to_string())
                .unwrap_or_default();
            state.dq_min_unique_rate = dq_rule
                .min_unique_rate
                .map(|v| v.to_string())
                .unwrap_or_default();
            state.dq_max_outlier_rate = dq_rule
                .max_outlier_rate
                .map(|v| v.to_string())
                .unwrap_or_default();
            state.dq_pattern = dq_rule.pattern.unwrap_or_default();

            if let Some((min, max)) = dq_rule.value_range {
                state.dq_value_range_min = min.to_string();
                state.dq_value_range_max = max.to_string();
            }
        }

        if let Some(cp_rule) = rule.cross_pipeline_rule {
            state.cp_source_pipeline = cp_rule.source_pipeline;
            state.cp_source_column = cp_rule.source_column;
            state.cp_target_pipeline = cp_rule.target_pipeline;
            state.cp_target_column = cp_rule.target_column;
            state.cp_validation_type = cp_rule.validation_type;
            state.cp_tolerance = cp_rule.tolerance.map(|v| v.to_string()).unwrap_or_default();
        }

        state
    }

    pub fn from_template_at(template: ValidationTemplate, now: chrono::DateTime<Utc>) -> Self {
        let mut state = Self::new_at(now);

        state.rule_name = template.name;
        state.description = template.description;
        state.rule_type = template.rule_template.rule_type;
        state.severity = template.rule_template.severity;
        state.execution_context = template.rule_template.execution_context;
        state.tags = template.tags.into_iter().collect();

        // Apply template-specific defaults from template data
        if let Some(dq_template) = template.rule_template.data_quality_template {
            if let Some(min_completeness) = dq_template.min_completeness {
                state.dq_min_completeness = min_completeness.to_string();
            }
            if let Some(max_null_rate) = dq_template.max_null_rate {
                state.dq_max_null_rate = max_null_rate.to_string();
            }
            if let Some(min_unique_rate) = dq_template.min_unique_rate {
                state.dq_min_unique_rate = min_unique_rate.to_string();
            }
            if let Some(max_outlier_rate) = dq_template.max_outlier_rate {
                state.dq_max_outlier_rate = max_outlier_rate.to_string();
            }
            if let Some((min, max)) = dq_template.value_range {
                state.dq_value_range_min = min.to_string();
                state.dq_value_range_max = max.to_string();
            }
            if let Some(pattern) = dq_template.pattern {
                state.dq_pattern = pattern;
            }
            if let Some(bounds) = dq_template.statistical_bounds {
                state.dq_z_score_threshold = bounds.z_score_threshold.unwrap_or(2.0).to_string();
            }
        }

        if let Some(cp_template) = template.rule_template.cross_pipeline_template {
            state.cp_validation_type = match cp_template.validation_type.as_str() {
                "ExactMatch" => CrossPipelineValidationType::ExactMatch,
                "FuzzyMatch" => CrossPipelineValidationType::FuzzyMatch,
                "RangeCheck" => CrossPipelineValidationType::RangeCheck,
                "RowCount" => CrossPipelineValidationType::RowCount,
                "Aggregation" => CrossPipelineValidationType::Aggregation,
                _ => CrossPipelineValidationType::ExactMatch, // Default fallback
            };
            if let Some(tolerance) = cp_template.tolerance {
                state.cp_tolerance = tolerance.to_string();
            }
        }

        if let Some(expr_template) = template.rule_template.template_expression {
            state.custom_expression_text = expr_template;
        }

        state
    }

    /// Create the base rule structure with common fields
    fn to_validation_rule_at_create_base(
        &self,
        now: chrono::DateTime<Utc>,
    ) -> AdvancedValidationRule {
        AdvancedValidationRule {
            id: self.rule_id.clone(),
            name: self.rule_name.clone(),
            description: self.description.clone(),
            rule_type: self.rule_type,
            severity: self.severity,
            enabled: true,
            created_at: now,
            updated_at: now,
            author: Some("user".to_string()),
            tags: self.tags.clone(),
            custom_expression: None,
            data_quality_rule: None,
            cross_pipeline_rule: None,
            applies_to_nodes: self.applies_to_nodes.clone(),
            applies_to_columns: self.applies_to_columns.clone(),
            execution_context: self.execution_context.clone(),
        }
    }

    /// Build custom expression rule configuration
    fn to_validation_rule_at_build_custom(&self) -> Result<ValidationExpression, String> {
        if self.custom_expression_text.trim().is_empty() {
            return Err("Custom expression is required for custom rules".to_string());
        }

        parse_custom_validation_expression(&SqlWhereClauseRequest::new(
            self.custom_expression_text.clone(),
        ))
        .map_err(|diagnostic| format!("Invalid custom expression: {}", diagnostic.message))
    }

    /// Build data quality rule configuration
    fn to_validation_rule_at_build_data_quality(&self) -> DataQualityRule {
        let mut dq_rule = DataQualityRule {
            column: self.dq_column.clone(),
            min_completeness: self.parse_optional_f64(&self.dq_min_completeness),
            max_null_rate: self.parse_optional_f64(&self.dq_max_null_rate),
            min_unique_rate: self.parse_optional_f64(&self.dq_min_unique_rate),
            max_outlier_rate: self.parse_optional_f64(&self.dq_max_outlier_rate),
            value_range: None,
            allowed_values: None,
            pattern: if self.dq_pattern.is_empty() {
                None
            } else {
                Some(self.dq_pattern.clone())
            },
            statistical_bounds: None,
        };

        if !self.dq_value_range_min.is_empty() && !self.dq_value_range_max.is_empty() {
            if let (Ok(min), Ok(max)) = (
                self.dq_value_range_min.parse::<f64>(),
                self.dq_value_range_max.parse::<f64>(),
            ) {
                dq_rule.value_range = Some((min, max));
            }
        }

        if !self.dq_z_score_threshold.is_empty() {
            if let Ok(threshold) = self.dq_z_score_threshold.parse::<f64>() {
                dq_rule.statistical_bounds = Some(StatisticalBounds {
                    z_score_threshold: Some(threshold),
                    iqr_multiplier: Some(1.5),
                    percentile_bounds: Some((5.0, 95.0)),
                });
            }
        }

        dq_rule
    }

    /// Build cross-pipeline rule configuration
    fn to_validation_rule_at_build_cross_pipeline(&self) -> CrossPipelineRule {
        CrossPipelineRule {
            source_pipeline: self.cp_source_pipeline.clone(),
            source_column: self.cp_source_column.clone(),
            target_pipeline: self.cp_target_pipeline.clone(),
            target_column: self.cp_target_column.clone(),
            validation_type: self.cp_validation_type.clone(),
            tolerance: self.parse_optional_f64(&self.cp_tolerance),
        }
    }

    pub fn to_validation_rule_at(
        &self,
        now: chrono::DateTime<Utc>,
    ) -> Result<AdvancedValidationRule, String> {
        self.validate()?;

        let mut rule = self.to_validation_rule_at_create_base(now);

        // Build type-specific configuration
        match self.rule_type {
            RuleCategory::Custom => {
                rule.custom_expression = Some(self.to_validation_rule_at_build_custom()?);
            }
            RuleCategory::DataQuality => {
                rule.data_quality_rule = Some(self.to_validation_rule_at_build_data_quality());
            }
            RuleCategory::CrossPipeline => {
                rule.cross_pipeline_rule = Some(self.to_validation_rule_at_build_cross_pipeline());
            }
            _ => {}
        }

        Ok(rule)
    }

    pub fn validate_with_sql_port<P: SqlExpressionPort>(&self, port: &P) -> Result<(), String> {
        if self.rule_name.trim().is_empty() {
            return Err("Rule name is required".to_string());
        }

        if self.description.trim().is_empty() {
            return Err("Description is required".to_string());
        }

        match self.rule_type {
            RuleCategory::Custom => {
                validate_custom_expression_status(&self.custom_expression_status(port))?;
            }
            RuleCategory::DataQuality => {
                if self.dq_column.trim().is_empty() {
                    return Err("Column selection is required for data quality rules".to_string());
                }
            }
            RuleCategory::CrossPipeline => {
                if self.cp_source_pipeline.trim().is_empty() {
                    return Err("Source pipeline is required for cross-pipeline rules".to_string());
                }
                if self.cp_target_pipeline.trim().is_empty() {
                    return Err("Target pipeline is required for cross-pipeline rules".to_string());
                }
                if self.cp_source_column.trim().is_empty() {
                    return Err("Source column is required for cross-pipeline rules".to_string());
                }
                if self.cp_target_column.trim().is_empty() {
                    return Err("Target column is required for cross-pipeline rules".to_string());
                }
            }
            _ => {}
        }

        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_with_sql_port(&SeaglassSqlExpressionAdapter)
    }

    fn custom_expression_status<P: SqlExpressionPort>(&self, port: &P) -> CustomExpressionStatus {
        if self.custom_expression_text.trim().is_empty() {
            return CustomExpressionStatus::Missing;
        }

        let request = SqlWhereClauseRequest::new(self.custom_expression_text.clone());
        match port.validate_where_clause(&request) {
            Ok(_) => CustomExpressionStatus::Valid,
            Err(diagnostic) => CustomExpressionStatus::Invalid(diagnostic.message),
        }
    }

    fn parse_optional_f64(&self, value: &str) -> Option<f64> {
        if value.trim().is_empty() {
            None
        } else {
            value.parse().ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPLATE_ID: &str = "data_quality_basic";
    const TEMPLATE_NAME: &str = "Basic Data Quality";
    const RULE_NAME: &str = "Email quality";
    const RULE_DESCRIPTION: &str = "Validate email completeness";
    const RULE_COLUMN: &str = "email";
    const VALID_EXPRESSION: &str = "price > 0";
    const INVALID_EXPRESSION: &str = ">>> invalid <<<";
    const SQL_FAILURE_MESSAGE: &str = "mock SQL failure";
    const MISSING_EXPRESSION_ERROR: &str = "Custom expression is required for custom rules";

    #[derive(Debug, Clone, Copy)]
    struct StaticSqlPort {
        valid: bool,
    }

    impl SqlExpressionPort for StaticSqlPort {
        fn validate_where_clause(
            &self,
            request: &SqlWhereClauseRequest,
        ) -> Result<
            crate::ports::sql_expression::SqlWhereClauseValidation,
            crate::ports::sql_expression::SqlExpressionDiagnostic,
        > {
            if self.valid {
                Ok(crate::ports::sql_expression::SqlWhereClauseValidation::new(
                    request.clause.clone(),
                ))
            } else {
                Err(crate::ports::sql_expression::SqlExpressionDiagnostic::new(
                    SQL_FAILURE_MESSAGE,
                ))
            }
        }
    }

    #[test]
    fn from_template_accepts_core_validation_template() {
        let service = seaglass_validation_core::validation::ValidationTemplateService::new();
        let template = service
            .get_template(TEMPLATE_ID)
            .expect("core template fixture must exist")
            .clone();

        let state = RuleBuilderState::from_template_at(template, chrono::DateTime::UNIX_EPOCH);

        assert_eq!(state.rule_name, TEMPLATE_NAME);
        assert_eq!(state.rule_type, RuleCategory::DataQuality);
        assert_eq!(state.execution_context, ExecutionContext::PostExecution);
    }

    #[test]
    fn data_quality_state_exports_core_validation_rule() {
        let mut state = RuleBuilderState::new_at(chrono::DateTime::UNIX_EPOCH);
        state.rule_name = RULE_NAME.to_string();
        state.description = RULE_DESCRIPTION.to_string();
        state.rule_type = RuleCategory::DataQuality;
        state.dq_column = RULE_COLUMN.to_string();

        let rule = state
            .to_validation_rule_at(chrono::DateTime::UNIX_EPOCH)
            .expect("valid data quality state should export a rule");

        assert_eq!(rule.name, RULE_NAME);
        assert_eq!(rule.rule_type, RuleCategory::DataQuality);
        assert!(rule.data_quality_rule.is_some());
    }

    #[test]
    fn custom_expression_status_accepts_valid_fact() {
        let result = validate_custom_expression_status(&CustomExpressionStatus::Valid);

        assert!(result.is_ok());
    }

    #[test]
    fn custom_expression_status_rejects_invalid_fact() {
        let error = validate_custom_expression_status(&CustomExpressionStatus::Invalid(
            SQL_FAILURE_MESSAGE.to_string(),
        ))
        .expect_err("invalid expression facts must fail closed");

        assert!(error.contains(SQL_FAILURE_MESSAGE));
    }

    #[test]
    fn custom_rule_validation_accepts_injected_sql_port() {
        let mut state = RuleBuilderState::new_at(chrono::DateTime::UNIX_EPOCH);
        state.rule_name = RULE_NAME.to_string();
        state.description = RULE_DESCRIPTION.to_string();
        state.rule_type = RuleCategory::Custom;
        state.custom_expression_text = VALID_EXPRESSION.to_string();

        let result = state.validate_with_sql_port(&StaticSqlPort { valid: true });

        assert!(result.is_ok());
    }

    #[test]
    fn custom_rule_validation_rejects_failed_sql_port() {
        let mut state = RuleBuilderState::new_at(chrono::DateTime::UNIX_EPOCH);
        state.rule_name = RULE_NAME.to_string();
        state.description = RULE_DESCRIPTION.to_string();
        state.rule_type = RuleCategory::Custom;
        state.custom_expression_text = INVALID_EXPRESSION.to_string();

        let error = state
            .validate_with_sql_port(&StaticSqlPort { valid: false })
            .expect_err("failed SQL port must fail closed");

        assert!(error.contains(SQL_FAILURE_MESSAGE));
    }

    #[test]
    fn custom_rule_validation_rejects_missing_expression() {
        let mut state = RuleBuilderState::new_at(chrono::DateTime::UNIX_EPOCH);
        state.rule_name = RULE_NAME.to_string();
        state.description = RULE_DESCRIPTION.to_string();
        state.rule_type = RuleCategory::Custom;

        let error = state
            .to_validation_rule_at(chrono::DateTime::UNIX_EPOCH)
            .expect_err("custom rule without expression must fail closed");

        assert!(error.contains(MISSING_EXPRESSION_ERROR));
    }
}
