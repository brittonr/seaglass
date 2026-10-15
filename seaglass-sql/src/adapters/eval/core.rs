impl ValidationEvaluator {
    pub fn evaluate(
        expr: &sqlparser::ast::Expr,
        row_data: &HashMap<String, AdapterValue>,
    ) -> Result<AdapterValue> {
        Self::evaluate_with_context(expr, row_data, None)
    }

    /// Evaluate an expression against row data with optional context for aggregates/windows
    ///
    /// # Arguments
    /// * `expr` - The expression to evaluate
    /// * `row_data` - Column values for the current row
    /// * `context` - Optional context containing pre-computed aggregate and window values
    ///
    /// # Example
    /// ```ignore
    /// let mut ctx = ValidationContext::new();
    /// ctx.set_aggregate("AVG(salary)", AdapterValue::Float(75000.0));
    /// ctx.set_current_row(0);
    ///
    /// let result = ValidationEvaluator::evaluate_with_context(
    ///     &expr,
    ///     &row_data,
    ///     Some(&ctx)
    /// )?;
    /// ```
    pub fn evaluate_with_context(
        expr: &sqlparser::ast::Expr,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
    ) -> Result<AdapterValue> {
        Self::evaluate_with_context_at_depth(expr, row_data, context, 0)
    }

    fn evaluate_with_context_at_depth(
        expr: &sqlparser::ast::Expr,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
        depth: u32,
    ) -> Result<AdapterValue> {
        let next_depth = Self::validate_eval_frame(depth, row_data, context)?;

        match expr {
            sqlparser::ast::Expr::Identifier(ident) => Self::evaluate_identifier(ident, row_data),
            sqlparser::ast::Expr::CompoundIdentifier(parts) => {
                Self::evaluate_compound_identifier(parts, row_data)
            }
            sqlparser::ast::Expr::Value(val) => crate::adapters::sqlparser_value_to_adapter(val),
            sqlparser::ast::Expr::UnaryOp { op, expr } => {
                let frame = EvalFrame {
                    row_data,
                    context,
                    depth: next_depth,
                };
                Self::evaluate_nested_unary(op, expr, &frame)
            }
            sqlparser::ast::Expr::BinaryOp { left, op, right } => {
                let frame = EvalFrame {
                    row_data,
                    context,
                    depth: next_depth,
                };
                Self::evaluate_nested_binary(left, op, right, &frame)
            }
            sqlparser::ast::Expr::Function(func) => {
                Self::evaluate_function(func, row_data, context, next_depth)
            }
            _ => Self::evaluate_complex_expr(expr, row_data, context, next_depth),
        }
    }

    fn evaluate_complex_expr(
        expr: &sqlparser::ast::Expr,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
        next_depth: u32,
    ) -> Result<AdapterValue> {
        let frame = EvalFrame {
            row_data,
            context,
            depth: next_depth,
        };
        match expr {
            sqlparser::ast::Expr::IsNull(inner) => {
                Self::evaluate_null_predicate(inner, row_data, context, next_depth, true)
            }
            sqlparser::ast::Expr::IsNotNull(inner) => {
                Self::evaluate_null_predicate(inner, row_data, context, next_depth, false)
            }
            sqlparser::ast::Expr::InList {
                expr,
                list,
                negated,
            } => Self::evaluate_in_list_expr(expr, list, *negated, &frame),
            sqlparser::ast::Expr::Between {
                expr,
                negated,
                low,
                high,
            } => Self::evaluate_between_expr(expr, low, high, *negated, &frame),
            sqlparser::ast::Expr::Case {
                operand,
                conditions,
                results,
                else_result,
            } => Self::evaluate_case_expr(
                operand.as_deref(),
                conditions,
                results,
                else_result.as_deref(),
                &frame,
            ),
            sqlparser::ast::Expr::Nested(inner) => {
                Self::evaluate_with_context_at_depth(inner, row_data, context, next_depth)
            }
            sqlparser::ast::Expr::Like {
                negated,
                expr,
                pattern,
                ..
            } => Self::evaluate_like_expr(expr, pattern, *negated, &frame),
            sqlparser::ast::Expr::SimilarTo {
                negated,
                expr,
                pattern,
                ..
            } => Self::evaluate_similar_to_expr(expr, pattern, *negated, &frame),
            _ => Err(ExpressionError::UnsupportedOperation(format!(
                "Expression type not supported in validation: {expr:?}"
            ))),
        }
    }


}
