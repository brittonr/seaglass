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
        sqlparser::ast::Expr::IsTrue(inner) | sqlparser::ast::Expr::IsFalse(inner) => {
            check_with_depth(inner, schema, d)?;
            Ok(ExprType::Boolean)
        }
        sqlparser::ast::Expr::Between {
            expr: e, low, high, ..
        } => check_between(e, low, high, schema, d),
        sqlparser::ast::Expr::InList { expr: e, list, .. } => check_in_list(e, list, schema, d),
        sqlparser::ast::Expr::Like {
            expr: e, pattern, ..
        }
        | sqlparser::ast::Expr::SimilarTo {
            expr: e, pattern, ..
        } => check_like(e, pattern, schema, d),

        // Complex expressions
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
        sqlparser::ast::Expr::Cast { data_type, .. } => check_cast(data_type),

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
            if n.contains('.') {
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

        // String concatenation
        sqlparser::ast::BinaryOperator::StringConcat => {
            check_concat_operands(&lt, &rt, left, right)
        }

        // Regex
        sqlparser::ast::BinaryOperator::PGRegexMatch
        | sqlparser::ast::BinaryOperator::PGRegexNotMatch => Ok(ExprType::Boolean),

        _ => Ok(ExprType::Unknown),
    }
}
