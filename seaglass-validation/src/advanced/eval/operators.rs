impl ExpressionEvaluator {
    fn evaluate_binary_op(
        input: BinaryInput<'_>,
        dataframe: &polars::prelude::DataFrame,
        context: &std::collections::HashMap<String, super::validation_types::ValidationValue>,
        depth: u32,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        let left_value = Self::evaluate_at_depth(input.left, dataframe, context, depth)?;
        let right_value = Self::evaluate_at_depth(input.right, dataframe, context, depth)?;

        match input.operator {
            "=" | "==" => Ok(super::validation_types::ValidationValue::Boolean(
                left_value == right_value,
            )),
            "!=" | "<>" => Ok(super::validation_types::ValidationValue::Boolean(
                left_value != right_value,
            )),
            "AND" => match (left_value, right_value) {
                (
                    super::validation_types::ValidationValue::Boolean(l),
                    super::validation_types::ValidationValue::Boolean(r),
                ) => Ok(super::validation_types::ValidationValue::Boolean(l && r)),
                _ => Err(
                    super::validation_types::AdvancedValidationError::RuleExecution(
                        "AND requires boolean operands".to_string(),
                    ),
                ),
            },
            "OR" => match (left_value, right_value) {
                (
                    super::validation_types::ValidationValue::Boolean(l),
                    super::validation_types::ValidationValue::Boolean(r),
                ) => Ok(super::validation_types::ValidationValue::Boolean(l || r)),
                _ => Err(
                    super::validation_types::AdvancedValidationError::RuleExecution(
                        "OR requires boolean operands".to_string(),
                    ),
                ),
            },
            ">" | "<" | ">=" | "<=" => {
                Self::evaluate_comparison(left_value, input.operator, right_value)
            }
            _ => Err(
                super::validation_types::AdvancedValidationError::RuleExecution(format!(
                    "Unknown operator: {}",
                    input.operator
                )),
            ),
        }
    }

    fn evaluate_unary_op(
        operator: &str,
        operand: &super::validation_types::ValidationExpression,
        dataframe: &polars::prelude::DataFrame,
        context: &std::collections::HashMap<String, super::validation_types::ValidationValue>,
        depth: u32,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        let operand_value = Self::evaluate_at_depth(operand, dataframe, context, depth)?;

        match operator {
            "NOT" => match operand_value {
                super::validation_types::ValidationValue::Boolean(b) => {
                    Ok(super::validation_types::ValidationValue::Boolean(!b))
                }
                super::validation_types::ValidationValue::String(_)
                | super::validation_types::ValidationValue::Integer(_)
                | super::validation_types::ValidationValue::Float(_)
                | super::validation_types::ValidationValue::Null => Err(
                    super::validation_types::AdvancedValidationError::RuleExecution(
                        "NOT requires boolean operand".to_string(),
                    ),
                ),
            },
            "-" => match operand_value {
                super::validation_types::ValidationValue::Integer(i) => {
                    Ok(super::validation_types::ValidationValue::Integer(-i))
                }
                super::validation_types::ValidationValue::Float(f) => {
                    Ok(super::validation_types::ValidationValue::Float(-f))
                }
                super::validation_types::ValidationValue::String(_)
                | super::validation_types::ValidationValue::Boolean(_)
                | super::validation_types::ValidationValue::Null => Err(
                    super::validation_types::AdvancedValidationError::RuleExecution(
                        "Negation requires numeric operand".to_string(),
                    ),
                ),
            },
            _ => Err(
                super::validation_types::AdvancedValidationError::RuleExecution(format!(
                    "Unknown unary operator: {operator}"
                )),
            ),
        }
    }

    fn evaluate_comparison(
        left: super::validation_types::ValidationValue,
        operator: &str,
        right: super::validation_types::ValidationValue,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        match (left, right) {
            (
                super::validation_types::ValidationValue::Integer(l),
                super::validation_types::ValidationValue::Integer(r),
            ) => {
                let is_satisfied = match operator {
                    ">" => l > r,
                    "<" => l < r,
                    ">=" => l >= r,
                    "<=" => l <= r,
                    _ => {
                        return Err(
                            super::validation_types::AdvancedValidationError::RuleExecution(
                                "Invalid comparison".to_string(),
                            ),
                        );
                    }
                };
                Ok(super::validation_types::ValidationValue::Boolean(
                    is_satisfied,
                ))
            }
            (
                super::validation_types::ValidationValue::Float(l),
                super::validation_types::ValidationValue::Float(r),
            ) => {
                let is_satisfied = match operator {
                    ">" => l > r,
                    "<" => l < r,
                    ">=" => l >= r,
                    "<=" => l <= r,
                    _ => {
                        return Err(
                            super::validation_types::AdvancedValidationError::RuleExecution(
                                "Invalid comparison".to_string(),
                            ),
                        );
                    }
                };
                Ok(super::validation_types::ValidationValue::Boolean(
                    is_satisfied,
                ))
            }
            _ => Err(
                super::validation_types::AdvancedValidationError::RuleExecution(
                    "Comparison requires numeric operands".to_string(),
                ),
            ),
        }
    }
}
