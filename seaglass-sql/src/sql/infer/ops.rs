fn check_arithmetic_operands(
    lt: &ExprType,
    rt: &ExprType,
    op: &sqlparser::ast::BinaryOperator,
    left: &sqlparser::ast::Expr,
    right: &sqlparser::ast::Expr,
) -> Result<ExprType, TypeError> {
    debug_assert!(matches!(
        op,
        sqlparser::ast::BinaryOperator::Plus
            | sqlparser::ast::BinaryOperator::Minus
            | sqlparser::ast::BinaryOperator::Multiply
            | sqlparser::ast::BinaryOperator::Divide
            | sqlparser::ast::BinaryOperator::Modulo
    ));
    debug_assert!(!expr_display_name(left).is_empty());
    debug_assert!(!expr_display_name(right).is_empty());

    // Unknown/Null are permissive
    if *lt == ExprType::Unknown || *rt == ExprType::Unknown {
        return Ok(ExprType::Unknown);
    }
    if *lt == ExprType::Null || *rt == ExprType::Null {
        return Ok(ExprType::Null);
    }

    if !lt.is_numeric() {
        return Err(TypeError {
            message: format!(
                "Operator {op} requires numeric operands, but left side '{}' is {lt}",
                expr_display_name(left)
            ),
            suggestion: suggest_cast(lt, "numeric"),
        });
    }
    if !rt.is_numeric() {
        return Err(TypeError {
            message: format!(
                "Operator {op} requires numeric operands, but right side '{}' is {rt}",
                expr_display_name(right)
            ),
            suggestion: suggest_cast(rt, "numeric"),
        });
    }

    // Numeric promotion
    Ok(promote_numeric(lt, rt))
}

fn check_logical_operands(
    lt: &ExprType,
    rt: &ExprType,
    op: &sqlparser::ast::BinaryOperator,
    left: &sqlparser::ast::Expr,
    right: &sqlparser::ast::Expr,
) -> Result<ExprType, TypeError> {
    debug_assert!(matches!(
        op,
        sqlparser::ast::BinaryOperator::And | sqlparser::ast::BinaryOperator::Or
    ));
    debug_assert!(!expr_display_name(left).is_empty());
    debug_assert!(!expr_display_name(right).is_empty());

    let is_left_unknown = *lt == ExprType::Unknown;
    let is_right_unknown = *rt == ExprType::Unknown;
    let is_left_null = *lt == ExprType::Null;
    let is_right_null = *rt == ExprType::Null;
    let is_left_permissive = is_left_unknown || is_left_null;
    let is_right_permissive = is_right_unknown || is_right_null;
    let has_permissive_operand = is_left_permissive || is_right_permissive;
    if has_permissive_operand {
        return Ok(ExprType::Boolean);
    }

    if *lt != ExprType::Boolean {
        return Err(TypeError {
            message: format!(
                "Operator {op} requires Boolean operands, but left side '{}' is {lt}",
                expr_display_name(left)
            ),
            suggestion: None,
        });
    }
    if *rt != ExprType::Boolean {
        return Err(TypeError {
            message: format!(
                "Operator {op} requires Boolean operands, but right side '{}' is {rt}",
                expr_display_name(right)
            ),
            suggestion: None,
        });
    }
    Ok(ExprType::Boolean)
}

fn check_concat_operands(
    lt: &ExprType,
    rt: &ExprType,
    left: &sqlparser::ast::Expr,
    right: &sqlparser::ast::Expr,
) -> Result<ExprType, TypeError> {
    debug_assert!(!expr_display_name(left).is_empty());
    debug_assert!(!expr_display_name(right).is_empty());

    let is_left_unknown = *lt == ExprType::Unknown;
    let is_right_unknown = *rt == ExprType::Unknown;
    let is_left_null = *lt == ExprType::Null;
    let is_right_null = *rt == ExprType::Null;
    let is_left_permissive = is_left_unknown || is_left_null;
    let is_right_permissive = is_right_unknown || is_right_null;
    let has_permissive_operand = is_left_permissive || is_right_permissive;
    if has_permissive_operand {
        return Ok(ExprType::String);
    }

    if *lt != ExprType::String {
        return Err(TypeError {
            message: format!(
                "String concatenation (||) requires String operands, but left side '{}' is {lt}",
                expr_display_name(left)
            ),
            suggestion: suggest_cast(lt, "String"),
        });
    }
    if *rt != ExprType::String {
        return Err(TypeError {
            message: format!(
                "String concatenation (||) requires String operands, but right side '{}' is {rt}",
                expr_display_name(right)
            ),
            suggestion: suggest_cast(rt, "String"),
        });
    }
    Ok(ExprType::String)
}

fn check_unary_op(
    op: &sqlparser::ast::UnaryOperator,
    inner: &sqlparser::ast::Expr,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    debug_assert!(depth <= MAX_DEPTH.saturating_add(1));
    debug_assert!(!expr_display_name(inner).is_empty());

    let t = check_with_depth(inner, schema, depth)?;

    match op {
        sqlparser::ast::UnaryOperator::Minus | sqlparser::ast::UnaryOperator::Plus => {
            if t == ExprType::Unknown || t == ExprType::Null {
                return Ok(t);
            }
            if !t.is_numeric() {
                return Err(TypeError {
                    message: format!(
                        "Unary {op} requires a numeric operand, but '{}' is {t}",
                        expr_display_name(inner)
                    ),
                    suggestion: None,
                });
            }
            Ok(t)
        }
        sqlparser::ast::UnaryOperator::Not => {
            if t == ExprType::Unknown || t == ExprType::Null {
                return Ok(ExprType::Boolean);
            }
            if t != ExprType::Boolean {
                return Err(TypeError {
                    message: format!(
                        "NOT requires a Boolean operand, but '{}' is {t}",
                        expr_display_name(inner)
                    ),
                    suggestion: None,
                });
            }
            Ok(ExprType::Boolean)
        }
        _ => Ok(ExprType::Unknown),
    }
}

fn check_between(
    expr: &sqlparser::ast::Expr,
    low: &sqlparser::ast::Expr,
    high: &sqlparser::ast::Expr,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    let et = check_with_depth(expr, schema, depth)?;
    let lt = check_with_depth(low, schema, depth)?;
    let ht = check_with_depth(high, schema, depth)?;

    if !et.is_compatible_with(&lt) || !et.is_compatible_with(&ht) {
        return Err(TypeError {
            message: format!("BETWEEN requires compatible types, but got {et}, {lt}, {ht}"),
            suggestion: None,
        });
    }
    Ok(ExprType::Boolean)
}

fn check_in_list(
    expr: &sqlparser::ast::Expr,
    list: &[sqlparser::ast::Expr],
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    let et = check_with_depth(expr, schema, depth)?;
    for item in list {
        let it = check_with_depth(item, schema, depth)?;
        if !et.is_compatible_with(&it) {
            return Err(TypeError {
                message: format!(
                    "IN list element type {it} is not compatible with expression type {et}"
                ),
                suggestion: None,
            });
        }
    }
    Ok(ExprType::Boolean)
}

fn check_like(
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    let et = check_with_depth(expr, schema, depth)?;
    let _pt = check_with_depth(pattern, schema, depth)?;

    if et != ExprType::Unknown && et != ExprType::Null && et != ExprType::String {
        return Err(TypeError {
            message: format!(
                "LIKE requires a String operand, but '{}' is {et}",
                expr_display_name(expr)
            ),
            suggestion: suggest_cast(&et, "String"),
        });
    }
    Ok(ExprType::Boolean)
}

fn check_case(
    operand: &Option<Box<sqlparser::ast::Expr>>,
    conditions: &[sqlparser::ast::Expr],
    results: &[sqlparser::ast::Expr],
    else_result: &Option<Box<sqlparser::ast::Expr>>,
    cf: &CheckFrame<'_>,
) -> Result<ExprType, TypeError> {
    debug_assert!(cf.depth <= MAX_DEPTH.saturating_add(1));
    debug_assert_eq!(conditions.len(), results.len());

    // Check operand if present (simple CASE)
    if let Some(op) = operand {
        check_with_depth(op, cf.schema, cf.depth)?;
    }

    // Check conditions
    for cond in conditions {
        let ct = check_with_depth(cond, cf.schema, cf.depth)?;
        let is_searched_case = operand.is_none();
        let has_known_condition_type = ct != ExprType::Unknown && ct != ExprType::Null;
        let is_non_boolean_condition = ct != ExprType::Boolean;
        let is_boolean_condition_required = is_searched_case && has_known_condition_type;
        if is_boolean_condition_required && is_non_boolean_condition {
            return Err(TypeError {
                message: format!("CASE WHEN condition must be Boolean, but got {ct}"),
                suggestion: None,
            });
        }
    }

    // Collect and unify result types
    let mut result_type = ExprType::Null;
    for res in results {
        let rt = check_with_depth(res, cf.schema, cf.depth)?;
        result_type = unify_types(&result_type, &rt)?;
    }
    if let Some(else_expr) = else_result {
        let et = check_with_depth(else_expr, cf.schema, cf.depth)?;
        result_type = unify_types(&result_type, &et)?;
    }

    Ok(result_type)
}
