#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "value translation parses and allocates Polars expressions through external APIs"
    )
)]
fn translate_value(val: &sqlparser::ast::Value) -> Result<Expr> {
    match val {
        sqlparser::ast::Value::Number(n, _) => {
            if let Ok(i) = n.parse::<i64>() {
                Ok(lit(i))
            } else if let Ok(f) = n.parse::<f64>() {
                Ok(lit(f))
            } else {
                Err(ExpressionError::InvalidNumber(n.clone()))
            }
        }
        sqlparser::ast::Value::SingleQuotedString(s) => Ok(lit(s.clone())),
        sqlparser::ast::Value::DoubleQuotedString(s) => Ok(lit(s.clone())),
        sqlparser::ast::Value::Boolean(b) => Ok(lit(*b)),
        sqlparser::ast::Value::Null => Ok(lit(NULL)),
        _ => Err(ExpressionError::UnsupportedType(format!("{val}"))),
    }
}

fn translate_binary_op(
    left: &sqlparser::ast::Expr,
    op: &sqlparser::ast::BinaryOperator,
    right: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    debug_assert!(!left.to_string().is_empty());
    debug_assert!(!right.to_string().is_empty());

    let l = translate_inner(left, now_utc)?;
    let r = translate_inner(right, now_utc)?;

    match op {
        // Comparison
        sqlparser::ast::BinaryOperator::Eq => Ok(l.eq(r)),
        sqlparser::ast::BinaryOperator::NotEq => Ok(l.neq(r)),
        sqlparser::ast::BinaryOperator::Lt => Ok(l.lt(r)),
        sqlparser::ast::BinaryOperator::LtEq => Ok(l.lt_eq(r)),
        sqlparser::ast::BinaryOperator::Gt => Ok(l.gt(r)),
        sqlparser::ast::BinaryOperator::GtEq => Ok(l.gt_eq(r)),

        // Logical
        sqlparser::ast::BinaryOperator::And => Ok(l.and(r)),
        sqlparser::ast::BinaryOperator::Or => Ok(l.or(r)),

        // Arithmetic
        sqlparser::ast::BinaryOperator::Plus => Ok(l + r),
        sqlparser::ast::BinaryOperator::Minus => Ok(l - r),
        sqlparser::ast::BinaryOperator::Multiply => Ok(l * r),
        sqlparser::ast::BinaryOperator::Divide => Ok(l / r),
        sqlparser::ast::BinaryOperator::Modulo => Ok(l % r),

        // String concatenation
        sqlparser::ast::BinaryOperator::StringConcat => {
            Ok(polars_lazy::dsl::concat_str([l, r], "", false))
        }

        // Regex (PostgreSQL ~)
        sqlparser::ast::BinaryOperator::PGRegexMatch => Ok(l.str().contains(r, true)),
        sqlparser::ast::BinaryOperator::PGRegexNotMatch => Ok(l.str().contains(r, true).not()),

        _ => Err(ExpressionError::InvalidOperator(format!("{op}"))),
    }
}

fn translate_unary_op(
    op: &sqlparser::ast::UnaryOperator,
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let e = translate_inner(expr, now_utc)?;
    match op {
        sqlparser::ast::UnaryOperator::Not => Ok(e.not()),
        sqlparser::ast::UnaryOperator::Minus => Ok(-e),
        sqlparser::ast::UnaryOperator::Plus => Ok(e),
        _ => Err(ExpressionError::InvalidOperator(format!("{op}"))),
    }
}

fn translate_in_list(
    expr: &sqlparser::ast::Expr,
    list: &[sqlparser::ast::Expr],
    negated: bool,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let e = translate_inner(expr, now_utc)?;

    // Build OR chain: expr = v1 OR expr = v2 OR ...
    let mut in_expr = lit(false);
    for item in list {
        let val = translate_inner(item, now_utc)?;
        in_expr = in_expr.or(e.clone().eq(val));
    }

    if negated {
        Ok(in_expr.not())
    } else {
        Ok(in_expr)
    }
}

fn translate_case(
    operand: &Option<Box<sqlparser::ast::Expr>>,
    conditions: &[sqlparser::ast::Expr],
    results: &[sqlparser::ast::Expr],
    else_result: &Option<Box<sqlparser::ast::Expr>>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if conditions.is_empty() {
        return Err(ExpressionError::SyntaxError(
            "CASE must have at least one WHEN clause".to_string(),
        ));
    }
    if conditions.len() != results.len() {
        return Err(ExpressionError::SyntaxError(
            "CASE WHEN and THEN clauses must be paired".to_string(),
        ));
    }
    debug_assert!(!conditions.is_empty());
    debug_assert_eq!(conditions.len(), results.len());

    let else_expr = if let Some(e) = else_result {
        translate_inner(e, now_utc)?
    } else {
        lit(NULL)
    };

    // Build when-then chain in reverse order
    let mut result = else_expr;
    for (cond, res) in conditions.iter().zip(results.iter()).rev() {
        let condition = if let Some(case_expr) = operand {
            // Simple CASE: CASE x WHEN v1 THEN r1
            let case_val = translate_inner(case_expr, now_utc)?;
            let when_val = translate_inner(cond, now_utc)?;
            case_val.eq(when_val)
        } else {
            // Searched CASE: CASE WHEN cond THEN r1
            translate_inner(cond, now_utc)?
        };
        let then_expr = translate_inner(res, now_utc)?;
        result = when(condition).then(then_expr).otherwise(result);
    }

    Ok(result)
}

fn translate_special_scalar_expr(
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    match expr {
        sqlparser::ast::Expr::Ceil { expr, field } => {
            translate_ceil_floor_expr("CEIL", expr, field, now_utc)
        }
        sqlparser::ast::Expr::Floor { expr, field } => {
            translate_ceil_floor_expr("FLOOR", expr, field, now_utc)
        }
        sqlparser::ast::Expr::Substring {
            expr,
            substring_from,
            substring_for,
            ..
        } => translate_substring_expr(expr, substring_from, substring_for, now_utc),
        sqlparser::ast::Expr::Trim {
            expr,
            trim_where,
            trim_what,
            trim_characters,
        } => translate_trim_expr(expr, trim_where, trim_what, trim_characters, now_utc),
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported special scalar expression: {expr:?}"
        ))),
    }
}

fn translate_ceil_floor_expr(
    name: &str,
    expr: &sqlparser::ast::Expr,
    field: &sqlparser::ast::DateTimeField,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if !matches!(field, sqlparser::ast::DateTimeField::NoDateTime) {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: name,
            detail: "date/time and scale variants are not implemented in the Polars-backed expression translator yet",
        }));
    }
    let translated = translate_inner(expr, now_utc)?;
    translate_function_math(name, &[translated])
}

fn translate_substring_expr(
    expr: &sqlparser::ast::Expr,
    substring_from: &Option<Box<sqlparser::ast::Expr>>,
    substring_for: &Option<Box<sqlparser::ast::Expr>>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let input = translate_inner(expr, now_utc)?;
    let start_chars = match substring_from {
        Some(start) => translate_inner(start, now_utc)? - lit(1_i64),
        None => lit(0_i64),
    };
    let len_chars = match substring_for {
        Some(length) => translate_inner(length, now_utc)?,
        None => lit(NULL),
    };
    Ok(input.str().slice(start_chars, len_chars))
}

fn translate_trim_expr(
    expr: &sqlparser::ast::Expr,
    trim_where: &Option<sqlparser::ast::TrimWhereField>,
    trim_what: &Option<Box<sqlparser::ast::Expr>>,
    trim_characters: &Option<Vec<sqlparser::ast::Expr>>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if trim_what.is_some() || trim_characters.is_some() {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: "TRIM",
            detail: "custom trim characters are not implemented in the Polars-backed expression translator yet",
        }));
    }
    let input = translate_inner(expr, now_utc)?;
    match trim_where {
        None | Some(sqlparser::ast::TrimWhereField::Both) => Ok(input.str().strip_chars(lit(" "))),
        Some(sqlparser::ast::TrimWhereField::Leading) => {
            Ok(input.str().strip_chars_start(lit(" ")))
        }
        Some(sqlparser::ast::TrimWhereField::Trailing) => Ok(input.str().strip_chars_end(lit(" "))),
    }
}
