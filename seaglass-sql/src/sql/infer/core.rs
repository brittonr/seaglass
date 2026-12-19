#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "AST tree walk bounded by MAX_TYPE_CHECK_DEPTH"
    )
)]
fn check_with_depth(
    expr: &sqlparser::ast::Expr,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    if depth > MAX_DEPTH {
        return Err(TypeError {
            message: format!("Expression exceeds maximum nesting depth of {MAX_DEPTH}"),
            suggestion: None,
        });
    }
    debug_assert!(MAX_DEPTH > 0);
    debug_assert!(depth <= MAX_DEPTH);

    let d = depth.saturating_add(1);

    match expr {
        // Simple expressions
        sqlparser::ast::Expr::Identifier(ident) => check_identifier(ident, schema),
        sqlparser::ast::Expr::CompoundIdentifier(parts) => check_compound_identifier(parts, schema),
        sqlparser::ast::Expr::Value(val) => check_value(val),
        sqlparser::ast::Expr::TypedString { data_type, .. } => Ok(sql_dtype_to_expr_type(data_type)),
        sqlparser::ast::Expr::Nested(inner) => check_with_depth(inner, schema, d),

        // Operators
        sqlparser::ast::Expr::BinaryOp { left, op, right } => {
            check_binary_op(left, op, right, schema, d)
        }
        sqlparser::ast::Expr::UnaryOp { op, expr: inner } => check_unary_op(op, inner, schema, d),

        // Comparisons and special forms
        sqlparser::ast::Expr::IsNull(inner) | sqlparser::ast::Expr::IsNotNull(inner) => {
            check_with_depth(inner, schema, d)?;
            Ok(ExprType::Boolean)
        }
        sqlparser::ast::Expr::IsTrue(inner)
        | sqlparser::ast::Expr::IsNotTrue(inner)
        | sqlparser::ast::Expr::IsFalse(inner)
        | sqlparser::ast::Expr::IsNotFalse(inner)
        | sqlparser::ast::Expr::IsUnknown(inner)
        | sqlparser::ast::Expr::IsNotUnknown(inner) => {
            check_with_depth(inner, schema, d)?;
            Ok(ExprType::Boolean)
        }
        sqlparser::ast::Expr::IsDistinctFrom(left, right)
        | sqlparser::ast::Expr::IsNotDistinctFrom(left, right) => {
            check_null_safe_comparison(left, right, schema, d)
        }
        sqlparser::ast::Expr::Between {
            expr: e, low, high, ..
        } => check_between(e, low, high, schema, d),
        sqlparser::ast::Expr::InList { expr: e, list, negated } => {
            match super::expression::row_in_list_comparisons(e, list, *negated) {
                Some(Ok(rewritten)) => check_with_depth(&rewritten, schema, d),
                Some(Err(message)) => Err(TypeError { message, suggestion: None }),
                None => check_in_list(e, list, schema, d),
            }
        }
        sqlparser::ast::Expr::Like { .. } | sqlparser::ast::Expr::ILike { .. }
            if super::expression::quantified_like(expr).is_some() =>
        {
            match super::expression::quantified_like(expr) {
                Some(rewritten) => check_with_depth(&rewritten, schema, d),
                None => Ok(ExprType::Boolean),
            }
        }
        sqlparser::ast::Expr::Like {
            expr: e, pattern, ..
        }
        | sqlparser::ast::Expr::ILike {
            expr: e, pattern, ..
        }
        | sqlparser::ast::Expr::SimilarTo {
            expr: e, pattern, ..
        } => check_like(e, pattern, schema, d),
        sqlparser::ast::Expr::Trim { expr, trim_what, trim_characters, .. } => {
            check_trim(expr, trim_what, trim_characters, schema, d)
        }
        sqlparser::ast::Expr::Substring { expr, substring_from, substring_for, .. } => {
            check_substring(expr, substring_from, substring_for, schema, d)
        }
        sqlparser::ast::Expr::Position { expr, r#in } => {
            // Native search coerces needles to text, but requires a string haystack.
            check_with_depth(expr, schema, d)?;
            let haystack_type = check_with_depth(r#in, schema, d)?;
            check_string_arg("POSITION", std::slice::from_ref(&haystack_type), 0)?;
            Ok(ExprType::Integer)
        }
        sqlparser::ast::Expr::Overlay { expr, overlay_what, overlay_from, overlay_for } => {
            let input_type = check_with_depth(expr, schema, d)?;
            check_string_arg("OVERLAY", std::slice::from_ref(&input_type), 0)?;
            let replacement_type = check_with_depth(overlay_what, schema, d)?;
            // Only omitted lengths need the replacement's character count.
            if overlay_for.is_none() {
                check_string_arg("OVERLAY", std::slice::from_ref(&replacement_type), 0)?;
            }
            for bound in std::iter::once(overlay_from.as_ref()).chain(overlay_for.iter().map(|length| length.as_ref())) {
                check_with_depth(bound, schema, d)?;
            }
            Ok(ExprType::String)
        }
        sqlparser::ast::Expr::Floor { expr, field } | sqlparser::ast::Expr::Ceil { expr, field } => {
            if !matches!(field, sqlparser::ast::DateTimeField::NoDateTime) {
                return Err(TypeError {
                    message: "FLOOR/CEIL date/time and scale variants are not supported".to_string(),
                    suggestion: None,
                });
            }
            let input_type = check_with_depth(expr, schema, d)?;
            Ok(first_numeric_type(std::slice::from_ref(&input_type)))
        }

        // Complex expressions
        sqlparser::ast::Expr::Array(array) => {
            for element in &array.elem {
                check_with_depth(element, schema, d)?;
            }
            // Validate children without imposing an element-type/coercion policy.
            Ok(ExprType::Unknown)
        }
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            let cf = CheckFrame { schema, depth: d };
            check_case(operand, conditions, results, else_result, &cf)
        }
        sqlparser::ast::Expr::Function(func) => check_function(func, schema, d),
        sqlparser::ast::Expr::Cast { expr, data_type, format }
        | sqlparser::ast::Expr::TryCast { expr, data_type, format } => {
            if format.is_some() {
                return Err(TypeError {
                    message: "CAST/TRY_CAST FORMAT clauses are not supported".to_string(),
                    suggestion: None,
                });
            }
            check_with_depth(expr, schema, d)?;
            Ok(sql_dtype_to_expr_type(data_type))
        }

        // Fallback: don't block on unrecognized nodes
        _ => Ok(ExprType::Unknown),
    }
}

fn check_identifier(ident: &sqlparser::ast::Ident, schema: &Schema) -> Result<ExprType, TypeError> {
    Ok(schema
        .get(&ident.value)
        .cloned()
        .unwrap_or(ExprType::Unknown))
}

fn check_compound_identifier(
    parts: &[sqlparser::ast::Ident],
    schema: &Schema,
) -> Result<ExprType, TypeError> {
    let name = parts
        .iter()
        .map(|p| p.value.as_str())
        .collect::<Vec<_>>()
        .join(".");
    Ok(schema.get(&name).cloned().unwrap_or(ExprType::Unknown))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "sqlparser value matching uses non-const external string APIs"
    )
)]
fn check_value(val: &sqlparser::ast::Value) -> Result<ExprType, TypeError> {
    match val {
        sqlparser::ast::Value::Number(n, _) => {
            if n.contains(['.', 'e', 'E']) {
                Ok(ExprType::Float)
            } else {
                Ok(ExprType::Integer)
            }
        }
        sqlparser::ast::Value::SingleQuotedString(_)
        | sqlparser::ast::Value::DoubleQuotedString(_) => Ok(ExprType::String),
        sqlparser::ast::Value::Boolean(_) => Ok(ExprType::Boolean),
        sqlparser::ast::Value::Null => Ok(ExprType::Null),
        _ => Ok(ExprType::Unknown),
    }
}

fn check_binary_op(
    left: &sqlparser::ast::Expr,
    op: &sqlparser::ast::BinaryOperator,
    right: &sqlparser::ast::Expr,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    debug_assert!(MAX_DEPTH > 0);
    debug_assert!(depth <= MAX_DEPTH.saturating_add(1));

    let lt = check_with_depth(left, schema, depth)?;
    let rt = check_with_depth(right, schema, depth)?;

    match op {
        // Arithmetic: requires numeric operands
        sqlparser::ast::BinaryOperator::Plus
        | sqlparser::ast::BinaryOperator::Minus
        | sqlparser::ast::BinaryOperator::Multiply
        | sqlparser::ast::BinaryOperator::Divide
        | sqlparser::ast::BinaryOperator::Modulo => {
            check_arithmetic_operands(&lt, &rt, op, left, right)
        }

        // Comparison: operands must be compatible, result is Boolean
        sqlparser::ast::BinaryOperator::Eq
        | sqlparser::ast::BinaryOperator::NotEq
        | sqlparser::ast::BinaryOperator::Lt
        | sqlparser::ast::BinaryOperator::LtEq
        | sqlparser::ast::BinaryOperator::Gt
        | sqlparser::ast::BinaryOperator::GtEq => {
            if !lt.is_compatible_with(&rt) {
                return Err(TypeError {
                    message: format!("Cannot compare {lt} with {rt} using {op}"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Boolean)
        }

        // Logical: requires Boolean operands
        sqlparser::ast::BinaryOperator::And | sqlparser::ast::BinaryOperator::Or => {
            check_logical_operands(&lt, &rt, op, left, right)
        }

        // Native `||` converts every modeled scalar type to text; operands were
        // already inferred above, so their own errors still surface.
        sqlparser::ast::BinaryOperator::StringConcat => Ok(ExprType::String),

        // Regex
        sqlparser::ast::BinaryOperator::PGRegexMatch
        | sqlparser::ast::BinaryOperator::PGRegexNotMatch
        | sqlparser::ast::BinaryOperator::PGRegexIMatch
        | sqlparser::ast::BinaryOperator::PGRegexNotIMatch => {
            // Native regex patterns retain their text coercions, but sources must be strings.
            check_string_arg("Regex operator", std::slice::from_ref(&lt), 0)?;
            Ok(ExprType::Boolean)
        }

        _ => Ok(ExprType::Unknown),
    }
}
