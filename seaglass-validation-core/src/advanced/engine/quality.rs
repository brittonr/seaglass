//! Data-quality rule evaluation.

impl crate::orchestration::AdvancedValidationEngine {
    /// Execute a data quality validation rule
    pub(crate) fn execute_data_quality_rule(
        &self,
        rule: &crate::criteria::AdvancedValidationRule,
        data: Option<&dyn crate::tabularfacts::ValidationTable>,
    ) -> Result<
        (
            bool,
            usize,
            Option<crate::advanced::results::ValidationRuleDetails>,
        ),
        crate::definitions::AdvancedValidationError,
    > {
        debug_assert!(
            rule.rule_type == crate::definitions::RuleCategory::DataQuality,
            "Rule type must be DataQuality"
        );
        debug_assert!(
            rule.data_quality_rule.is_some(),
            "Data quality rule must have configuration"
        );

        if let Some(dq_rule) = &rule.data_quality_rule {
            if let Some(table) = data {
                let mut violations = Vec::new();
                let metrics = table.statistical_metrics(&dq_rule.column)?;
                if metrics.count == 0 {
                    return Err(
                        crate::definitions::AdvancedValidationError::StatisticalAnalysis(format!(
                            "Column {} contains no rows",
                            dq_rule.column
                        )),
                    );
                }

                // Check completeness
                if let Some(min_completeness) = dq_rule.min_completeness {
                    let actual_completeness =
                        1.0 - (metrics.null_count as f64 / metrics.count as f64);
                    if actual_completeness < min_completeness {
                        violations.push(crate::advanced::results::DataQualityViolation {
                            violation_type: "Completeness".to_string(),
                            column: dq_rule.column.clone(),
                            expected: format!("{:.2}%", min_completeness * 100.0),
                            actual: format!("{:.2}%", actual_completeness * 100.0),
                            row_indices: None,
                        });
                    }
                }

                // Check null rate
                if let Some(max_null_rate) = dq_rule.max_null_rate {
                    let actual_null_rate = metrics.null_count as f64 / metrics.count as f64;
                    if actual_null_rate > max_null_rate {
                        violations.push(crate::advanced::results::DataQualityViolation {
                            violation_type: "NullRate".to_string(),
                            column: dq_rule.column.clone(),
                            expected: format!("{:.2}%", max_null_rate * 100.0),
                            actual: format!("{:.2}%", actual_null_rate * 100.0),
                            row_indices: None,
                        });
                    }
                }

                // Check for outliers if statistical bounds are defined
                if let Some(bounds) = &dq_rule.statistical_bounds {
                    let outlier_indices = table.outlier_indices(&dq_rule.column, bounds)?;
                    if !outlier_indices.is_empty() {
                        violations.push(crate::advanced::results::DataQualityViolation {
                            violation_type: "Outliers".to_string(),
                            column: dq_rule.column.clone(),
                            expected: "No outliers".to_string(),
                            actual: format!("{} outliers found", outlier_indices.len()),
                            row_indices: Some(outlier_indices),
                        });
                    }
                }

                let has_passed = violations.is_empty();

                Ok((
                    has_passed,
                    violations.len(),
                    Some(
                        crate::advanced::results::ValidationRuleDetails::DataQuality {
                            metrics,
                            violations,
                        },
                    ),
                ))
            } else {
                Ok((true, 0, None))
            }
        } else {
            Err(crate::definitions::AdvancedValidationError::RuleParsing(
                "Data quality rule missing configuration".to_string(),
            ))
        }
    }
}
