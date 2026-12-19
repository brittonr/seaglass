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
                AdapterValue::Null => Ok(AdapterValue::Null),
                AdapterValue::Integer(_)
                | AdapterValue::Unsigned(_)
                | AdapterValue::Unsigned128(_)
                | AdapterValue::Float(_)
                | AdapterValue::String(_)
                | AdapterValue::Date(_)
                | AdapterValue::DateTime(_)
                | AdapterValue::Time(_)
                | AdapterValue::Struct(_)
                | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                    "NOT requires boolean operand".to_string(),
                )),
            },
            sqlparser::ast::UnaryOperator::Minus => match operand {
                AdapterValue::Integer(i) => Ok(AdapterValue::Integer(i.checked_neg().ok_or_else(
                    || {
                        ExpressionError::EvaluationError(
                            "Integer overflow in validation arithmetic".to_string(),
                        )
                    },
                )?)),
                AdapterValue::Float(f) => Ok(AdapterValue::Float(-f)),
                AdapterValue::Null => Ok(AdapterValue::Null),
                AdapterValue::Boolean(_)
                | AdapterValue::Unsigned(_)
                | AdapterValue::Unsigned128(_)
                | AdapterValue::String(_)
                | AdapterValue::Date(_)
                | AdapterValue::DateTime(_)
                | AdapterValue::Time(_)
                | AdapterValue::Struct(_)
                | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                    "Unary minus requires numeric operand".to_string(),
                )),
            },
            sqlparser::ast::UnaryOperator::Plus => match operand {
                AdapterValue::Integer(_) | AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_) | AdapterValue::Float(_) => Ok(operand),
                AdapterValue::Null => Ok(AdapterValue::Null),
                AdapterValue::Boolean(_)
                | AdapterValue::String(_)
                | AdapterValue::Date(_)
                | AdapterValue::DateTime(_)
                | AdapterValue::Time(_)
                | AdapterValue::Struct(_)
                | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                    "Unary plus requires numeric operand".to_string(),
                )),
            },
            _ => Err(ExpressionError::UnsupportedOperation(format!(
                "Unary operator {op:?} not supported in validation"
            ))),
        }
    }

    /// `<=>`, `//`, bitwise `&` `|` `<<` `>>`, and regex `~` / `!~`, matching the
    /// SQL translator. `None` for the other operators.
    fn evaluate_extended_binary_op(
        left: &AdapterValue,
        op: &sqlparser::ast::BinaryOperator,
        right: &AdapterValue,
    ) -> Result<Option<AdapterValue>> {
        use sqlparser::ast::BinaryOperator as Op;
        let integer_error = |name: &str| {
            ExpressionError::TypeMismatch(format!("{name} requires integer operands in validation"))
        };
        Ok(Some(match op {
            Op::Spaceship => match (left, right) {
                (AdapterValue::Null, AdapterValue::Null) => AdapterValue::Boolean(true),
                (AdapterValue::Null, _) | (_, AdapterValue::Null) => AdapterValue::Boolean(false),
                _ => Self::evaluate_binary_op(left.clone(), &Op::Eq, right.clone())?,
            },
            Op::DuckIntegerDivide => {
                if matches!(left, AdapterValue::Null) || matches!(right, AdapterValue::Null) {
                    return Ok(Some(AdapterValue::Null));
                }
                let quotient = Self::numeric_divide(left.clone(), right.clone())?;
                match quotient {
                    AdapterValue::Float(value) => AdapterValue::Float(value.floor()),
                    other => other,
                }
            }
            Op::BitwiseAnd | Op::BitwiseOr => {
                if matches!(left, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                    || matches!(right, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                {
                    return Ok(Some(unsigned_bitwise_op(left, right, matches!(op, Op::BitwiseAnd))?));
                }
                match (left, right) {
                (AdapterValue::Integer(l), AdapterValue::Integer(r)) => {
                    AdapterValue::Integer(if matches!(op, Op::BitwiseAnd) { l & r } else { l | r })
                }
                (AdapterValue::Boolean(_) | AdapterValue::Null, AdapterValue::Boolean(_) | AdapterValue::Null)
                    if !(matches!(left, AdapterValue::Null) && matches!(right, AdapterValue::Null)) =>
                {
                    let logical = if matches!(op, Op::BitwiseAnd) { Op::And } else { Op::Or };
                    Self::evaluate_binary_op(left.clone(), &logical, right.clone())?
                }
                (AdapterValue::Null, _) | (_, AdapterValue::Null) => AdapterValue::Null,
                _ => return Err(integer_error(&op.to_string())),
            }
            }
            Op::PGBitwiseShiftLeft | Op::PGBitwiseShiftRight => {
                if matches!(left, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                    || matches!(right, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                {
                    return Ok(Some(unsigned_shift_op(left, right, matches!(op, Op::PGBitwiseShiftLeft))?));
                }
                match (left, right) {
                (AdapterValue::Null, _) | (_, AdapterValue::Null) => AdapterValue::Null,
                (AdapterValue::Integer(value), AdapterValue::Integer(shift)) => {
                    AdapterValue::Integer(
                        crate::adapters::shift_integer(*value, *shift, matches!(op, Op::PGBitwiseShiftLeft))
                            .map_err(ExpressionError::EvaluationError)?,
                    )
                }
                _ => return Err(integer_error(&op.to_string())),
            }
            }
            Op::PGRegexMatch | Op::PGRegexNotMatch | Op::PGRegexIMatch | Op::PGRegexNotIMatch => match (left, right) {
                (AdapterValue::Null, _) | (_, AdapterValue::Null) => AdapterValue::Null,
                (AdapterValue::String(text), AdapterValue::String(pattern)) => {
                    let case_insensitive = matches!(op, Op::PGRegexIMatch | Op::PGRegexNotIMatch);
                    let matched = cache::cached_regex_with_flags(pattern, case_insensitive)?.is_match(text);
                    AdapterValue::Boolean(matched != matches!(op, Op::PGRegexNotMatch | Op::PGRegexNotIMatch))
                }
                _ => {
                    return Err(ExpressionError::TypeMismatch(
                        "regex matching requires text operands in validation".to_string(),
                    ))
                }
            },
            _ => return Ok(None),
        }))
    }

    fn evaluate_binary_op(
        left: AdapterValue,
        op: &sqlparser::ast::BinaryOperator,
        right: AdapterValue,
    ) -> Result<AdapterValue> {
        debug_assert!(
            std::mem::size_of_val(&left) < 1024,
            "adapter values should not be excessively large"
        );

        if let Some(result) = Self::evaluate_extended_binary_op(&left, op, &right)? {
            return Ok(result);
        }
        if matches!(
            op,
            sqlparser::ast::BinaryOperator::Eq
                | sqlparser::ast::BinaryOperator::NotEq
                | sqlparser::ast::BinaryOperator::Lt
                | sqlparser::ast::BinaryOperator::LtEq
                | sqlparser::ast::BinaryOperator::Gt
                | sqlparser::ast::BinaryOperator::GtEq
        ) && (matches!(left, AdapterValue::Null) || matches!(right, AdapterValue::Null))
        {
            return Ok(AdapterValue::Null);
        }

        // Native arithmetic casts Boolean operands to 0/1 beside numeric columns for every
        // operator, and adds two Booleans (row values come from columns; native rejects
        // some Boolean/float-*literal* forms, which validation does not distinguish).
        let boolean_operands_cast = {
            use sqlparser::ast::BinaryOperator::{Divide, Minus, Modulo, Multiply, Plus};
            use crate::adapters::AdapterValue::{Boolean, Float, Integer};
            matches!(
                (&left, op, &right),
                (Boolean(_), Plus | Minus | Multiply | Divide | Modulo, Integer(_) | Float(_))
                    | (Integer(_) | Float(_), Plus | Minus | Multiply | Divide | Modulo, Boolean(_))
                    | (Boolean(_), Plus, Boolean(_))
            )
        };
        let (left, right) = if boolean_operands_cast {
            let as_number = |value: AdapterValue| match value {
                AdapterValue::Boolean(flag) => AdapterValue::Integer(i64::from(flag)),
                other => other,
            };
            (as_number(left), as_number(right))
        } else {
            (left, right)
        };

        if let Some(result) = date_day_arithmetic(op, &left, &right)? {
            return Ok(result);
        }

        // Native `+` concatenates text, spelling a Boolean peer as `true`/`false`.
        if matches!(op, sqlparser::ast::BinaryOperator::Plus) {
            let text = |value: &AdapterValue| match value {
                AdapterValue::String(text) => Some(text.clone()),
                AdapterValue::Boolean(flag) => Some(flag.to_string()),
                _ => None,
            };
            let textual = |value: &AdapterValue| matches!(value, AdapterValue::String(_) | AdapterValue::Boolean(_));
            if matches!(left, AdapterValue::String(_)) || matches!(right, AdapterValue::String(_)) {
                if let (Some(mut joined), Some(suffix)) = (text(&left), text(&right)) {
                    joined.push_str(&suffix);
                    return Ok(AdapterValue::String(joined));
                }
            }
            // A NULL beside text or Boolean propagates instead of failing.
            if (matches!(left, AdapterValue::Null) && textual(&right))
                || (textual(&left) && matches!(right, AdapterValue::Null))
            {
                return Ok(AdapterValue::Null);
            }
        }

        match op {
            sqlparser::ast::BinaryOperator::Eq => {
                Ok(AdapterValue::Boolean(Self::values_equal(&left, &right)?))
            }
            sqlparser::ast::BinaryOperator::NotEq => {
                Ok(AdapterValue::Boolean(!Self::values_equal(&left, &right)?))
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
                (AdapterValue::Boolean(false), AdapterValue::Boolean(_) | AdapterValue::Null)
                | (AdapterValue::Boolean(_) | AdapterValue::Null, AdapterValue::Boolean(false)) => {
                    Ok(AdapterValue::Boolean(false))
                }
                (AdapterValue::Boolean(true), AdapterValue::Boolean(true)) => {
                    Ok(AdapterValue::Boolean(true))
                }
                (AdapterValue::Null, AdapterValue::Null)
                | (AdapterValue::Null, AdapterValue::Boolean(true))
                | (AdapterValue::Boolean(true), AdapterValue::Null) => Ok(AdapterValue::Null),
                _ => Err(ExpressionError::TypeMismatch(
                    "AND requires boolean operands".to_string(),
                )),
            },

            sqlparser::ast::BinaryOperator::Or => match (left, right) {
                (AdapterValue::Boolean(true), AdapterValue::Boolean(_) | AdapterValue::Null)
                | (AdapterValue::Boolean(_) | AdapterValue::Null, AdapterValue::Boolean(true)) => {
                    Ok(AdapterValue::Boolean(true))
                }
                (AdapterValue::Boolean(false), AdapterValue::Boolean(false)) => {
                    Ok(AdapterValue::Boolean(false))
                }
                (AdapterValue::Null, AdapterValue::Null)
                | (AdapterValue::Null, AdapterValue::Boolean(false))
                | (AdapterValue::Boolean(false), AdapterValue::Null) => Ok(AdapterValue::Null),
                _ => Err(ExpressionError::TypeMismatch(
                    "OR requires boolean operands".to_string(),
                )),
            },

            sqlparser::ast::BinaryOperator::Plus => {
                if matches!(left, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                    || matches!(right, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                {
                    return unsigned_numeric_op(left, right, &sqlparser::ast::BinaryOperator::Plus);
                }
                Self::numeric_op_checked(
                left,
                right,
                |l, r| {
                    l.checked_add(r).ok_or_else(|| {
                        ExpressionError::EvaluationError(
                            "Integer overflow in validation arithmetic".to_string(),
                        )
                    })
                },
                |l, r| Ok(l + r),
            )
            }
            sqlparser::ast::BinaryOperator::Minus => {
                if matches!(left, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                    || matches!(right, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                {
                    return unsigned_numeric_op(left, right, &sqlparser::ast::BinaryOperator::Minus);
                }
                Self::numeric_op_checked(
                left,
                right,
                |l, r| {
                    l.checked_sub(r).ok_or_else(|| {
                        ExpressionError::EvaluationError(
                            "Integer overflow in validation arithmetic".to_string(),
                        )
                    })
                },
                |l, r| Ok(l - r),
            )
            }
            sqlparser::ast::BinaryOperator::Multiply => {
                if matches!(left, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                    || matches!(right, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                {
                    return unsigned_numeric_op(left, right, &sqlparser::ast::BinaryOperator::Multiply);
                }
                Self::numeric_op_checked(
                left,
                right,
                |l, r| {
                    l.checked_mul(r).ok_or_else(|| {
                        ExpressionError::EvaluationError(
                            "Integer overflow in validation arithmetic".to_string(),
                        )
                    })
                },
                |l, r| Ok(l * r),
            )
            }
            sqlparser::ast::BinaryOperator::Divide => {
                if matches!(left, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                    || matches!(right, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                {
                    return unsigned_numeric_op(left, right, &sqlparser::ast::BinaryOperator::Divide);
                }
                Self::numeric_divide(left, right)
            }
            sqlparser::ast::BinaryOperator::Modulo => {
                if matches!(left, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                    || matches!(right, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                {
                    return unsigned_numeric_op(left, right, &sqlparser::ast::BinaryOperator::Modulo);
                }
                Self::numeric_modulo(left, right)
            }

            // Native `||` converts primitive operands to their text spellings; NULL propagates.
            sqlparser::ast::BinaryOperator::StringConcat => {
                let text = |value: &AdapterValue| -> Option<Result<String>> {
                    match value {
                        AdapterValue::String(text) => Some(Ok(text.clone())),
                        AdapterValue::Integer(number) => Some(Ok(number.to_string())),
                        AdapterValue::Float(number) => Some(Ok(native_float_text(*number))),
                        AdapterValue::Boolean(flag) => Some(Ok(flag.to_string())),
                        other => native_temporal_text(other),
                    }
                };
                let concat_error = || {
                    ExpressionError::TypeMismatch(
                        "String concatenation requires text, number, Boolean or temporal operands".to_string(),
                    )
                };
                match (&left, &right) {
                    (AdapterValue::Null, AdapterValue::Null) => Ok(AdapterValue::Null),
                    (AdapterValue::Null, other) | (other, AdapterValue::Null) => {
                        text(other).ok_or_else(concat_error)??;
                        Ok(AdapterValue::Null)
                    }
                    _ => {
                        let mut joined = text(&left).ok_or_else(concat_error)??;
                        joined.push_str(&text(&right).ok_or_else(concat_error)??);
                        Ok(AdapterValue::String(joined))
                    }
                }
            }

            _ => Err(ExpressionError::UnsupportedOperation(format!(
                "Binary operation {op:?} not supported in validation"
            ))),
        }
    }
}

/// As native SQL: `date - date` is whole days, and `date + n` / `date - n`
/// shift by n days. `None` when neither side is a DATE (or the operator is not + or -).
fn date_day_arithmetic(
    op: &sqlparser::ast::BinaryOperator,
    left: &AdapterValue,
    right: &AdapterValue,
) -> Result<Option<AdapterValue>> {
    use sqlparser::ast::BinaryOperator::{Minus, Plus};
    if !matches!(op, Plus | Minus)
        || !(matches!(left, AdapterValue::Date(_)) || matches!(right, AdapterValue::Date(_)))
    {
        return Ok(None);
    }
    let date = |text: &str| {
        parse_validation_date(text)
            .ok_or_else(|| ExpressionError::EvaluationError(format!("could not parse date '{text}'")))
    };
    let shift = |text: &str, days: i64| -> Result<AdapterValue> {
        let start = date(text)?;
        let moved = if days >= 0 {
            start.checked_add_days(chrono::Days::new(days.unsigned_abs()))
        } else {
            start.checked_sub_days(chrono::Days::new(days.unsigned_abs()))
        };
        moved
            .map(|moved| AdapterValue::Date(moved.format("%Y-%m-%d").to_string()))
            .ok_or_else(|| ExpressionError::EvaluationError("date arithmetic is out of the date range".to_string()))
    };
    Ok(Some(match (left, op, right) {
        // A NULL beside a DATE keeps the numeric path's error: rules cannot tell an
        // untyped NULL, which native SQL refuses there, from a NULL date value.
        (AdapterValue::Date(end), Minus, AdapterValue::Date(start)) => {
            AdapterValue::Integer((date(end)? - date(start)?).num_days())
        }
        (AdapterValue::Date(text), Plus, AdapterValue::Integer(days)) => {
            shift(text, *days)?
        }
        (AdapterValue::Date(text), Minus, AdapterValue::Integer(days)) => {
            shift(text, days.checked_neg().ok_or_else(|| ExpressionError::EvaluationError("date arithmetic is out of the date range".to_string()))?)?
        }
        _ => return Ok(None),
    }))
}
