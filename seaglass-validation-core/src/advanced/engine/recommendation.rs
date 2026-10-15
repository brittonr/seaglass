//! Deterministic rule suggestions.

impl crate::orchestration::AdvancedValidationEngine {
    /// Get rule suggestions based on data characteristics with an explicit timestamp.
    pub fn suggest_rules_at(
        &self,
        table: &dyn crate::tabularfacts::ValidationTable,
        created_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<
        Vec<crate::criteria::AdvancedValidationRule>,
        crate::definitions::AdvancedValidationError,
    > {
        const NULL_RATE_SUGGESTION_THRESHOLD: f64 = 0.05;
        const MIN_COMPLETENESS_SUGGESTION: f64 = 0.95;
        const Z_SCORE_SUGGESTION_THRESHOLD: f64 = 2.0;

        let profiles = table.column_profiles()?;
        let suggestion_item_count = profiles
            .len()
            .saturating_mul(super::AUTO_RULE_SUGGESTIONS_PER_COLUMN);
        let mut suggestions = Vec::with_capacity(suggestion_item_count);

        for profile in profiles {
            if profile.row_count == 0 {
                return Err(crate::definitions::AdvancedValidationError::DataAccess(
                    format!("Column {} contains no rows", profile.name),
                ));
            }
            if profile.null_count > profile.row_count {
                return Err(crate::definitions::AdvancedValidationError::DataAccess(
                    format!("Column {} null count exceeds its row count", profile.name),
                ));
            }

            let null_rate = profile.null_count as f64 / profile.row_count as f64;
            if null_rate > NULL_RATE_SUGGESTION_THRESHOLD {
                suggestions.push(self.create_completeness_rule(
                    &profile.name,
                    MIN_COMPLETENESS_SUGGESTION,
                    created_at,
                ));
            }
            if profile.is_numeric {
                suggestions.push(self.create_outlier_detection_rule(
                    &profile.name,
                    Z_SCORE_SUGGESTION_THRESHOLD,
                    created_at,
                ));
            }
        }

        debug_assert!(suggestions.len() <= suggestion_item_count);
        Ok(suggestions)
    }

    /// Create a completeness validation rule
    fn create_completeness_rule(
        &self,
        column: &str,
        min_completeness: f64,
        now: chrono::DateTime<chrono::Utc>,
    ) -> crate::criteria::AdvancedValidationRule {
        crate::criteria::AdvancedValidationRule {
            id: format!("auto_completeness_{column}"),
            name: format!("Completeness check for {column}"),
            description: format!(
                "Ensure {} has at least {:.0}% complete values",
                column,
                min_completeness * 100.0
            ),
            rule_type: crate::definitions::RuleCategory::DataQuality,
            severity: seaglass_kernel::validation::Severity::Warning,
            enabled: true,
            created_at: now,
            updated_at: now,
            author: Some("System".to_string()),
            tags: vec!["auto-generated".to_string(), "completeness".to_string()],
            custom_expression: None,
            data_quality_rule: Some(crate::criteria::DataQualityRule {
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
            execution_context: crate::definitions::ExecutionContext::PostNode,
        }
    }

    /// Create an outlier detection rule
    fn create_outlier_detection_rule(
        &self,
        column: &str,
        z_score_threshold: f64,
        now: chrono::DateTime<chrono::Utc>,
    ) -> crate::criteria::AdvancedValidationRule {
        crate::criteria::AdvancedValidationRule {
            id: format!("auto_outlier_{column}"),
            name: format!("Outlier detection for {column}"),
            description: format!("Detect outliers in {column} using z-score > {z_score_threshold}"),
            rule_type: crate::definitions::RuleCategory::DataQuality,
            severity: seaglass_kernel::validation::Severity::Info,
            enabled: true,
            created_at: now,
            updated_at: now,
            author: Some("System".to_string()),
            tags: vec![
                "auto-generated".to_string(),
                "outlier-detection".to_string(),
            ],
            custom_expression: None,
            data_quality_rule: Some(crate::criteria::DataQualityRule {
                column: column.to_string(),
                min_completeness: None,
                max_null_rate: None,
                min_unique_rate: None,
                max_outlier_rate: Some(0.05), // Flag if more than 5% are outliers
                value_range: None,
                allowed_values: None,
                pattern: None,
                statistical_bounds: Some(crate::analysisfacts::StatisticalBounds {
                    z_score_threshold: Some(z_score_threshold),
                    iqr_multiplier: None,
                    percentile_bounds: None,
                }),
            }),
            cross_pipeline_rule: None,
            applies_to_nodes: vec![],
            applies_to_columns: vec![column.to_string()],
            execution_context: crate::definitions::ExecutionContext::PostNode,
        }
    }
}
