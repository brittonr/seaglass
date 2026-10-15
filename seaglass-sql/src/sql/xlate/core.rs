#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "translation recursion is guarded by validate_translation_budget before lowering"
    )
)]
fn translate_inner(expr: &sqlparser::ast::Expr, now_utc: Option<&DateTimeUtc>) -> Result<Expr> {
    match expr {
        // Simple expressions
        sqlparser::ast::Expr::Identifier(_)
        | sqlparser::ast::Expr::CompoundIdentifier(_)
        | sqlparser::ast::Expr::Value(_)
        | sqlparser::ast::Expr::Nested(_) => translate_simple_expr(expr, now_utc),

        // Binary and unary operations
        sqlparser::ast::Expr::BinaryOp { left, op, right } => {
            translate_binary_op(left, op, right, now_utc)
        }
        sqlparser::ast::Expr::UnaryOp { op, expr } => translate_unary_op(op, expr, now_utc),

        // Comparison expressions
        sqlparser::ast::Expr::IsNull(_)
        | sqlparser::ast::Expr::IsNotNull(_)
        | sqlparser::ast::Expr::Between { .. }
        | sqlparser::ast::Expr::InList { .. }
        | sqlparser::ast::Expr::Like { .. }
        | sqlparser::ast::Expr::SimilarTo { .. } => translate_comparison_expr(expr, now_utc),

        // Parser-special scalar functions
        sqlparser::ast::Expr::Ceil { .. }
        | sqlparser::ast::Expr::Floor { .. }
        | sqlparser::ast::Expr::Substring { .. }
        | sqlparser::ast::Expr::Trim { .. } => translate_special_scalar_expr(expr, now_utc),

        // Complex expressions
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => translate_case(operand, conditions, results, else_result, now_utc),
        sqlparser::ast::Expr::Function(func) => translate_function(func, now_utc),
        sqlparser::ast::Expr::Cast {
            expr, data_type, ..
        } => translate_cast(expr, data_type, now_utc),
        sqlparser::ast::Expr::TypedString { data_type, value } => {
            translate_typed_string(data_type, value)
        }

        // Boolean test expressions
        sqlparser::ast::Expr::IsFalse(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(e.eq(lit(false)))
        }
        sqlparser::ast::Expr::IsTrue(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(e.eq(lit(true)))
        }

        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported expression type: {expr}"
        ))),
    }
}

/// Handle simple expression types
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "simple expression translation allocates Polars expressions through external APIs"
    )
)]
fn translate_simple_expr(
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    match expr {
        sqlparser::ast::Expr::Identifier(ident) => Ok(col(&ident.value)),

        sqlparser::ast::Expr::CompoundIdentifier(parts) => {
            // table.column — use full dotted name or just column
            let name = parts
                .iter()
                .map(|p| p.value.as_str())
                .collect::<Vec<_>>()
                .join(".");
            Ok(col(&name))
        }

        sqlparser::ast::Expr::Value(val) => translate_value(val),

        sqlparser::ast::Expr::Nested(inner) => translate_inner(inner, now_utc),

        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "not a simple expression: {expr}"
        ))),
    }
}

/// Handle comparison expression types
fn translate_comparison_expr(
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    match expr {
        sqlparser::ast::Expr::IsNull(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(e.is_null())
        }

        sqlparser::ast::Expr::IsNotNull(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(e.is_not_null())
        }

        sqlparser::ast::Expr::Between {
            expr,
            negated,
            low,
            high,
        } => {
            let e = translate_inner(expr, now_utc)?;
            let lo = translate_inner(low, now_utc)?;
            let hi = translate_inner(high, now_utc)?;
            let between = e.clone().gt_eq(lo).and(e.lt_eq(hi));
            if *negated {
                Ok(between.not())
            } else {
                Ok(between)
            }
        }

        sqlparser::ast::Expr::InList {
            expr,
            list,
            negated,
        } => translate_in_list(expr, list, *negated, now_utc),

        sqlparser::ast::Expr::Like {
            expr,
            negated,
            pattern,
            escape_char,
        } => translate_like(expr, pattern, *negated, *escape_char, now_utc),

        sqlparser::ast::Expr::SimilarTo {
            expr,
            negated,
            pattern,
            escape_char,
        } => translate_similar_to(expr, pattern, *negated, *escape_char, now_utc),

        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "not a comparison expression: {expr}"
        ))),
    }
}

fn translate_like(
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
    negated: bool,
    escape_char: Option<char>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let value_expr = translate_inner(expr, now_utc)?;
    let pattern_text = literal_string_pattern(pattern, "LIKE")?;
    let regex_pattern = like_pattern_to_regex(&pattern_text, escape_char)?;
    Regex::new(&regex_pattern)
        .map_err(|error| ExpressionError::SyntaxError(format!("Invalid LIKE pattern: {error}")))?;
    let like_expr = value_expr.str().contains(lit(regex_pattern), true);
    if negated {
        Ok(like_expr.not())
    } else {
        Ok(like_expr)
    }
}

fn translate_similar_to(
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
    negated: bool,
    escape_char: Option<char>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let value_expr = translate_inner(expr, now_utc)?;
    let pattern_text = literal_string_pattern(pattern, "SIMILAR TO")?;
    let regex_pattern = similar_to_pattern_to_regex(&pattern_text, escape_char)?;
    Regex::new(&regex_pattern).map_err(|error| {
        ExpressionError::SyntaxError(format!("Invalid SIMILAR TO pattern: {error}"))
    })?;
    let similar_expr = value_expr.str().contains(lit(regex_pattern), true);
    if negated {
        Ok(similar_expr.not())
    } else {
        Ok(similar_expr)
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "literal extraction clones owned strings and constructs typed errors"
    )
)]
fn literal_string_pattern(pattern: &sqlparser::ast::Expr, operator: &str) -> Result<String> {
    match pattern {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text))
        | sqlparser::ast::Expr::Value(sqlparser::ast::Value::DoubleQuotedString(text)) => {
            Ok(text.clone())
        }
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "{operator} requires a literal string pattern to preserve exact SQL semantics"
        ))),
    }
}

fn like_pattern_to_regex(pattern: &str, escape_char: Option<char>) -> Result<String> {
    debug_assert!(pattern.is_char_boundary(pattern.len()));

    let mut regex_pattern = String::from("^");
    debug_assert!(regex_pattern.starts_with('^'));
    let mut is_escaped = false;

    for ch in pattern.chars() {
        if let Some(escape) = escape_char {
            if is_escaped {
                regex_pattern.push_str(&regex::escape(&ch.to_string()));
                is_escaped = false;
                continue;
            }
            if ch == escape {
                is_escaped = true;
                continue;
            }
        }

        match ch {
            '%' => regex_pattern.push_str(".*"),
            '_' => regex_pattern.push('.'),
            _ => regex_pattern.push_str(&regex::escape(&ch.to_string())),
        }
    }

    if is_escaped {
        return Err(ExpressionError::UnsupportedOperation(
            "LIKE escape character cannot terminate the pattern".to_string(),
        ));
    }

    regex_pattern.push('$');
    Ok(regex_pattern)
}

fn similar_to_pattern_to_regex(pattern: &str, escape_char: Option<char>) -> Result<String> {
    debug_assert!(pattern.is_char_boundary(pattern.len()));

    let mut regex_pattern = String::from("^(?:");
    debug_assert!(regex_pattern.starts_with("^(?:"));
    let mut is_escaped = false;

    for ch in pattern.chars() {
        if let Some(escape) = escape_char {
            if is_escaped {
                regex_pattern.push_str(&regex::escape(&ch.to_string()));
                is_escaped = false;
                continue;
            }
            if ch == escape {
                is_escaped = true;
                continue;
            }
        }

        match ch {
            '%' => regex_pattern.push_str(".*"),
            '_' => regex_pattern.push('.'),
            _ => regex_pattern.push(ch),
        }
    }

    if is_escaped {
        return Err(ExpressionError::UnsupportedOperation(
            "SIMILAR TO escape character cannot terminate the pattern".to_string(),
        ));
    }

    regex_pattern.push_str(")$");
    Ok(regex_pattern)
}
