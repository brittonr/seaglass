trait ValidationArithmetic {
    fn is_aggregate_function(func_name: &str) -> bool;

    fn numeric_divide(left: AdapterValue, right: AdapterValue) -> Result<AdapterValue>;

    fn numeric_modulo(left: AdapterValue, right: AdapterValue) -> Result<AdapterValue>;

    fn numeric_op_checked<F, G>(
        left: AdapterValue,
        right: AdapterValue,
        int_op: F,
        float_op: G,
    ) -> Result<AdapterValue>
    where
        F: Fn(i64, i64) -> Result<i64>,
        G: Fn(f64, f64) -> Result<f64>;
}

fn floor_divide(left: i64, right: i64) -> Result<i64> {
    if right == 0 {
        return Err(ExpressionError::EvaluationError(
            "Division by zero in validation arithmetic".to_string(),
        ));
    }
    let quotient = left.checked_div(right).ok_or_else(|| {
        ExpressionError::EvaluationError("Integer overflow in validation arithmetic".to_string())
    })?;
    let remainder = left.checked_rem(right).ok_or_else(|| {
        ExpressionError::EvaluationError("Integer overflow in validation arithmetic".to_string())
    })?;
    if remainder != 0 && (remainder < 0) != (right < 0) {
        quotient.checked_sub(1).ok_or_else(|| {
            ExpressionError::EvaluationError("Integer overflow in validation arithmetic".to_string())
        })
    } else {
        Ok(quotient)
    }
}

fn floor_modulo(left: i64, right: i64) -> Result<i64> {
    if right == 0 {
        return Err(ExpressionError::EvaluationError(
            "Modulo by zero in validation arithmetic".to_string(),
        ));
    }
    // MIN % -1 is representable (zero) even though its quotient overflows.
    // The zero-divisor check above covers wrapping_rem's only panic case.
    let remainder = left.wrapping_rem(right);
    if remainder != 0 && (remainder < 0) != (right < 0) {
        remainder.checked_add(right).ok_or_else(|| {
            ExpressionError::EvaluationError("Integer overflow in validation arithmetic".to_string())
        })
    } else {
        Ok(remainder)
    }
}

/// Read an unsigned operand, promoting a non-negative integer.
fn adapter_unsigned(value: &AdapterValue) -> Result<Option<u128>> {
    Ok(match value {
        AdapterValue::Null => None,
        AdapterValue::Unsigned(value) => Some(u128::from(*value)),
        AdapterValue::Unsigned128(value) => Some(*value),
        AdapterValue::Integer(value) if *value >= 0 => Some(*value as u128),
        AdapterValue::Integer(_) | AdapterValue::Float(_) => {
            return Err(ExpressionError::TypeMismatch(
                "Unsigned arithmetic requires non-negative integer operands".to_string(),
            ))
        }
        _ => {
            return Err(ExpressionError::TypeMismatch(
                "Unsigned arithmetic requires numeric operands".to_string(),
            ))
        }
    })
}

/// Keep UBIGINT width unless a 128-bit operand or an out-of-range result needs UHUGEINT.
fn unsigned_result(value: u128, wide: bool) -> AdapterValue {
    if wide || value > u128::from(u64::MAX) {
        AdapterValue::Unsigned128(value)
    } else {
        AdapterValue::Unsigned(value as u64)
    }
}

/// Bitwise `&` / `|` for unsigned values. Non-negative integers promote.
fn unsigned_bitwise_op(left: &AdapterValue, right: &AdapterValue, and: bool) -> Result<AdapterValue> {
    let wide = matches!(left, AdapterValue::Unsigned128(_)) || matches!(right, AdapterValue::Unsigned128(_));
    let (Some(left), Some(right)) = (adapter_unsigned(left)?, adapter_unsigned(right)?) else {
        return Ok(AdapterValue::Null);
    };
    Ok(unsigned_result(if and { left & right } else { left | right }, wide))
}

/// Bitwise shifts for unsigned left operands; the shift must be a non-negative integer.
fn unsigned_shift_op(left: &AdapterValue, right: &AdapterValue, left_shift: bool) -> Result<AdapterValue> {
    let wide = matches!(left, AdapterValue::Unsigned128(_));
    let (Some(value), Some(shift)) = (adapter_unsigned(left)?, adapter_unsigned(right)?) else {
        return Ok(AdapterValue::Null);
    };
    let shift = u32::try_from(shift).map_err(|_| {
        ExpressionError::EvaluationError("Shift amount is too large in validation arithmetic".to_string())
    })?;
    if shift >= 128 {
        return if left_shift {
            Err(ExpressionError::EvaluationError(
                "Integer overflow in validation arithmetic".to_string(),
            ))
        } else {
            Ok(unsigned_result(0, wide))
        };
    }
    let shifted = if left_shift { value.checked_shl(shift) } else { value.checked_shr(shift) }
        .ok_or_else(|| ExpressionError::EvaluationError("Invalid shift in validation arithmetic".to_string()))?;
    Ok(unsigned_result(shifted, wide))
}

/// Arithmetic for `HASH`/`MD5_NUMBER` results. Non-negative integers promote;
/// the result stays UBIGINT unless a 128-bit operand is present or it exceeds
/// the 64-bit range.
fn unsigned_numeric_op(
    left: AdapterValue,
    right: AdapterValue,
    op: &sqlparser::ast::BinaryOperator,
) -> Result<AdapterValue> {
    let wide = matches!(left, AdapterValue::Unsigned128(_)) || matches!(right, AdapterValue::Unsigned128(_));
    if matches!(left, AdapterValue::Float(_)) || matches!(right, AdapterValue::Float(_)) {
        let to_float = |value: &AdapterValue| -> Result<Option<f64>> {
            Ok(match value {
                AdapterValue::Null => None,
                AdapterValue::Integer(value) => Some(*value as f64),
                AdapterValue::Unsigned(value) => Some(*value as f64),
                AdapterValue::Unsigned128(value) => Some(*value as f64),
                AdapterValue::Float(value) => Some(*value),
                AdapterValue::Boolean(value) => Some(if *value { 1.0 } else { 0.0 }),
                AdapterValue::String(text) => text.trim().parse::<f64>().ok(),
                _ => {
                    return Err(ExpressionError::TypeMismatch(
                        "Unsigned arithmetic requires numeric operands".to_string(),
                    ))
                }
            })
        };
        let (Some(left), Some(right)) = (to_float(&left)?, to_float(&right)?) else {
            return Ok(AdapterValue::Null);
        };
        return Ok(match op {
            sqlparser::ast::BinaryOperator::Plus => AdapterValue::Float(left + right),
            sqlparser::ast::BinaryOperator::Minus => AdapterValue::Float(left - right),
            sqlparser::ast::BinaryOperator::Multiply => AdapterValue::Float(left * right),
            sqlparser::ast::BinaryOperator::Divide => {
                if right == 0.0 {
                    return Err(ExpressionError::EvaluationError(
                        "Division by zero in validation arithmetic".to_string(),
                    ));
                }
                AdapterValue::Float(left / right)
            }
            sqlparser::ast::BinaryOperator::Modulo => {
                if right == 0.0 {
                    return Err(ExpressionError::EvaluationError(
                        "Modulo by zero in validation arithmetic".to_string(),
                    ));
                }
                AdapterValue::Float(left - right * (left / right).floor())
            }
            _ => {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "Unsigned arithmetic does not support {op}"
                )))
            }
        });
    }
    // A negative integer beside an unsigned value still participates in native
    // arithmetic (`HASH(1) + (-1)`), so evaluate a signed result when both fit i128.
    let negative = matches!(&left, AdapterValue::Integer(value) if *value < 0)
        || matches!(&right, AdapterValue::Integer(value) if *value < 0);
    if negative && matches!(op, sqlparser::ast::BinaryOperator::Plus | sqlparser::ast::BinaryOperator::Minus | sqlparser::ast::BinaryOperator::Multiply) {
        let to_signed = |value: &AdapterValue| -> Result<Option<i128>> {
            Ok(match value {
                AdapterValue::Null => None,
                AdapterValue::Integer(value) => Some(i128::from(*value)),
                AdapterValue::Unsigned(value) => Some(i128::from(*value)),
                AdapterValue::Unsigned128(value) => Some(i128::try_from(*value).map_err(|_| {
                    ExpressionError::TypeMismatch("Unsigned value is too large for signed arithmetic".to_string())
                })?),
                _ => {
                    return Err(ExpressionError::TypeMismatch(
                        "Unsigned arithmetic requires numeric operands".to_string(),
                    ))
                }
            })
        };
        let (Some(left), Some(right)) = (to_signed(&left)?, to_signed(&right)?) else {
            return Ok(AdapterValue::Null);
        };
        let overflow = || ExpressionError::EvaluationError("Integer overflow in validation arithmetic".to_string());
        let value = match op {
            sqlparser::ast::BinaryOperator::Plus => left.checked_add(right).ok_or_else(overflow)?,
            sqlparser::ast::BinaryOperator::Minus => left.checked_sub(right).ok_or_else(overflow)?,
            sqlparser::ast::BinaryOperator::Multiply => left.checked_mul(right).ok_or_else(overflow)?,
            _ => unreachable!("signed path handles +, - and *"),
        };
        if value < 0 {
            return Err(ExpressionError::EvaluationError(
                "Unsigned arithmetic result is negative".to_string(),
            ));
        }
        return Ok(unsigned_result(value as u128, wide));
    }
    let (Some(left), Some(right)) = (adapter_unsigned(&left)?, adapter_unsigned(&right)?) else {
        return Ok(AdapterValue::Null);
    };
    use sqlparser::ast::BinaryOperator;
    let overflow = || ExpressionError::EvaluationError("Integer overflow in validation arithmetic".to_string());
    let value = match op {
        BinaryOperator::Plus => left.checked_add(right).ok_or_else(overflow)?,
        BinaryOperator::Minus => left.checked_sub(right).ok_or_else(overflow)?,
        BinaryOperator::Multiply => left.checked_mul(right).ok_or_else(overflow)?,
        BinaryOperator::Divide => {
            if right == 0 {
                return Err(ExpressionError::EvaluationError("Division by zero in validation arithmetic".to_string()));
            }
            left / right
        }
        BinaryOperator::Modulo => {
            if right == 0 {
                return Err(ExpressionError::EvaluationError("Modulo by zero in validation arithmetic".to_string()));
            }
            left % right
        }
        other => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "Unsigned arithmetic does not support {other}"
            )))
        }
    };
    Ok(unsigned_result(value, wide))
}

impl ValidationArithmetic for ValidationEvaluator {
    fn is_aggregate_function(func_name: &str) -> bool {
        matches!(
            func_name,
            "SUM"
                | "AVG"
                | "COUNT"
                | "MIN"
                | "MAX"
                | "STDDEV"
                | "VARIANCE"
                | "MEDIAN"
                | "MODE"
                | "PERCENTILE"
                | "QUARTILE"
                | "COUNT_DISTINCT"
                | "COUNT_NULL"
                | "NULL_RATE"
                | "CORR"
                | "COVAR"
                | "ARRAY_AGG"
                | "STRING_AGG"
                | "LIST"
                | "BOOL_AND"
                | "BOOL_OR"
                | "ANY_VALUE"
                | "ARBITRARY"
                | "COUNTIF"
                | "FSUM"
                | "KAHAN_SUM"
                | "SUMKAHAN"
                | "PRODUCT"
                | "APPROX_COUNT_DISTINCT"
                | "COUNT_BIG"
                | "ARG_MIN"
                | "ARG_MAX"
                | "JSON_GROUP_ARRAY"
                | "JSON_GROUP_OBJECT"
                | "BIT_AND"
                | "BIT_OR"
                | "BIT_XOR"
                | "SKEWNESS"
                | "KURTOSIS"
                | "ENTROPY"
                | "MAD"
                | "HISTOGRAM"
                | "APPROX_QUANTILE"
                | "QUANTILE_CONT"
                | "QUANTILE_DISC"
                | "REGR_SLOPE"
                | "REGR_INTERCEPT"
                | "REGR_COUNT"
                | "REGR_R2"
                | "REGR_AVGX"
                | "REGR_AVGY"
                | "REGR_SXX"
                | "REGR_SYY"
                | "REGR_SXY"
                | "COUNT_IF"
                | "FIRST"
                | "LAST"
                | "EVERY"
                | "ARG_MAX_NULL"
                | "ARG_MAX_NULLS_LAST"
                | "ARG_MIN_NULL"
                | "ARG_MIN_NULLS_LAST"
                | "ARGMAX"
                | "ARGMIN"
                | "COUNT_STAR"
                | "COVAR_POP"
                | "COVAR_SAMP"
                | "FAVG"
                | "GROUP_CONCAT"
                | "KURTOSIS_POP"
                | "LISTAGG"
                | "MAX_BY"
                | "MEAN"
                | "MIN_BY"
                | "PERCENTILE_CONT"
                | "PERCENTILE_DISC"
                | "QUANTILE"
                | "STDDEV_POP"
                | "STDDEV_SAMP"
                | "VAR_POP"
                | "VAR_SAMP"
                | "SEM"
        )
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "checked division invokes non-const closure and error APIs on the pinned toolchain"
        )
    )]
    fn numeric_divide(left: AdapterValue, right: AdapterValue) -> Result<AdapterValue> {
        if matches!(left, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
            || matches!(right, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
        {
            return unsigned_numeric_op(left, right, &sqlparser::ast::BinaryOperator::Divide);
        }
        Self::numeric_op_checked(
            left,
            right,
            floor_divide,
            |l, r| {
                if r == 0.0 {
                    Err(ExpressionError::EvaluationError(
                        "Division by zero in validation arithmetic".to_string(),
                    ))
                } else {
                    Ok(l / r)
                }
            },
        )
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "checked modulo invokes non-const closure and error APIs on the pinned toolchain"
        )
    )]
    fn numeric_modulo(left: AdapterValue, right: AdapterValue) -> Result<AdapterValue> {
        if matches!(left, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
            || matches!(right, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
        {
            return unsigned_numeric_op(left, right, &sqlparser::ast::BinaryOperator::Modulo);
        }
        Self::numeric_op_checked(
            left,
            right,
            floor_modulo,
            |l, r| {
                if r == 0.0 {
                    Err(ExpressionError::EvaluationError(
                        "Modulo by zero in validation arithmetic".to_string(),
                    ))
                } else {
                    // Match Polars' floating modulo, not Rust's truncating remainder.
                    Ok(l - r * (l / r).floor())
                }
            },
        )
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "checked numeric dispatch invokes non-const trait closures on the pinned toolchain"
        )
    )]
    fn numeric_op_checked<F, G>(
        left: AdapterValue,
        right: AdapterValue,
        int_op: F,
        float_op: G,
    ) -> Result<AdapterValue>
    where
        F: Fn(i64, i64) -> Result<i64>,
        G: Fn(f64, f64) -> Result<f64>,
    {
        match (left, right) {
            (AdapterValue::Integer(l), AdapterValue::Integer(r)) => {
                int_op(l, r).map(AdapterValue::Integer)
            }
            (AdapterValue::Float(l), AdapterValue::Float(r)) => {
                float_op(l, r).map(AdapterValue::Float)
            }
            (AdapterValue::Integer(l), AdapterValue::Float(r)) => {
                float_op(l as f64, r).map(AdapterValue::Float)
            }
            (AdapterValue::Float(l), AdapterValue::Integer(r)) => {
                float_op(l, r as f64).map(AdapterValue::Float)
            }
            (AdapterValue::Null, AdapterValue::Null | AdapterValue::Integer(_) | AdapterValue::Float(_))
            | (AdapterValue::Integer(_) | AdapterValue::Float(_), AdapterValue::Null) => {
                Ok(AdapterValue::Null)
            }
            _ => Err(ExpressionError::TypeMismatch(
                "Numeric operation requires numeric operands".to_string(),
            )),
        }
    }
}
