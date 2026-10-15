impl AdvancedValidationEngine {
    /// Get rule suggestions based on data characteristics with an explicit timestamp.
    pub fn suggest_rules_at(
        &self,
        df: &polars::prelude::DataFrame,
        created_at: chrono::DateTime<chrono::Utc>,
    ) -> Vec<super::rules::AdvancedValidationRule> {
        debug_assert!(
            df.width() > 0,
            "polars::prelude::DataFrame must have columns"
        );
        debug_assert!(df.height() > 0, "polars::prelude::DataFrame must have rows");

        let column_count = df.width();
        let suggestion_slot_count = column_count.saturating_mul(RULE_SUGGESTIONS_PER_COLUMN);
        let mut suggestions = Vec::with_capacity(suggestion_slot_count);

        // Analyze each column and suggest appropriate rules
        for column_name in df.get_column_names() {
            if let Ok(series) = df.column(column_name) {
                // Suggest completeness check for columns with nulls
                if series.null_count() > 0 {
                    let null_rate = series.null_count() as f64 / series.len() as f64;
                    if null_rate > 0.05 {
                        suggestions.push(self.create_completeness_rule(
                            column_name,
                            0.95,
                            created_at,
                        ));
                    }
                }

                // Suggest statistical bounds for numeric columns
                if series.dtype().is_numeric() {
                    suggestions.push(self.create_outlier_detection_rule(
                        column_name,
                        2.0,
                        created_at,
                    ));
                }
            }
        }

        let max_suggestion_count = df.width().saturating_mul(RULE_SUGGESTIONS_PER_COLUMN);
        debug_assert!(
            suggestions.len() <= max_suggestion_count,
            "Too many suggestions for column count"
        );
        suggestions
    }

    /// Create a completeness validation rule
    fn create_completeness_rule(
        &self,
        column: &str,
        min_completeness: f64,
        now: chrono::DateTime<chrono::Utc>,
    ) -> super::rules::AdvancedValidationRule {
        super::rules::AdvancedValidationRule {
            id: format!("auto_completeness_{column}"),
            name: format!("Completeness check for {column}"),
            description: format!(
                "Ensure {} has at least {:.0}% complete values",
                column,
                min_completeness * 100.0
            ),
            rule_type: super::validation_types::RuleCategory::DataQuality,
            severity: seaglass_ui_model::Severity::Warning,
            enabled: true,
            created_at: now,
            updated_at: now,
            author: Some("System".to_string()),
            tags: vec!["auto-generated".to_string(), "completeness".to_string()],
            custom_expression: None,
            data_quality_rule: Some(super::rules::DataQualityRule {
                column: column.to_string(),
                min_completeness: Some(min_completeness),
                max_null_rate: None,
                min_unique_rate: None,
                max_outlier_rate: None,
                value_range: None,
                allowed_values: None,
                pattern: None,
                statistical_bounds: None,
            }),
            cross_pipeline_rule: None,
            applies_to_nodes: vec![],
            applies_to_columns: vec![column.to_string()],
            execution_context: super::validation_types::ExecutionContext::PostNode,
        }
    }

    /// Create an outlier detection rule
    fn create_outlier_detection_rule(
        &self,
        column: &str,
        z_score_threshold: f64,
        now: chrono::DateTime<chrono::Utc>,
    ) -> super::rules::AdvancedValidationRule {
        super::rules::AdvancedValidationRule {
            id: format!("auto_outlier_{column}"),
            name: format!("Outlier detection for {column}"),
            description: format!("Detect outliers in {column} using z-score > {z_score_threshold}"),
            rule_type: super::validation_types::RuleCategory::DataQuality,
            severity: seaglass_ui_model::Severity::Info,
            enabled: true,
            created_at: now,
            updated_at: now,
            author: Some("System".to_string()),
            tags: vec![
                "auto-generated".to_string(),
                "outlier-detection".to_string(),
            ],
            custom_expression: None,
            data_quality_rule: Some(super::rules::DataQualityRule {
                column: column.to_string(),
                min_completeness: None,
                max_null_rate: None,
                min_unique_rate: None,
                max_outlier_rate: Some(0.05), // Flag if more than 5% are outliers
                value_range: None,
                allowed_values: None,
                pattern: None,
                statistical_bounds: Some(super::statistical::StatisticalBounds {
                    z_score_threshold: Some(z_score_threshold),
                    iqr_multiplier: None,
                    percentile_bounds: None,
                }),
            }),
            cross_pipeline_rule: None,
            applies_to_nodes: vec![],
            applies_to_columns: vec![column.to_string()],
            execution_context: super::validation_types::ExecutionContext::PostNode,
        }
    }
}
