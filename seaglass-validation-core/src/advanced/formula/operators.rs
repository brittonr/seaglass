//! Binary, unary, and comparison evaluation.

impl super::ExpressionEvaluator {
    pub(super) fn evaluate_binary_op<T: crate::tabularfacts::ValidationTable + ?Sized>(
        input: super::BinaryInput<'_>,
        table: &T,
        context: &std::collections::HashMap<String, crate::definitions::ValidationValue>,
        depth: u32,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        let left_value = Self::evaluate_at_depth(input.left, table, context, depth)?;
        let right_value = Self::evaluate_at_depth(input.right, table, context, depth)?;

        match input.operator {
            "=" | "==" => Ok(crate::definitions::ValidationValue::Boolean(
                left_value == right_value,
            )),
            "!=" | "<>" => Ok(crate::definitions::ValidationValue::Boolean(
                left_value != right_value,
            )),
            "AND" => match (left_value, right_value) {
                (
                    crate::definitions::ValidationValue::Boolean(l),
                    crate::definitions::ValidationValue::Boolean(r),
                ) => Ok(crate::definitions::ValidationValue::Boolean(l && r)),
                _ => Err(crate::definitions::AdvancedValidationError::RuleExecution(
                    "AND requires boolean operands".to_string(),
                )),
            },
            "OR" => match (left_value, right_value) {
                (
                    crate::definitions::ValidationValue::Boolean(l),
                    crate::definitions::ValidationValue::Boolean(r),
                ) => Ok(crate::definitions::ValidationValue::Boolean(l || r)),
                _ => Err(crate::definitions::AdvancedValidationError::RuleExecution(
                    "OR requires boolean operands".to_string(),
                )),
            },
            ">" | "<" | ">=" | "<=" => {
                Self::evaluate_comparison(left_value, input.operator, right_value)
            }
            _ => Err(crate::definitions::AdvancedValidationError::RuleExecution(
                format!("Unknown operator: {}", input.operator),
            )),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new validation values must fail compilation until unary operator semantics are defined"
        )
    )]
    pub(super) fn evaluate_unary_op<T: crate::tabularfacts::ValidationTable + ?Sized>(
        operator: &str,
        operand: &crate::definitions::ValidationExpression,
        table: &T,
        context: &std::collections::HashMap<String, crate::definitions::ValidationValue>,
        depth: u32,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        let operand_value = Self::evaluate_at_depth(operand, table, context, depth)?;

        match operator {
            "NOT" => match operand_value {
                crate::definitions::ValidationValue::Boolean(b) => {
                    Ok(crate::definitions::ValidationValue::Boolean(!b))
                }
                crate::definitions::ValidationValue::String(_)
                | crate::definitions::ValidationValue::Integer(_)
                | crate::definitions::ValidationValue::Float(_)
                | crate::definitions::ValidationValue::Null => {
                    Err(crate::definitions::AdvancedValidationError::RuleExecution(
                        "NOT requires boolean operand".to_string(),
                    ))
                }
            },
            "-" => match operand_value {
                crate::definitions::ValidationValue::Integer(i) => {
                    Ok(crate::definitions::ValidationValue::Integer(-i))
                }
                crate::definitions::ValidationValue::Float(f) => {
                    Ok(crate::definitions::ValidationValue::Float(-f))
                }
                crate::definitions::ValidationValue::String(_)
                | crate::definitions::ValidationValue::Boolean(_)
                | crate::definitions::ValidationValue::Null => {
                    Err(crate::definitions::AdvancedValidationError::RuleExecution(
                        "Negation requires numeric operand".to_string(),
                    ))
                }
            },
            _ => Err(crate::definitions::AdvancedValidationError::RuleExecution(
                format!("Unknown unary operator: {operator}"),
            )),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "comparison failures allocate owned validation diagnostics through non-const APIs"
        )
    )]
    fn evaluate_comparison(
        left: crate::definitions::ValidationValue,
        operator: &str,
        right: crate::definitions::ValidationValue,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        match (left, right) {
            (
                crate::definitions::ValidationValue::Integer(l),
                crate::definitions::ValidationValue::Integer(r),
            ) => {
                let is_satisfied = match operator {
                    ">" => l > r,
                    "<" => l < r,
                    ">=" => l >= r,
                    "<=" => l <= r,
                    _ => {
                        return Err(crate::definitions::AdvancedValidationError::RuleExecution(
                            "Invalid comparison".to_string(),
                        ));
                    }
                };
                Ok(crate::definitions::ValidationValue::Boolean(is_satisfied))
            }
            (
                crate::definitions::ValidationValue::Float(l),
                crate::definitions::ValidationValue::Float(r),
            ) => {
                let is_satisfied = match operator {
                    ">" => l > r,
                    "<" => l < r,
                    ">=" => l >= r,
                    "<=" => l <= r,
                    _ => {
                        return Err(crate::definitions::AdvancedValidationError::RuleExecution(
                            "Invalid comparison".to_string(),
                        ));
                    }
                };
                Ok(crate::definitions::ValidationValue::Boolean(is_satisfied))
            }
            _ => Err(crate::definitions::AdvancedValidationError::RuleExecution(
                "Comparison requires numeric operands".to_string(),
            )),
        }
    }
}
