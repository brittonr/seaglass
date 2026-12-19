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

    if !lt.is_numeric() && !matches!(lt, ExprType::Null | ExprType::Unknown) {
        return Err(TypeError {
            message: format!(
                "Operator {op} requires numeric operands, but left side '{}' is {lt}",
                expr_display_name(left)
            ),
            suggestion: suggest_cast(lt, "numeric"),
        });
    }
    if !rt.is_numeric() && !matches!(rt, ExprType::Null | ExprType::Unknown) {
        return Err(TypeError {
            message: format!(
                "Operator {op} requires numeric operands, but right side '{}' is {rt}",
                expr_display_name(right)
            ),
            suggestion: suggest_cast(rt, "numeric"),
        });
    }

    // Unknown/Null are permissive
    if *lt == ExprType::Unknown || *rt == ExprType::Unknown {
        return Ok(ExprType::Unknown);
    }
    if *lt == ExprType::Null || *rt == ExprType::Null {
        return Ok(ExprType::Null);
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

    if !matches!(lt, ExprType::Boolean | ExprType::Null | ExprType::Unknown) {
        return Err(TypeError {
            message: format!(
                "Operator {op} requires Boolean operands, but left side '{}' is {lt}",
                expr_display_name(left)
            ),
            suggestion: None,
        });
    }
    if !matches!(rt, ExprType::Boolean | ExprType::Null | ExprType::Unknown) {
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

fn check_null_safe_comparison(
    left: &sqlparser::ast::Expr,
    right: &sqlparser::ast::Expr,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    let lt = check_with_depth(left, schema, depth)?;
    let rt = check_with_depth(right, schema, depth)?;
    if !lt.is_compatible_with(&rt) {
        return Err(TypeError {
            message: format!("Null-safe comparison requires compatible operand types, but got {lt} and {rt}"),
            suggestion: None,
        });
    }
    Ok(ExprType::Boolean)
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

fn check_trim(
    expr: &sqlparser::ast::Expr,
    trim_what: &Option<Box<sqlparser::ast::Expr>>,
    trim_characters: &Option<Vec<sqlparser::ast::Expr>>,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    let input_type = check_with_depth(expr, schema, depth)?;
    check_string_arg("TRIM", std::slice::from_ref(&input_type), 0)?;
    if trim_characters.as_ref().is_some_and(|characters| characters.len() != 1) {
        return Err(TypeError {
            message: "TRIM accepts one custom character set".to_string(),
            suggestion: None,
        });
    }
    for characters in trim_what.iter().map(|expr| expr.as_ref()).chain(trim_characters.iter().flatten()) {
        let character_type = check_with_depth(characters, schema, depth)?;
        check_string_arg("TRIM", std::slice::from_ref(&character_type), 0)?;
    }
    Ok(ExprType::String)
}

fn check_substring(
    expr: &sqlparser::ast::Expr,
    start: &Option<Box<sqlparser::ast::Expr>>,
    length: &Option<Box<sqlparser::ast::Expr>>,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    let input_type = check_with_depth(expr, schema, depth)?;
    check_string_arg("SUBSTRING", std::slice::from_ref(&input_type), 0)?;
    if let Some(start) = start {
        let start_type = check_with_depth(start, schema, depth)?;
        check_substring_bound("SUBSTRING", &start_type, false)?;
    }
    if let Some(length) = length {
        let length_type = check_with_depth(length, schema, depth)?;
        check_substring_bound("SUBSTRING", &length_type, true)?;
    }
    Ok(ExprType::String)
}

fn check_like(
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    let et = check_with_depth(expr, schema, depth)?;
    let pt = check_with_depth(pattern, schema, depth)?;

    if et != ExprType::Unknown && et != ExprType::Null && et != ExprType::String {
        return Err(TypeError {
            message: format!(
                "LIKE requires a String operand, but '{}' is {et}",
                expr_display_name(expr)
            ),
            suggestion: suggest_cast(&et, "String"),
        });
    }
    if !matches!(pt, ExprType::String | ExprType::Null | ExprType::Unknown) {
        return Err(TypeError {
            message: format!(
                "Pattern matching requires a String pattern, but '{}' is {pt}",
                expr_display_name(pattern)
            ),
            suggestion: None,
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

    let operand_type = operand.as_ref()
        .map(|op| check_with_depth(op, cf.schema, cf.depth))
        .transpose()?;

    // Check conditions
    for cond in conditions {
        let ct = check_with_depth(cond, cf.schema, cf.depth)?;
        match &operand_type {
            Some(ot) if !ot.is_compatible_with(&ct) => {
                return Err(TypeError {
                    message: format!("CASE operand type {ot} is not compatible with WHEN type {ct}"),
                    suggestion: None,
                });
            }
            None if !matches!(ct, ExprType::Boolean | ExprType::Unknown | ExprType::Null) => {
                return Err(TypeError {
                    message: format!("CASE WHEN condition must be Boolean, but got {ct}"),
                    suggestion: None,
                });
            }
            _ => {}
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
