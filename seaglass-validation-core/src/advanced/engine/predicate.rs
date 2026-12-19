//! Custom expression evaluation.

impl crate::orchestration::AdvancedValidationEngine {
    /// Execute a custom validation rule
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new validation values must fail compilation until custom-rule truth semantics are defined"
        )
    )]
    pub(crate) fn execute_custom_rule(
        &self,
        rule: &crate::criteria::AdvancedValidationRule,
        _pipeline: &crate::validation::PipelineValidationFacts,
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
            rule.rule_type == crate::definitions::RuleCategory::Custom,
            "Rule type must be Custom"
        );
        debug_assert!(
            rule.custom_expression.is_some(),
            "Custom rule must have expression"
        );

        if let Some(expression) = &rule.custom_expression {
            if let Some(table) = data {
                let context = std::collections::HashMap::new();
                let result = crate::advanced::formula::ExpressionEvaluator::evaluate_with_table(
                    expression, table, &context,
                )?;

                match result {
                    crate::definitions::ValidationValue::Boolean(passed) => {
                        let violations = if !passed {
                            vec!["Expression evaluated to false".to_string()]
                        } else {
                            vec![]
                        };

                        Ok((
                            passed,
                            violations.len(),
                            Some(crate::advanced::results::ValidationRuleDetails::Custom {
                                expression: format!("{expression:?}"),
                                violations,
                            }),
                        ))
                    }
                    crate::definitions::ValidationValue::String(_)
                    | crate::definitions::ValidationValue::Integer(_)
                    | crate::definitions::ValidationValue::Float(_)
                    | crate::definitions::ValidationValue::Null => {
                        Err(crate::definitions::AdvancedValidationError::RuleExecution(
                            "Custom expression must evaluate to boolean".to_string(),
                        ))
                    }
                }
            } else {
                Ok((true, 0, None))
            }
        } else {
            Err(crate::definitions::AdvancedValidationError::RuleParsing(
                "Custom rule missing expression".to_string(),
            ))
        }
    }
}
