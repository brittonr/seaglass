impl ValidationEvaluator {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "frame validation constructs typed errors and inspects hash collections"
        )
    )]
    fn validate_eval_frame(
        depth: u32,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
    ) -> Result<u32> {
        if depth > MAX_VALIDATION_EXPRESSION_DEPTH {
            return Err(ExpressionError::RecursionDepthExceeded(
                MAX_VALIDATION_EXPRESSION_DEPTH,
            ));
        }
        debug_assert!(
            row_data.len() < 10000,
            "row_data should not exceed reasonable column count"
        );
        debug_assert!(
            context.is_none_or(|ctx| ctx.current_row_index < 1_000_000),
            "context row index should be within reasonable bounds"
        );
        Self::next_depth(depth)
    }

    fn evaluate_identifier(
        ident: &sqlparser::ast::Ident,
        row_data: &HashMap<String, AdapterValue>,
    ) -> Result<AdapterValue> {
        row_data
            .get(&ident.value)
            .cloned()
            .ok_or_else(|| ExpressionError::ColumnNotFound(ident.value.clone()))
    }

    fn evaluate_compound_identifier(
        parts: &[sqlparser::ast::Ident],
        row_data: &HashMap<String, AdapterValue>,
    ) -> Result<AdapterValue> {
        let Some(last) = parts.last() else {
            return Err(ExpressionError::SyntaxError(
                "Empty compound identifier".to_string(),
            ));
        };
        row_data
            .get(&last.value)
            .cloned()
            .ok_or_else(|| ExpressionError::ColumnNotFound(last.value.clone()))
    }

    fn evaluate_nested_unary(
        op: &sqlparser::ast::UnaryOperator,
        expr: &sqlparser::ast::Expr,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let operand_val =
            Self::evaluate_with_context_at_depth(expr, frame.row_data, frame.context, frame.depth)?;
        Self::evaluate_unary_op(op, operand_val)
    }

    fn evaluate_nested_binary(
        left: &sqlparser::ast::Expr,
        op: &sqlparser::ast::BinaryOperator,
        right: &sqlparser::ast::Expr,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let left_val =
            Self::evaluate_with_context_at_depth(left, frame.row_data, frame.context, frame.depth)?;
        let right_val = Self::evaluate_with_context_at_depth(
            right,
            frame.row_data,
            frame.context,
            frame.depth,
        )?;
        Self::evaluate_binary_op(left_val, op, right_val)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "predicate evaluation dispatches through the non-const expression evaluator"
        )
    )]
    fn evaluate_null_predicate(
        inner: &sqlparser::ast::Expr,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
        next_depth: u32,
        is_null: bool,
    ) -> Result<AdapterValue> {
        match Self::evaluate_with_context_at_depth(inner, row_data, context, next_depth) {
            Ok(AdapterValue::Null) => Ok(AdapterValue::Boolean(is_null)),
            Ok(_) => Ok(AdapterValue::Boolean(!is_null)),
            Err(error) => Err(error),
        }
    }

    fn evaluate_in_list_expr(
        expr: &sqlparser::ast::Expr,
        list: &[sqlparser::ast::Expr],
        negated: bool,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let expr_val =
            Self::evaluate_with_context_at_depth(expr, frame.row_data, frame.context, frame.depth)?;
        let mut is_found = false;
        for value_expr in list {
            let value = Self::evaluate_with_context_at_depth(
                value_expr,
                frame.row_data,
                frame.context,
                frame.depth,
            )?;
            if Self::values_equal(&expr_val, &value) {
                is_found = true;
                break;
            }
        }
        Ok(AdapterValue::Boolean(is_found != negated))
    }

    fn evaluate_between_expr(
        expr: &sqlparser::ast::Expr,
        low: &sqlparser::ast::Expr,
        high: &sqlparser::ast::Expr,
        negated: bool,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let expr_val =
            Self::evaluate_with_context_at_depth(expr, frame.row_data, frame.context, frame.depth)?;
        let low_val =
            Self::evaluate_with_context_at_depth(low, frame.row_data, frame.context, frame.depth)?;
        let high_val =
            Self::evaluate_with_context_at_depth(high, frame.row_data, frame.context, frame.depth)?;
        let is_in_range =
            Self::value_gte(&expr_val, &low_val)? && Self::value_lte(&expr_val, &high_val)?;
        Ok(AdapterValue::Boolean(is_in_range != negated))
    }

    fn evaluate_case_expr(
        operand: Option<&sqlparser::ast::Expr>,
        conditions: &[sqlparser::ast::Expr],
        results: &[sqlparser::ast::Expr],
        else_result: Option<&sqlparser::ast::Expr>,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let test_val = operand
            .map(|expr| {
                Self::evaluate_with_context_at_depth(
                    expr,
                    frame.row_data,
                    frame.context,
                    frame.depth,
                )
            })
            .transpose()?;
        for (condition, result) in conditions.iter().zip(results.iter()) {
            let is_condition_met =
                Self::evaluate_case_condition(test_val.as_ref(), condition, frame)?;
            if is_condition_met {
                return Self::evaluate_with_context_at_depth(
                    result,
                    frame.row_data,
                    frame.context,
                    frame.depth,
                );
            }
        }
        match else_result {
            Some(expr) => Self::evaluate_with_context_at_depth(
                expr,
                frame.row_data,
                frame.context,
                frame.depth,
            ),
            None => Ok(AdapterValue::Null),
        }
    }

    fn evaluate_case_condition(
        test_val: Option<&AdapterValue>,
        condition: &sqlparser::ast::Expr,
        frame: &EvalFrame<'_>,
    ) -> Result<bool> {
        if let Some(tv) = test_val {
            let clause_val = Self::evaluate_with_context_at_depth(
                condition,
                frame.row_data,
                frame.context,
                frame.depth,
            )?;
            return Ok(Self::values_equal(tv, &clause_val));
        }
        match Self::evaluate_with_context_at_depth(
            condition,
            frame.row_data,
            frame.context,
            frame.depth,
        )? {
            AdapterValue::Boolean(value) => Ok(value),
            _ => Ok(false),
        }
    }

    fn evaluate_like_expr(
        expr: &sqlparser::ast::Expr,
        pattern: &sqlparser::ast::Expr,
        negated: bool,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let expr_val =
            Self::evaluate_with_context_at_depth(expr, frame.row_data, frame.context, frame.depth)?;
        let pattern_val = Self::evaluate_with_context_at_depth(
            pattern,
            frame.row_data,
            frame.context,
            frame.depth,
        )?;
        match (expr_val, pattern_val) {
            (AdapterValue::String(text), AdapterValue::String(pattern_text)) => {
                let regex_pattern = validation_like_pattern_to_regex(&pattern_text);
                let is_match = cache::cached_regex(&regex_pattern)?.is_match(&text);
                Ok(AdapterValue::Boolean(is_match != negated))
            }
            _ => Err(ExpressionError::TypeMismatch(
                "LIKE requires string operands".to_string(),
            )),
        }
    }

    fn evaluate_similar_to_expr(
        expr: &sqlparser::ast::Expr,
        pattern: &sqlparser::ast::Expr,
        negated: bool,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let expr_val =
            Self::evaluate_with_context_at_depth(expr, frame.row_data, frame.context, frame.depth)?;
        let pattern_val = Self::evaluate_with_context_at_depth(
            pattern,
            frame.row_data,
            frame.context,
            frame.depth,
        )?;
        match (expr_val, pattern_val) {
            (AdapterValue::String(text), AdapterValue::String(pattern_text)) => {
                let is_match = cache::cached_regex(&pattern_text)?.is_match(&text);
                Ok(AdapterValue::Boolean(is_match != negated))
            }
            _ => Err(ExpressionError::TypeMismatch(
                "SIMILAR TO requires string operands".to_string(),
            )),
        }
    }
}
