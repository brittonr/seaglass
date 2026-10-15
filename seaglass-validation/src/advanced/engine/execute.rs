impl AdvancedValidationEngine {
    /// Validate rule configuration
    fn validate_rule(
        &self,
        rule: &super::rules::AdvancedValidationRule,
    ) -> Result<(), super::validation_types::AdvancedValidationError> {
        debug_assert!(!rule.id.is_empty(), "Rule ID cannot be empty");
        debug_assert!(!rule.name.is_empty(), "Rule name cannot be empty");

        // Ensure rule has appropriate configuration for its type
        match rule.rule_type {
            super::validation_types::RuleCategory::Custom => {
                if rule.custom_expression.is_none() {
                    return Err(
                        super::validation_types::AdvancedValidationError::RuleParsing(
                            "Custom rule must have an expression".to_string(),
                        ),
                    );
                }
            }
            super::validation_types::RuleCategory::DataQuality => {
                if rule.data_quality_rule.is_none() {
                    return Err(
                        super::validation_types::AdvancedValidationError::RuleParsing(
                            "Data quality rule must have configuration".to_string(),
                        ),
                    );
                }
            }
            super::validation_types::RuleCategory::CrossPipeline => {
                if rule.cross_pipeline_rule.is_none() {
                    return Err(
                        super::validation_types::AdvancedValidationError::RuleParsing(
                            "Cross-pipeline rule must have configuration".to_string(),
                        ),
                    );
                }
            }
            _ => {}
        }

        Ok(())
    }

    /// Execute a custom validation rule
    fn execute_custom_rule(
        &self,
        rule: &super::rules::AdvancedValidationRule,
        _pipeline: &seaglass_types::pipeline::Pipeline,
        data: Option<&polars::prelude::DataFrame>,
    ) -> Result<
        (bool, usize, Option<super::results::ValidationRuleDetails>),
        super::validation_types::AdvancedValidationError,
    > {
        debug_assert!(
            rule.rule_type == super::validation_types::RuleCategory::Custom,
            "Rule type must be Custom"
        );
        debug_assert!(
            rule.custom_expression.is_some(),
            "Custom rule must have expression"
        );

        if let Some(expression) = &rule.custom_expression {
            if let Some(df) = data {
                // Evaluate expression against the polars::prelude::DataFrame
                let context = std::collections::HashMap::new(); // Would be populated with actual values
                let result = super::expression_evaluator::ExpressionEvaluator::evaluate(
                    expression, df, &context,
                )?;

                match result {
                    super::validation_types::ValidationValue::Boolean(passed) => {
                        let violations = if !passed {
                            vec![format!("Expression evaluated to false")]
                        } else {
                            vec![]
                        };

                        Ok((
                            passed,
                            violations.len(),
                            Some(super::results::ValidationRuleDetails::Custom {
                                expression: format!("{expression:?}"),
                                violations,
                            }),
                        ))
                    }
                    super::validation_types::ValidationValue::String(_)
                    | super::validation_types::ValidationValue::Integer(_)
                    | super::validation_types::ValidationValue::Float(_)
                    | super::validation_types::ValidationValue::Null => Err(
                        super::validation_types::AdvancedValidationError::RuleExecution(
                            "Custom expression must evaluate to boolean".to_string(),
                        ),
                    ),
                }
            } else {
                Ok((true, 0, None))
            }
        } else {
            Err(
                super::validation_types::AdvancedValidationError::RuleParsing(
                    "Custom rule missing expression".to_string(),
                ),
            )
        }
    }

    /// Execute a data quality validation rule
    fn execute_data_quality_rule(
        &self,
        rule: &super::rules::AdvancedValidationRule,
        data: Option<&polars::prelude::DataFrame>,
    ) -> Result<
        (bool, usize, Option<super::results::ValidationRuleDetails>),
        super::validation_types::AdvancedValidationError,
    > {
        debug_assert!(
            rule.rule_type == super::validation_types::RuleCategory::DataQuality,
            "Rule type must be DataQuality"
        );
        debug_assert!(
            rule.data_quality_rule.is_some(),
            "Data quality rule must have configuration"
        );

        if let Some(dq_rule) = &rule.data_quality_rule {
            if let Some(df) = data {
                let mut violations = Vec::new();

                // Analyze the specified column
                let metrics =
                    super::statistical::StatisticalAnalyzer::analyze_column(df, &dq_rule.column)?;

                // Check completeness
                if let Some(min_completeness) = dq_rule.min_completeness {
                    let actual_completeness =
                        1.0 - (metrics.null_count as f64 / metrics.count as f64);
                    if actual_completeness < min_completeness {
                        violations.push(super::results::DataQualityViolation {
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
                        violations.push(super::results::DataQualityViolation {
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
                    if let Ok(column) = df.column(&dq_rule.column) {
                        let series = column.as_materialized_series();
                        let outlier_indices = if let Some(z_threshold) = bounds.z_score_threshold {
                            super::statistical::StatisticalAnalyzer::detect_outliers_zscore(
                                series,
                                z_threshold,
                            )?
                        } else if let Some(iqr_mult) = bounds.iqr_multiplier {
                            super::statistical::StatisticalAnalyzer::detect_outliers_iqr(
                                series, iqr_mult,
                            )?
                        } else {
                            vec![]
                        };

                        if !outlier_indices.is_empty() {
                            violations.push(super::results::DataQualityViolation {
                                violation_type: "Outliers".to_string(),
                                column: dq_rule.column.clone(),
                                expected: "No outliers".to_string(),
                                actual: format!("{} outliers found", outlier_indices.len()),
                                row_indices: Some(outlier_indices),
                            });
                        }
                    }
                }

                let has_passed = violations.is_empty();

                Ok((
                    has_passed,
                    violations.len(),
                    Some(super::results::ValidationRuleDetails::DataQuality {
                        metrics,
                        violations,
                    }),
                ))
            } else {
                Ok((true, 0, None))
            }
        } else {
            Err(
                super::validation_types::AdvancedValidationError::RuleParsing(
                    "Data quality rule missing configuration".to_string(),
                ),
            )
        }
    }

    /// Execute a cross-pipeline validation rule
    fn execute_cross_pipeline_rule(
        &self,
        rule: &super::rules::AdvancedValidationRule,
        _pipeline: &seaglass_types::pipeline::Pipeline,
        data: Option<&polars::prelude::DataFrame>,
    ) -> Result<
        (bool, usize, Option<super::results::ValidationRuleDetails>),
        super::validation_types::AdvancedValidationError,
    > {
        if let Some(cp_rule) = &rule.cross_pipeline_rule {
            if let Some(_df) = data {
                // Cross-pipeline validation requires loading the target pipeline's data,
                // which is an I/O operation not available in the validation engine.
                // Return an error indicating this rule category is not yet implemented.
                Err(
                    super::validation_types::AdvancedValidationError::RuleParsing(format!(
                        "Cross-pipeline validation not implemented: cannot load target pipeline '{}' data",
                        cp_rule.target_pipeline
                    )),
                )
            } else {
                Ok((true, 0, None))
            }
        } else {
            Err(
                super::validation_types::AdvancedValidationError::RuleParsing(
                    "Cross-pipeline rule missing configuration".to_string(),
                ),
            )
        }
    }

    /// Execute a schema validation rule
    fn execute_schema_rule(
        &self,
        _rule: &super::rules::AdvancedValidationRule,
        _pipeline: &seaglass_types::pipeline::Pipeline,
        _data: Option<&polars::prelude::DataFrame>,
    ) -> Result<
        (bool, usize, Option<super::results::ValidationRuleDetails>),
        super::validation_types::AdvancedValidationError,
    > {
        // Schema validation requires a schema definition to validate against.
        // The current rule model has no schema attachment point.
        Err(
            super::validation_types::AdvancedValidationError::RuleParsing(
                "Schema validation not implemented: no schema definition in rule configuration"
                    .to_string(),
            ),
        )
    }

    /// Execute a business logic validation rule
    fn execute_business_logic_rule(
        &self,
        _rule: &super::rules::AdvancedValidationRule,
        _pipeline: &seaglass_types::pipeline::Pipeline,
        _data: Option<&polars::prelude::DataFrame>,
    ) -> Result<
        (bool, usize, Option<super::results::ValidationRuleDetails>),
        super::validation_types::AdvancedValidationError,
    > {
        // Business logic rules require domain-specific evaluation that
        // is not yet defined in the rule model.
        Err(
            super::validation_types::AdvancedValidationError::RuleParsing(
                "Business logic validation not implemented: no evaluator configured".to_string(),
            ),
        )
    }
}
