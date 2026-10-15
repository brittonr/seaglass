impl ExpressionEvaluator {
    /// Evaluate a validation expression against a polars::prelude::DataFrame
    pub fn evaluate(
        expr: &super::validation_types::ValidationExpression,
        dataframe: &polars::prelude::DataFrame,
        context: &std::collections::HashMap<String, super::validation_types::ValidationValue>,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        Self::evaluate_at_depth(expr, dataframe, context, 0)
    }

    fn evaluate_at_depth(
        expr: &super::validation_types::ValidationExpression,
        dataframe: &polars::prelude::DataFrame,
        context: &std::collections::HashMap<String, super::validation_types::ValidationValue>,
        depth: u32,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        if depth > MAX_VALIDATION_EXPRESSION_DEPTH {
            return Err(
                super::validation_types::AdvancedValidationError::ExpressionDepthExceeded(
                    MAX_VALIDATION_EXPRESSION_DEPTH,
                ),
            );
        }

        let next_depth = Self::next_depth(depth)?;

        match expr {
            super::validation_types::ValidationExpression::Literal(value) => Ok(value.clone()),

            super::validation_types::ValidationExpression::Column(name) => {
                if let Ok(series) = dataframe.column(name) {
                    Ok(super::validation_types::ValidationValue::Boolean(
                        !series.is_empty(),
                    ))
                } else {
                    context.get(name).cloned().ok_or_else(|| {
                        super::validation_types::AdvancedValidationError::DataAccess(format!(
                            "Column {name} not found"
                        ))
                    })
                }
            }

            super::validation_types::ValidationExpression::Function { name, args } => {
                Self::evaluate_function(name, args, dataframe, next_depth)
            }

            super::validation_types::ValidationExpression::BinaryOp {
                left,
                operator,
                right,
            } => Self::evaluate_binary_op(
                BinaryInput {
                    left,
                    operator,
                    right,
                },
                dataframe,
                context,
                next_depth,
            ),

            super::validation_types::ValidationExpression::UnaryOp { operator, operand } => {
                Self::evaluate_unary_op(operator, operand, dataframe, context, next_depth)
            }

            super::validation_types::ValidationExpression::Conditional {
                condition,
                if_true,
                if_false,
            } => {
                let cond_result =
                    Self::evaluate_at_depth(condition, dataframe, context, next_depth)?;
                match cond_result {
                    super::validation_types::ValidationValue::Boolean(true) => {
                        Self::evaluate_at_depth(if_true, dataframe, context, next_depth)
                    }
                    super::validation_types::ValidationValue::Boolean(false) => {
                        Self::evaluate_at_depth(if_false, dataframe, context, next_depth)
                    }
                    super::validation_types::ValidationValue::String(_)
                    | super::validation_types::ValidationValue::Integer(_)
                    | super::validation_types::ValidationValue::Float(_)
                    | super::validation_types::ValidationValue::Null => Err(
                        super::validation_types::AdvancedValidationError::RuleExecution(
                            "Conditional expression must evaluate to boolean".to_string(),
                        ),
                    ),
                }
            }
        }
    }

    fn next_depth(depth: u32) -> Result<u32, super::validation_types::AdvancedValidationError> {
        depth.checked_add(1).ok_or(
            super::validation_types::AdvancedValidationError::ExpressionDepthExceeded(
                MAX_VALIDATION_EXPRESSION_DEPTH,
            ),
        )
    }

    /// Evaluate a function by name - dispatches to specialized handlers
    fn evaluate_function(
        name: &str,
        args: &[super::validation_types::ValidationExpression],
        dataframe: &polars::prelude::DataFrame,
        depth: u32,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        debug_assert!(depth <= MAX_VALIDATION_EXPRESSION_DEPTH.saturating_add(1_u32));

        match name.to_lowercase().as_str() {
            "count" => Ok(super::validation_types::ValidationValue::Integer(
                dataframe.height() as i64,
            )),
            "sum" => Self::evaluate_sum(args, dataframe),
            "avg" | "mean" => Self::evaluate_mean(args, dataframe),
            "max" => Self::evaluate_max(args, dataframe),
            "min" => Self::evaluate_min(args, dataframe),
            "is_not_null" => Self::evaluate_is_not_null(args, dataframe),
            "null_rate" => Self::evaluate_null_rate(args, dataframe),
            _ => Err(
                super::validation_types::AdvancedValidationError::RuleExecution(format!(
                    "Unknown function: {name}"
                )),
            ),
        }
    }
}
