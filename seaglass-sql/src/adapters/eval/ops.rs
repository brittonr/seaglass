impl ValidationEvaluator {
    fn next_depth(depth: u32) -> Result<u32> {
        depth
            .checked_add(1)
            .ok_or(ExpressionError::RecursionDepthExceeded(
                MAX_VALIDATION_EXPRESSION_DEPTH,
            ))
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new domain value variants must fail compilation until unary operator semantics classify them"
        )
    )]
    fn evaluate_unary_op(
        op: &sqlparser::ast::UnaryOperator,
        operand: AdapterValue,
    ) -> Result<AdapterValue> {
        match op {
            sqlparser::ast::UnaryOperator::Not => match operand {
                AdapterValue::Boolean(b) => Ok(AdapterValue::Boolean(!b)),
                AdapterValue::Null
                | AdapterValue::Integer(_)
                | AdapterValue::Float(_)
                | AdapterValue::String(_)
                | AdapterValue::Date(_)
                | AdapterValue::DateTime(_)
                | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                    "NOT requires boolean operand".to_string(),
                )),
            },
            sqlparser::ast::UnaryOperator::Minus => match operand {
                AdapterValue::Integer(i) => Ok(AdapterValue::Integer(-i)),
                AdapterValue::Float(f) => Ok(AdapterValue::Float(-f)),
                AdapterValue::Null
                | AdapterValue::Boolean(_)
                | AdapterValue::String(_)
                | AdapterValue::Date(_)
                | AdapterValue::DateTime(_)
                | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                    "Unary minus requires numeric operand".to_string(),
                )),
            },
            sqlparser::ast::UnaryOperator::Plus => match operand {
                AdapterValue::Integer(_) | AdapterValue::Float(_) => Ok(operand),
                AdapterValue::Null
                | AdapterValue::Boolean(_)
                | AdapterValue::String(_)
                | AdapterValue::Date(_)
                | AdapterValue::DateTime(_)
                | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                    "Unary plus requires numeric operand".to_string(),
                )),
            },
            _ => Err(ExpressionError::UnsupportedOperation(format!(
                "Unary operator {op:?} not supported in validation"
            ))),
        }
    }

    fn evaluate_binary_op(
        left: AdapterValue,
        op: &sqlparser::ast::BinaryOperator,
        right: AdapterValue,
    ) -> Result<AdapterValue> {
        debug_assert!(
            !matches!(left, AdapterValue::Null)
                || !matches!(right, AdapterValue::Null)
                || matches!(
                    op,
                    sqlparser::ast::BinaryOperator::Eq | sqlparser::ast::BinaryOperator::NotEq
                ),
            "null values should only be used with equality operators"
        );
        debug_assert!(
            std::mem::size_of_val(&left) < 1024,
            "adapter values should not be excessively large"
        );

        match op {
            sqlparser::ast::BinaryOperator::Eq => {
                Ok(AdapterValue::Boolean(Self::values_equal(&left, &right)))
            }
            sqlparser::ast::BinaryOperator::NotEq => {
                Ok(AdapterValue::Boolean(!Self::values_equal(&left, &right)))
            }
            sqlparser::ast::BinaryOperator::Lt => {
                Ok(AdapterValue::Boolean(Self::value_lt(&left, &right)?))
            }
            sqlparser::ast::BinaryOperator::LtEq => {
                Ok(AdapterValue::Boolean(Self::value_lte(&left, &right)?))
            }
            sqlparser::ast::BinaryOperator::Gt => {
                Ok(AdapterValue::Boolean(Self::value_gt(&left, &right)?))
            }
            sqlparser::ast::BinaryOperator::GtEq => {
                Ok(AdapterValue::Boolean(Self::value_gte(&left, &right)?))
            }

            sqlparser::ast::BinaryOperator::And => match (left, right) {
                (AdapterValue::Boolean(l), AdapterValue::Boolean(r)) => {
                    Ok(AdapterValue::Boolean(l && r))
                }
                _ => Err(ExpressionError::TypeMismatch(
                    "AND requires boolean operands".to_string(),
                )),
            },

            sqlparser::ast::BinaryOperator::Or => match (left, right) {
                (AdapterValue::Boolean(l), AdapterValue::Boolean(r)) => {
                    Ok(AdapterValue::Boolean(l || r))
                }
                _ => Err(ExpressionError::TypeMismatch(
                    "OR requires boolean operands".to_string(),
                )),
            },

            sqlparser::ast::BinaryOperator::Plus => {
                Self::numeric_op(left, right, |l, r| l + r, |l, r| l + r)
            }
            sqlparser::ast::BinaryOperator::Minus => {
                Self::numeric_op(left, right, |l, r| l - r, |l, r| l - r)
            }
            sqlparser::ast::BinaryOperator::Multiply => {
                Self::numeric_op(left, right, |l, r| l * r, |l, r| l * r)
            }
            sqlparser::ast::BinaryOperator::Divide => Self::numeric_divide(left, right),
            sqlparser::ast::BinaryOperator::Modulo => Self::numeric_modulo(left, right),

            sqlparser::ast::BinaryOperator::StringConcat => match (left, right) {
                (AdapterValue::String(l), AdapterValue::String(r)) => {
                    Ok(AdapterValue::String(format!("{l}{r}")))
                }
                _ => Err(ExpressionError::TypeMismatch(
                    "String concatenation requires string operands".to_string(),
                )),
            },

            _ => Err(ExpressionError::UnsupportedOperation(format!(
                "Binary operation {op:?} not supported in validation"
            ))),
        }
    }
}
