trait ValidationFunctionEvaluation {
    fn evaluate_function(
        func: &sqlparser::ast::Function,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
        depth: u32,
    ) -> Result<AdapterValue>;
}

impl ValidationFunctionEvaluation for ValidationEvaluator {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new domain value variants must fail compilation until each validation function classifies them"
        )
    )]
    fn evaluate_function(
        func: &sqlparser::ast::Function,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
        depth: u32,
    ) -> Result<AdapterValue> {
        debug_assert!(!func.name.0.is_empty(), "function name should not be empty");
        debug_assert!(
            func.args.len() <= 50,
            "function should not have excessive arguments"
        );

        let func_name = func.name.to_string().to_uppercase();

        if Self::is_aggregate_function(&func_name) && func.over.is_none() {
            let key = ValidationContext::aggregate_key(func);
            match context {
                Some(ctx) => ctx.get_aggregate(&key).cloned().ok_or_else(|| {
                    ExpressionError::FeatureNotSupported(format!(
                        "Aggregate '{key}' not found in validation context. \
                         Pre-compute aggregates using ValidationContext::set_aggregate()"
                    ))
                }),
                None => Err(ExpressionError::FeatureNotSupported(format!(
                    "Aggregate expressions require a ValidationContext. \
                     Use evaluate_with_context() with pre-computed aggregate for '{key}'"
                ))),
            }
        } else if func.over.is_some() {
            let key = ValidationContext::window_key(func);
            match context {
                Some(ctx) => {
                    let row_index = ctx.current_row();
                    ctx.get_window_value(&key, row_index).cloned().ok_or_else(|| {
                        ExpressionError::FeatureNotSupported(format!(
                            "Window function '{key}' value not found for row {row_index} in context. \
                             Pre-compute window values using ValidationContext::set_window_value()"
                        ))
                    })
                }
                None => Err(ExpressionError::FeatureNotSupported(format!(
                    "Window functions require a ValidationContext. \
                     Use evaluate_with_context() with pre-computed window values for '{key}'"
                ))),
            }
        } else {
            match func_name.as_str() {
                "LENGTH" | "LEN" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let arg_expr = match &func.args[0] {
                        sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(expr),
                        ) => expr,
                        _ => {
                            return Err(ExpressionError::SyntaxError(
                                "LENGTH requires a simple expression argument".to_string(),
                            ));
                        }
                    };
                    let arg =
                        Self::evaluate_with_context_at_depth(arg_expr, row_data, context, depth)?;
                    match arg {
                        AdapterValue::String(s) => Ok(AdapterValue::Integer(s.len() as i64)),
                        AdapterValue::List(l) => Ok(AdapterValue::Integer(l.len() as i64)),
                        AdapterValue::Null
                        | AdapterValue::Boolean(_)
                        | AdapterValue::Integer(_)
                        | AdapterValue::Float(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_) => Err(ExpressionError::TypeMismatch(
                            "LENGTH requires string or list argument".to_string(),
                        )),
                    }
                }

                "UPPER" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let arg_expr = match &func.args[0] {
                        sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(expr),
                        ) => expr,
                        _ => {
                            return Err(ExpressionError::SyntaxError(
                                "UPPER requires a simple expression argument".to_string(),
                            ));
                        }
                    };
                    let arg =
                        Self::evaluate_with_context_at_depth(arg_expr, row_data, context, depth)?;
                    match arg {
                        AdapterValue::String(s) => Ok(AdapterValue::String(s.to_uppercase())),
                        AdapterValue::Null
                        | AdapterValue::Boolean(_)
                        | AdapterValue::Integer(_)
                        | AdapterValue::Float(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                            "UPPER requires string argument".to_string(),
                        )),
                    }
                }

                "LOWER" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let arg_expr = match &func.args[0] {
                        sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(expr),
                        ) => expr,
                        _ => {
                            return Err(ExpressionError::SyntaxError(
                                "LOWER requires a simple expression argument".to_string(),
                            ));
                        }
                    };
                    let arg =
                        Self::evaluate_with_context_at_depth(arg_expr, row_data, context, depth)?;
                    match arg {
                        AdapterValue::String(s) => Ok(AdapterValue::String(s.to_lowercase())),
                        AdapterValue::Null
                        | AdapterValue::Boolean(_)
                        | AdapterValue::Integer(_)
                        | AdapterValue::Float(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                            "LOWER requires string argument".to_string(),
                        )),
                    }
                }

                "IS_NUMERIC" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let arg_expr = match &func.args[0] {
                        sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(expr),
                        ) => expr,
                        _ => {
                            return Err(ExpressionError::SyntaxError(
                                "IS_NUMERIC requires a simple expression argument".to_string(),
                            ));
                        }
                    };
                    let arg =
                        Self::evaluate_with_context_at_depth(arg_expr, row_data, context, depth)?;
                    let is_numeric = match arg {
                        AdapterValue::Integer(_) | AdapterValue::Float(_) => true,
                        AdapterValue::String(s) => s.parse::<f64>().is_ok(),
                        AdapterValue::Null
                        | AdapterValue::Boolean(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::List(_) => false,
                    };
                    Ok(AdapterValue::Boolean(is_numeric))
                }

                _ => Err(ExpressionError::UnsupportedOperation(format!(
                    "Function {func_name} not supported in validation"
                ))),
            }
        }
    }
}
