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
        if matches!(op, sqlparser::ast::UnaryOperator::Minus) {
            if let Some(value) = MAX_VALIDATION_EXPRESSION_DEPTH.checked_sub(frame.depth)
                .and_then(|remaining| crate::adapters::negated_integer_literal(expr, remaining))
            {
                return Ok(AdapterValue::Integer(value));
            }
        }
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
        let (left_val, right_val) = if matches!(
            op,
            sqlparser::ast::BinaryOperator::Eq
                | sqlparser::ast::BinaryOperator::NotEq
                | sqlparser::ast::BinaryOperator::Lt
                | sqlparser::ast::BinaryOperator::LtEq
                | sqlparser::ast::BinaryOperator::Gt
                | sqlparser::ast::BinaryOperator::GtEq
        ) {
            let right_val = numeric_text_literal(right, right_val, &left_val)?;
            let left_val = numeric_text_literal(left, left_val, &right_val)?;
            (left_val, right_val)
        } else {
            (left_val, right_val)
        };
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

    fn evaluate_truth_predicate(
        inner: &sqlparser::ast::Expr,
        expected: bool,
        negated: bool,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let value = Self::evaluate_with_context_at_depth(
            inner, frame.row_data, frame.context, frame.depth,
        )?;
        // Native truth tests use numeric equality to 0/1 and text equality to
        // the exact strings "false"/"true", not general truthiness.
        let matched = match value {
            AdapterValue::Null => false,
            AdapterValue::Boolean(value) => value == expected,
            AdapterValue::Integer(value) => value == if expected { 1 } else { 0 },
            AdapterValue::Unsigned(value) => value == if expected { 1 } else { 0 },
            AdapterValue::Unsigned128(value) => value == if expected { 1 } else { 0 },
            AdapterValue::Float(value) => value == if expected { 1.0 } else { 0.0 },
            AdapterValue::String(value) => value == if expected { "true" } else { "false" },
            _ => return Err(ExpressionError::TypeMismatch(
                "IS TRUE/IS FALSE require Boolean, numeric or string operands".to_string(),
            )),
        };
        Ok(AdapterValue::Boolean(matched != negated))
    }

    fn evaluate_distinct_predicate(
        left: &sqlparser::ast::Expr,
        right: &sqlparser::ast::Expr,
        negated: bool,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let left = Self::evaluate_with_context_at_depth(
            left, frame.row_data, frame.context, frame.depth,
        )?;
        let right = Self::evaluate_with_context_at_depth(
            right, frame.row_data, frame.context, frame.depth,
        )?;
        let equal = match (&left, &right) {
            (AdapterValue::Null, AdapterValue::Null) => true,
            (AdapterValue::Null, _) | (_, AdapterValue::Null) => false,
            _ => Self::values_equal(&left, &right)?,
        };
        Ok(AdapterValue::Boolean(if negated { equal } else { !equal }))
    }

    fn evaluate_in_list_expr(
        expr: &sqlparser::ast::Expr,
        list: &[sqlparser::ast::Expr],
        negated: bool,
        frame: &EvalFrame<'_>,
    ) -> Result<AdapterValue> {
        let expr_val =
            Self::evaluate_with_context_at_depth(expr, frame.row_data, frame.context, frame.depth)?;
        let expr_is_null = matches!(expr_val, AdapterValue::Null);
        let mut saw_null = false;
        let mut found_match = false;
        // Visit every list operand so matches and NULL inputs cannot hide errors.
        for value_expr in list {
            let value = Self::evaluate_with_context_at_depth(
                value_expr,
                frame.row_data,
                frame.context,
                frame.depth,
            )?;
            if expr_is_null || matches!(value, AdapterValue::Null) {
                saw_null = true;
                continue;
            }
            let value = numeric_text_literal(value_expr, value, &expr_val)?;
            if Self::values_equal(&expr_val, &value)? {
                found_match = true;
            }
        }
        if found_match {
            Ok(AdapterValue::Boolean(!negated))
        } else if saw_null {
            Ok(AdapterValue::Null)
        } else {
            Ok(AdapterValue::Boolean(negated))
        }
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
        if matches!(expr_val, AdapterValue::Null) {
            return Ok(AdapterValue::Null);
        }
        let lower = if matches!(low_val, AdapterValue::Null) {
            AdapterValue::Null
        } else {
            AdapterValue::Boolean(Self::value_gte(&expr_val, &low_val)?)
        };
        let upper = if matches!(high_val, AdapterValue::Null) {
            AdapterValue::Null
        } else {
            AdapterValue::Boolean(Self::value_lte(&expr_val, &high_val)?)
        };
        let result = Self::evaluate_binary_op(lower, &sqlparser::ast::BinaryOperator::And, upper)?;
        if negated {
            Self::evaluate_unary_op(&sqlparser::ast::UnaryOperator::Not, result)
        } else {
            Ok(result)
        }
    }

fn is_constant_condition(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Value(
            sqlparser::ast::Value::Boolean(_)
            | sqlparser::ast::Value::Null
            | sqlparser::ast::Value::Number(_, _),
        ) => true,
        sqlparser::ast::Expr::Nested(inner) => Self::is_constant_condition(inner),
        sqlparser::ast::Expr::BinaryOp { left, right, .. } => {
            Self::is_constant_condition(left) && Self::is_constant_condition(right)
        }
        _ => false,
    }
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
        let mut branch_values = Vec::with_capacity(results.len().saturating_add(1));
        let mut selected: Option<AdapterValue> = None;
        for (condition, result) in conditions.iter().zip(results.iter()) {
            let value = Self::evaluate_with_context_at_depth(
                result,
                frame.row_data,
                frame.context,
                frame.depth,
            )?;
            let is_condition_met =
                Self::evaluate_case_condition(test_val.as_ref(), condition, frame)?;
            if is_condition_met && selected.is_none() {
                selected = Some(value.clone());
            }
            branch_values.push(value);
        }
        let else_value = match else_result {
            Some(expr) => Self::evaluate_with_context_at_depth(
                expr,
                frame.row_data,
                frame.context,
                frame.depth,
            )?,
            None => AdapterValue::Null,
        };
        if selected.is_none() {
            selected = Some(else_value.clone());
        }
        branch_values.push(else_value);
        let literal_conditions = operand.is_none_or(Self::is_constant_condition)
            && conditions.iter().all(Self::is_constant_condition);
        let selected = selected.unwrap_or(AdapterValue::Null);
        // Polars constant-folds a literal condition before applying the dynamic
        // common supertype, so a selected DATE/TIME beside a numeric branch stays
        // that temporal value. TIME mixed with DATE/TIMESTAMP still has no supertype.
        let has_time = branch_values
            .iter()
            .any(|value| matches!(value, AdapterValue::Time(_)));
        let has_date_like = branch_values
            .iter()
            .any(|value| matches!(value, AdapterValue::Date(_) | AdapterValue::DateTime(_)));
        // Native typing can eliminate an unsigned literal before choosing a supertype;
        // typed unsigned expressions such as HASH still require common-type promotion.
        if literal_conditions
            && matches!(
                selected,
                AdapterValue::Date(_) | AdapterValue::DateTime(_) | AdapterValue::Time(_)
            )
            && !(has_time && has_date_like)
            && branch_values.iter().enumerate().all(|(index, value)| {
                matches!(
                    value,
                    AdapterValue::Null
                        | AdapterValue::Integer(_)
                        | AdapterValue::Float(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_)
                ) || (matches!(value, AdapterValue::Unsigned(_))
                    && results.get(index).or(else_result).is_some_and(|mut expr| {
                        while let sqlparser::ast::Expr::Nested(inner) = expr {
                            expr = inner;
                        }
                        matches!(expr, sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(_, _)))
                    }))
            })
        {
            return Ok(selected);
        }
        let scope = if literal_conditions { PromotionScope::SelectedValue } else { PromotionScope::AllValues };
        promote_value_to_common_type(&branch_values, selected, scope)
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
            if matches!(tv, AdapterValue::Null) || matches!(clause_val, AdapterValue::Null) {
                return Ok(false);
            }
            return Self::values_equal(tv, &clause_val);
        }
        match Self::evaluate_with_context_at_depth(
            condition,
            frame.row_data,
            frame.context,
            frame.depth,
        )? {
            AdapterValue::Boolean(value) => Ok(value),
            AdapterValue::Null => Ok(false),
            AdapterValue::Integer(value) => Ok(value != 0),
            AdapterValue::Unsigned(value) => Ok(value != 0),
            AdapterValue::Unsigned128(value) => Ok(value != 0),
            AdapterValue::Float(value) => Ok(value != 0.0),
            _ => Err(ExpressionError::TypeMismatch(
                "CASE WHEN requires a Boolean or numeric condition".to_string(),
            )),
        }
    }

    fn evaluate_like_expr(
        expr: &sqlparser::ast::Expr,
        pattern: &sqlparser::ast::Expr,
        negated: bool,
        escape_char: Option<char>,
        case_insensitive: bool,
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
            (AdapterValue::String(_), AdapterValue::Null)
            | (AdapterValue::Null, AdapterValue::String(_) | AdapterValue::Null) => Ok(AdapterValue::Null),
            (AdapterValue::String(text), AdapterValue::String(pattern_text)) => {
                let regex_pattern = crate::engine::polars_translator::like_pattern_to_regex(
                    &pattern_text,
                    escape_char,
                    case_insensitive,
                )?;
                let is_match = cache::cached_regex(&regex_pattern)?.is_match(&text);
                Ok(AdapterValue::Boolean(is_match != negated))
            }
            _ => {
                let operator = if case_insensitive { "ILIKE" } else { "LIKE" };
                Err(ExpressionError::TypeMismatch(format!("{operator} requires string operands")))
            }
        }
    }

    fn evaluate_similar_to_expr(
        expr: &sqlparser::ast::Expr,
        pattern: &sqlparser::ast::Expr,
        negated: bool,
        escape_char: Option<char>,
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
            (AdapterValue::String(_), AdapterValue::Null)
            | (AdapterValue::Null, AdapterValue::String(_) | AdapterValue::Null) => Ok(AdapterValue::Null),
            (AdapterValue::String(text), AdapterValue::String(pattern_text)) => {
                // The Polars path anchors the pattern and treats `%` and `_` as
                // wildcards; both engines must give the same verdict.
                let regex_pattern = crate::engine::polars_translator::similar_to_pattern_to_regex(
                    &pattern_text,
                    escape_char,
                )?;
                let is_match = cache::cached_regex(&regex_pattern)?.is_match(&text);
                Ok(AdapterValue::Boolean(is_match != negated))
            }
            _ => Err(ExpressionError::TypeMismatch(
                "SIMILAR TO requires string operands".to_string(),
            )),
        }
    }
}

/// A string literal compared with a number reads as that number, as in the SQL
/// translator (`n = '10'`): an integer for an integer, a float for a float, with
/// surrounding spaces trimmed. Only a literal is converted; a text column compared
/// with a number stays a type mismatch, as it is in native SQL.
fn numeric_text_literal(
    expr: &sqlparser::ast::Expr,
    value: AdapterValue,
    other: &AdapterValue,
) -> Result<AdapterValue> {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) = expr else {
        return Ok(value);
    };
    let invalid = |kind: &str| {
        ExpressionError::TypeMismatch(format!("'{text}' is not a valid number to compare with a {kind} value"))
    };
    match other {
        AdapterValue::Integer(_) => text.trim().parse::<i64>().map(AdapterValue::Integer).map_err(|_| invalid("i64")),
        AdapterValue::Float(_) => text.trim().parse::<f64>().map(AdapterValue::Float).map_err(|_| invalid("f64")),
        _ => Ok(value),
    }
}
