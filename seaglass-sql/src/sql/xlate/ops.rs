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
        // PostgreSQL `E'...'`: the pinned parser has already decoded its backslash escapes.
        sqlparser::ast::Value::EscapedStringLiteral(s) => Ok(lit(s.clone())),
        // PostgreSQL dollar quoting (`$$text$$`, `$tag$text$tag$`): no escapes.
        sqlparser::ast::Value::DollarQuotedString(quoted) => Ok(lit(quoted.value.clone())),
        sqlparser::ast::Value::Boolean(b) => Ok(lit(*b)),
        sqlparser::ast::Value::Null => Ok(lit(NULL)),
        _ => Err(ExpressionError::UnsupportedType(format!("{val}"))),
    }
}

/// Refuse a literal zero divisor.
///
/// Polars returns `0` for integer division by the literal `0` and `inf`/`NaN` for floats,
/// where a column divisor yields null; SQL treats division by zero as an error, so the
/// constant case fails instead of returning a value no other engine produces.
fn reject_literal_zero_divisor(
    op: &sqlparser::ast::BinaryOperator,
    right: &sqlparser::ast::Expr,
) -> Result<()> {
    let value = match right {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(number, _)) => {
            let Ok(value) = number.parse::<f64>() else {
                return Ok(());
            };
            value
        }
        sqlparser::ast::Expr::Nested(inner)
        | sqlparser::ast::Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Plus | sqlparser::ast::UnaryOperator::Minus,
            expr: inner,
        } => return reject_literal_zero_divisor(op, inner),
        // Casts may change zero into NULL (for example through VARCHAR(0)).
        // Validate their evaluated result through checked_sql_divisor instead.
        _ => return Ok(()),
    };
    if value == 0.0 {
        let kind = if matches!(op, sqlparser::ast::BinaryOperator::Modulo) {
            "Modulo"
        } else {
            "Division"
        };
        return Err(ExpressionError::DivisionByZero {
            kind,
            operator: op.to_string(),
        });
    }
    Ok(())
}

/// `||`: element-wise text concatenation, or list concatenation when either operand is a
/// list. A NULL list concatenates to NULL, and a list beside a non-NULL scalar is refused
/// with DuckDB's "Cannot concatenate types" message.
fn list_aware_concat(left: Expr, right: Expr) -> Expr {
    left.map_many(
        |columns| {
            let list_dtype = |dtype: &DataType| matches!(dtype, DataType::List(_) | DataType::Array(..));
            let left_is_list = list_dtype(columns[0].dtype());
            let right_is_list = list_dtype(columns[1].dtype());
            if left_is_list || right_is_list {
                let name = columns[0].name().clone();
                let length = columns[0].len().max(columns[1].len());
                if matches!(columns[0].dtype(), DataType::Null) || matches!(columns[1].dtype(), DataType::Null) {
                    let dtype = if left_is_list {
                        columns[0].dtype().clone()
                    } else {
                        columns[1].dtype().clone()
                    };
                    return Ok(Column::full_null(name, length, &dtype));
                }
                if left_is_list && right_is_list {
                    let concatenated = columns[0].list()?.lst_concat(&[columns[1].clone()])?;
                    return Ok(concatenated.into_column());
                }
                return Err(PolarsError::ComputeError(
                    format!(
                        "Cannot concatenate types {} and {} - an explicit cast is required",
                        columns[0].dtype(),
                        columns[1].dtype()
                    )
                    .into(),
                ));
            }
            let left = columns[0].as_materialized_series().cast(&DataType::String)?;
            let right = columns[1].as_materialized_series().cast(&DataType::String)?;
            Ok((left + right)?.into_column())
        },
        &[right],
        |_, fields| {
            let dtype = if matches!(fields[0].dtype(), DataType::List(_) | DataType::Array(..)) {
                fields[0].dtype().clone()
            } else if matches!(fields[1].dtype(), DataType::List(_) | DataType::Array(..)) {
                fields[1].dtype().clone()
            } else {
                DataType::String
            };
            Ok(Field::new(fields[0].name().clone(), dtype))
        },
    )
}

/// Division operand: a DECIMAL value becomes Float64, everything else passes through
/// unchanged (so integer division keeps its floor rule). A numeric literal never needs it.
fn decimal_operand_as_float(expr: Expr, ast: &sqlparser::ast::Expr) -> Expr {
    if matches!(ast, sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(_, _))) {
        return expr;
    }
    expr.map(
        |column| {
            if matches!(column.dtype(), DataType::Decimal(..)) {
                column.cast(&DataType::Float64)
            } else {
                Ok(column.clone())
            }
        },
        |_, field| {
            Ok(if matches!(field.dtype(), DataType::Decimal(..)) {
                Field::new(field.name().clone(), DataType::Float64)
            } else {
                materialized_output_field(field)?
            })
        },
    )
}

fn checked_sql_divisor(expr: Expr, kind: &'static str) -> Expr {
    expr.map(
        move |column| {
            use polars::prelude::AnyValue;
            let has_zero = column.as_materialized_series().iter().any(|value| match value {
                AnyValue::Int8(0) | AnyValue::Int16(0) | AnyValue::Int32(0)
                | AnyValue::Int64(0) | AnyValue::Int128(0) | AnyValue::UInt8(0)
                | AnyValue::UInt16(0) | AnyValue::UInt32(0) | AnyValue::UInt64(0)
                | AnyValue::UInt128(0) => true,
                AnyValue::Float32(value) => value == 0.0,
                AnyValue::Float64(value) => value == 0.0,
                _ => false,
            });
            if has_zero {
                return Err(PolarsError::ComputeError(format!("{kind} by zero").into()));
            }
            Ok(column)
        },
        |_, field| materialized_output_field(field),
    )
}

/// Polars wraps MIN / -1 to MIN. No representable quotient with divisor -1 can
/// equal the signed minimum, so detect that pair without widening or copying.
fn checked_sql_quotient(quotient: Expr, divisor: Expr) -> Expr {
    quotient.map_many(
        |columns| {
            use polars::prelude::AnyValue;
            let quotient = &columns[0];
            if !quotient.dtype().is_signed_integer() {
                return Ok(quotient.clone());
            }
            let is_min = |value| matches!(value,
                AnyValue::Int8(i8::MIN) | AnyValue::Int16(i16::MIN)
                | AnyValue::Int32(i32::MIN) | AnyValue::Int64(i64::MIN)
                | AnyValue::Int128(i128::MIN)
            );
            let is_negative_one = |value| matches!(value,
                AnyValue::Int8(-1) | AnyValue::Int16(-1) | AnyValue::Int32(-1)
                | AnyValue::Int64(-1) | AnyValue::Int128(-1)
            );
            let divisor = &columns[1];
            let overflowed = if divisor.len() == 1 {
                is_negative_one(divisor.get(0)?)
                    && quotient.as_materialized_series().iter().any(is_min)
            } else {
                quotient.as_materialized_series().iter()
                    .zip(divisor.as_materialized_series().iter())
                    .any(|(value, divisor)| is_min(value) && is_negative_one(divisor))
            };
            if overflowed {
                return Err(PolarsError::ComputeError(
                    "Integer division overflow: the signed minimum cannot be divided by -1".into(),
                ));
            }
            Ok(quotient.clone())
        },
        &[divisor],
        |_, fields| materialized_output_field(&fields[0]),
    )
}

/// Signed magnitude covers every integer width without allocating a wider integer.
fn integer_sign_magnitude(value: AnyValue<'_>) -> Option<(bool, u128)> {
    match value {
        AnyValue::Boolean(value) => Some((false, u128::from(value))),
        value if value.is_integer() => value.extract::<i128>()
            .map(|value| (value < 0, value.unsigned_abs()))
            .or_else(|| value.extract::<u128>().map(|value| (false, value))),
        _ => None,
    }
}

enum IntegerArithmeticOperation {
    Add,
    Subtract,
    Multiply,
}

/// Validate exact integer arithmetic against the backend's actual result type.
/// Fast path for the common case: an Int64 result whose operands are integers that fit
/// Int64. Compares each row's checked operation with Polars' wrapping result. `None` when
/// the types need the general sign-magnitude path (UInt64, 128-bit).
fn int64_arithmetic_overflowed(columns: &[Column], subtract: bool, multiply: bool) -> Option<PolarsResult<bool>> {
    let fits_int64 = |dtype: &DataType| {
        matches!(
            dtype,
            DataType::Int8 | DataType::Int16 | DataType::Int32 | DataType::Int64 | DataType::UInt8 | DataType::UInt16 | DataType::UInt32
        )
    };
    if columns[0].dtype() != &DataType::Int64 || !fits_int64(columns[1].dtype()) || !fits_int64(columns[2].dtype()) {
        return None;
    }
    let check = || -> PolarsResult<bool> {
        let (left, right) = (columns[1].cast(&DataType::Int64)?, columns[2].cast(&DataType::Int64)?);
        let (left, right, result) = (left.i64()?, right.i64()?, columns[0].i64()?);
        // Null-free contiguous operands: one tight loop over plain slices.
        if let (Ok(lefts), Ok(rights), Ok(results)) = (left.cont_slice(), right.cont_slice(), result.cont_slice()) {
            let at = |values: &[i64], row: usize| if values.len() == 1 { values[0] } else { values[row] };
            if (lefts.len() == results.len() || lefts.len() == 1) && (rights.len() == results.len() || rights.len() == 1) {
                return Ok(results.iter().enumerate().any(|(row, actual)| {
                    let (left, right) = (at(lefts, row), at(rights, row));
                    let expected = if multiply {
                        left.checked_mul(right)
                    } else if subtract {
                        left.checked_sub(right)
                    } else {
                        left.checked_add(right)
                    };
                    expected != Some(*actual)
                }));
            }
        }
        let left_scalar = (left.len() == 1).then(|| left.get(0));
        let right_scalar = (right.len() == 1).then(|| right.get(0));
        let (mut lefts, mut rights) = (left.iter(), right.iter());
        for actual in result.iter() {
            // Advance non-scalar operands at every row, NULL outputs included.
            let left = left_scalar.unwrap_or_else(|| lefts.next().flatten());
            let right = right_scalar.unwrap_or_else(|| rights.next().flatten());
            let (Some(actual), Some(left), Some(right)) = (actual, left, right) else { continue };
            let expected = if multiply {
                left.checked_mul(right)
            } else if subtract {
                left.checked_sub(right)
            } else {
                left.checked_add(right)
            };
            if expected != Some(actual) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    Some(check())
}

/// Signed integer value of a literal expression, including unary signs and parentheses.
fn integer_literal_value(expr: &sqlparser::ast::Expr) -> Option<i64> {
    match expr {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => {
            text.parse::<i64>().ok()
        }
        sqlparser::ast::Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Plus,
            expr,
        } => integer_literal_value(expr),
        sqlparser::ast::Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Minus,
            expr,
        } => integer_literal_value(expr)?.checked_neg(),
        sqlparser::ast::Expr::Nested(inner) => integer_literal_value(inner),
        _ => None,
    }
}

/// Fail a literal `+`, `-` or `*` whose signed 64-bit result overflows, before Polars
/// constant-folds it into an unsigned literal.
fn reject_integer_literal_overflow(
    op: &sqlparser::ast::BinaryOperator,
    left: &sqlparser::ast::Expr,
    right: &sqlparser::ast::Expr,
) -> Result<()> {
    let message = match op {
        sqlparser::ast::BinaryOperator::Plus => "Integer addition overflow: the sum is outside the result type's range",
        sqlparser::ast::BinaryOperator::Minus => "Integer subtraction overflow: the difference is outside the result type's range",
        sqlparser::ast::BinaryOperator::Multiply => "Integer multiplication overflow: the product is outside the result type's range",
        _ => return Ok(()),
    };
    let (Some(left), Some(right)) = (integer_literal_value(left), integer_literal_value(right)) else {
        return Ok(());
    };
    let result = match op {
        sqlparser::ast::BinaryOperator::Plus => i128::from(left) + i128::from(right),
        sqlparser::ast::BinaryOperator::Minus => i128::from(left) - i128::from(right),
        sqlparser::ast::BinaryOperator::Multiply => i128::from(left) * i128::from(right),
        _ => return Ok(()),
    };
    if i64::try_from(result).is_err() {
        return Err(ExpressionError::EvaluationError(message.to_string()));
    }
    Ok(())
}

fn checked_sql_arithmetic_result(result: Expr, left: Expr, right: Expr, operation: IntegerArithmeticOperation) -> Expr {
    let (subtract, multiply, message) = match operation {
        IntegerArithmeticOperation::Add => (false, false, "Integer addition overflow: the sum is outside the result type's range"),
        IntegerArithmeticOperation::Subtract => (true, false, "Integer subtraction overflow: the difference is outside the result type's range"),
        IntegerArithmeticOperation::Multiply => (false, true, "Integer multiplication overflow: the product is outside the result type's range"),
    };
    result.map_many(
        move |columns| {
            if !columns[0].dtype().is_integer() {
                return Ok(columns[0].clone());
            }
            if let Some(overflowed) = int64_arithmetic_overflowed(columns, subtract, multiply) {
                if overflowed? {
                    return Err(PolarsError::ComputeError(message.into()));
                }
                return Ok(columns[0].clone());
            }
            let mut left = columns[1].as_materialized_series().iter();
            let left_scalar = if columns[1].len() == 1 { Some(left.next().and_then(integer_sign_magnitude)) } else { None };
            // Flip only the sign bit: negating MIN itself would overflow.
            let right_value = |value| integer_sign_magnitude(value)
                .map(|(negative, value)| (negative ^ subtract, value));
            let mut right = columns[2].as_materialized_series().iter();
            let right_scalar = if columns[2].len() == 1 { Some(right.next().and_then(right_value)) } else { None };
            let overflowed = columns[0].as_materialized_series().iter().any(|value| {
                // Advance nonscalar operands even at NULL output positions.
                let left = left_scalar.unwrap_or_else(|| left.next().and_then(integer_sign_magnitude));
                let right = right_scalar.unwrap_or_else(|| right.next().and_then(right_value));
                let (Some(actual), Some((left_negative, left)), Some((right_negative, right))) =
                    (integer_sign_magnitude(value), left, right) else { return false; };
                let expected = if multiply {
                    left.checked_mul(right).map(|value| (left_negative ^ right_negative, value))
                } else if left_negative == right_negative {
                    left.checked_add(right).map(|value| (left_negative, value))
                } else if left >= right {
                    Some((left_negative, left - right))
                } else {
                    Some((right_negative, right - left))
                };
                expected.map(|(negative, value)| (negative && value != 0, value)) != Some(actual)
            });
            if overflowed {
                return Err(PolarsError::ComputeError(message.into()));
            }
            Ok(columns[0].clone())
        },
        &[left, right],
        |_, fields| materialized_output_field(&fields[0]),
    )
}

fn translate_binary_op(
    left: &sqlparser::ast::Expr,
    op: &sqlparser::ast::BinaryOperator,
    right: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    debug_assert!(!left.to_string().is_empty());
    // `value +/- INTERVAL '...'` (and `INTERVAL '...' + value`) shift by calendar units.
    if let Some(shifted) = interval_shift(left, op, right, now_utc)? {
        return Ok(shifted);
    }
    debug_assert!(!right.to_string().is_empty());
    if let Some(expanded) = crate::row_values::row_value_comparison(left, op, right)? {
        return translate_inner(&expanded, now_utc);
    }

    reject_temporal_numeric_comparison(op, left, right)?;
    // Polars constant-folds literal arithmetic and promotes an overflowing i64 result to
    // UInt64 before the run-time check can see it, so reject that here.
    reject_integer_literal_overflow(op, left, right)?;
    let (l, r) = if is_comparison_operator(op) {
        // A bare string literal takes a date operand's type, as in PostgreSQL:
        // `date_col = '2024-01-15'` compares dates.
        typed_operands(left, right, now_utc)?
    } else if matches!(op, sqlparser::ast::BinaryOperator::Plus | sqlparser::ast::BinaryOperator::Minus) {
        // `date_col +/- 3` shifts by days, as in PostgreSQL (decided from the runtime type).
        let l = translate_inner(left, now_utc)?;
        let r = match day_count_literal(right, left, &l) {
            Some(days) => days,
            None => translate_inner(right, now_utc)?,
        };
        (l, r)
    } else {
        (translate_inner(left, now_utc)?, translate_inner(right, now_utc)?)
    };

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
        sqlparser::ast::BinaryOperator::Plus => Ok(checked_sql_arithmetic_result(
            l.clone() + r.clone(), l, r, IntegerArithmeticOperation::Add,
        )),
        sqlparser::ast::BinaryOperator::Minus => {
            let difference = checked_sql_arithmetic_result(
                l.clone() - r.clone(), l.clone(), r.clone(), IntegerArithmeticOperation::Subtract,
            );
            let literal = |side: &sqlparser::ast::Expr| {
                matches!(side, sqlparser::ast::Expr::Value(_) | sqlparser::ast::Expr::Interval(_))
            };
            Ok(if literal(left) || literal(right) { difference } else { date_difference_in_days(l, r, difference) })
        }
        sqlparser::ast::BinaryOperator::Multiply => Ok(checked_sql_arithmetic_result(
            l.clone() * r.clone(), l, r, IntegerArithmeticOperation::Multiply,
        )),
        sqlparser::ast::BinaryOperator::Divide | sqlparser::ast::BinaryOperator::Modulo => {
            reject_literal_zero_divisor(op, right)?;
            let is_modulo = matches!(op, sqlparser::ast::BinaryOperator::Modulo);
            // Polars decimal `/` truncates to the operands' scale (`1/3` is 0.33), and
            // DuckDB divides decimals as DOUBLE. Casting only Decimal operands at run time
            // reaches a decimal column as well as a CAST expression, without changing
            // integer division or integer/float promotion.
            let (l, r) = if is_modulo {
                (l, r)
            } else {
                (decimal_operand_as_float(l, left), decimal_operand_as_float(r, right))
            };
            let r = if matches!(right, sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(_, _))) {
                r
            } else {
                checked_sql_divisor(r, if is_modulo { "Modulo" } else { "Division" })
            };
            Ok(if is_modulo {
                l % r
            } else if matches!(right, sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(number, _)) if !number.starts_with('-')) {
                correctly_rounded_scalar_division(l.clone() / r.clone(), l, r)
            } else {
                checked_sql_quotient(correctly_rounded_scalar_division(l.clone() / r.clone(), l, r.clone()), r)
            })
        }

        // `a <=> b`: equality where NULL equals NULL and the result is never NULL.
        sqlparser::ast::BinaryOperator::Spaceship => Ok(l.eq_missing(r)),

        // `a // b`: quotient rounded toward negative infinity; unsigned operands keep
        // their integer width instead of widening through the Polars supertype.
        sqlparser::ast::BinaryOperator::DuckIntegerDivide => {
            reject_literal_zero_divisor(&sqlparser::ast::BinaryOperator::Divide, right)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                l.alias("a"),
                r.alias("b"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let (a, b) = (pair.field_by_name("a")?, pair.field_by_name("b")?);
                    if a.dtype() == &DataType::Null || b.dtype() == &DataType::Null {
                        return Ok(Column::new_scalar(
                            name,
                            Scalar::new(DataType::Null, AnyValue::Null),
                            column.len(),
                        ));
                    }
                    if a.dtype().is_integer() && b.dtype().is_integer() {
                        if a.dtype().is_unsigned_integer() || b.dtype().is_unsigned_integer() {
                            let wide = matches!(a.dtype(), DataType::UInt128)
                                || matches!(b.dtype(), DataType::UInt128);
                            let target = if wide { DataType::UInt128 } else { DataType::UInt64 };
                            let a = a.cast(&target)?;
                            let b = b.cast(&target)?;
                            if wide {
                                let values = a.u128()?.iter().zip(b.u128()?.iter()).map(|pair| match pair {
                                    (Some(a), Some(b)) => a.checked_div(b),
                                    _ => None,
                                });
                                return Ok(UInt128Chunked::from_iter_options(name, values).into_column());
                            }
                            let values = a.u64()?.iter().zip(b.u64()?.iter()).map(|pair| match pair {
                                (Some(a), Some(b)) => a.checked_div(b),
                                _ => None,
                            });
                            return Ok(UInt64Chunked::from_iter_options(name, values).into_column());
                        }
                        let a = a.cast(&DataType::Int64)?;
                        let b = b.cast(&DataType::Int64)?;
                        let mut overflow = false;
                        let values = a.i64()?.iter().zip(b.i64()?.iter()).map(|pair| match pair {
                            (Some(a), Some(b)) if b != 0 => {
                                if a == i64::MIN && b == -1 {
                                    overflow = true;
                                    None
                                } else {
                                    let quotient = a / b;
                                    let remainder = a % b;
                                    Some(if remainder != 0 && (remainder < 0) != (b < 0) {
                                        quotient - 1
                                    } else {
                                        quotient
                                    })
                                }
                            }
                            _ => None,
                        });
                        let column = Int64Chunked::from_iter_options(name, values).into_column();
                        if overflow {
                            return Err(polars_err!(
                                ComputeError:
                                "Integer division overflow: the signed minimum cannot be divided by -1"
                            ));
                        }
                        return Ok(column);
                    }
                    let a = a.cast(&DataType::Float64)?;
                    let b = b.cast(&DataType::Float64)?;
                    let values = a.f64()?.iter().zip(b.f64()?.iter()).map(|pair| match pair {
                        (Some(a), Some(b)) if b != 0.0 => Some((a / b).floor()),
                        _ => None,
                    });
                    Ok(Float64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| {
                    let dtype = match field.dtype() {
                        DataType::Struct(fields) if fields.len() == 2 => {
                            let (left, right) = (fields[0].dtype(), fields[1].dtype());
                            if left.is_unsigned_integer() || right.is_unsigned_integer() {
                                if matches!(left, DataType::UInt128) || matches!(right, DataType::UInt128) {
                                    DataType::UInt128
                                } else {
                                    DataType::UInt64
                                }
                            } else if left.is_integer() && right.is_integer() {
                                DataType::Int64
                            } else {
                                DataType::Float64
                            }
                        }
                        _ => DataType::Float64,
                    };
                    Ok(Field::new(field.name().clone(), dtype))
                },
            ))
        }

        // Bitwise operators on integers; `&` / `|` on booleans are logical.
        sqlparser::ast::BinaryOperator::BitwiseAnd => Ok(l.and(r)),
        sqlparser::ast::BinaryOperator::BitwiseOr => Ok(l.or(r)),
        sqlparser::ast::BinaryOperator::PGBitwiseShiftLeft | sqlparser::ast::BinaryOperator::PGBitwiseShiftRight => {
            // Checked per row: Polars' integer power overflows past 62 bits.
            let left = matches!(op, sqlparser::ast::BinaryOperator::PGBitwiseShiftLeft);
            Ok(l.strict_cast(DataType::Int64).map_many(
                move |columns| {
                    let values = columns[0].i64()?;
                    let amounts = columns[1].i64()?;
                    let shifted: Int64Chunked = polars::prelude::arity::broadcast_try_binary_elementwise(
                        values,
                        amounts,
                        |value: Option<i64>, amount: Option<i64>| match (value, amount) {
                            (Some(value), Some(amount)) => crate::adapters::shift_integer(value, amount, left)
                                .map(Some)
                                .map_err(|message| polars_err!(ComputeError: "{message}")),
                            _ => Ok(None),
                        },
                    )?;
                    Ok(shifted.into_column())
                },
                &[r.strict_cast(DataType::Int64)],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::Int64)),
            ))
        }

        // String concatenation, or list concatenation when either side is a list
        // (`[1,2] || [3]`, as DuckDB and PostgreSQL; a list beside a scalar is refused).
        sqlparser::ast::BinaryOperator::StringConcat => Ok(list_aware_concat(l, r)),

        // Regex (PostgreSQL ~)
        sqlparser::ast::BinaryOperator::PGRegexMatch => Ok(string_pattern_input(l).str().contains(r, true)),
        sqlparser::ast::BinaryOperator::PGRegexNotMatch => Ok(string_pattern_input(l).str().contains(r, true).not()),
        sqlparser::ast::BinaryOperator::PGRegexIMatch
        | sqlparser::ast::BinaryOperator::PGRegexNotIMatch => {
            let pattern = polars_lazy::dsl::concat_str([lit("(?i)"), r], "", false);
            let matched = string_pattern_input(l).str().contains(pattern, true);
            Ok(if matches!(op, sqlparser::ast::BinaryOperator::PGRegexNotIMatch) {
                matched.not()
            } else {
                matched
            })
        }

        _ => Err(ExpressionError::InvalidOperator(format!("{op}"))),
    }
}

fn is_comparison_operator(op: &sqlparser::ast::BinaryOperator) -> bool {
    matches!(
        op,
        sqlparser::ast::BinaryOperator::Eq
            | sqlparser::ast::BinaryOperator::NotEq
            | sqlparser::ast::BinaryOperator::Lt
            | sqlparser::ast::BinaryOperator::LtEq
            | sqlparser::ast::BinaryOperator::Gt
            | sqlparser::ast::BinaryOperator::GtEq
    )
}

fn temporal_data_type(data_type: &sqlparser::ast::DataType) -> bool {
    matches!(
        data_type,
        sqlparser::ast::DataType::Date
            | sqlparser::ast::DataType::Time(_, _)
            | sqlparser::ast::DataType::Datetime(_)
            | sqlparser::ast::DataType::Timestamp(_, _)
    )
}

fn temporal_expression(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Cast { data_type, .. }
        | sqlparser::ast::Expr::TryCast { data_type, .. }
        | sqlparser::ast::Expr::TypedString { data_type, .. } => temporal_data_type(data_type),
        sqlparser::ast::Expr::Nested(inner) => temporal_expression(inner),
        _ => false,
    }
}

fn non_temporal_literal(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Value(
            sqlparser::ast::Value::Number(_, _)
            | sqlparser::ast::Value::Boolean(_)
            | sqlparser::ast::Value::SingleQuotedString(_)
            | sqlparser::ast::Value::DoubleQuotedString(_),
        ) => true,
        sqlparser::ast::Expr::Nested(inner) => non_temporal_literal(inner),
        sqlparser::ast::Expr::UnaryOp {
            op:
                sqlparser::ast::UnaryOperator::Plus | sqlparser::ast::UnaryOperator::Minus,
            expr,
        } => non_temporal_literal(expr),
        sqlparser::ast::Expr::BinaryOp {
            left,
            op:
                sqlparser::ast::BinaryOperator::Plus
                | sqlparser::ast::BinaryOperator::Minus
                | sqlparser::ast::BinaryOperator::Multiply
                | sqlparser::ast::BinaryOperator::Divide
                | sqlparser::ast::BinaryOperator::Modulo
                | sqlparser::ast::BinaryOperator::StringConcat,
            right,
        } => non_temporal_literal(left) && non_temporal_literal(right),
        sqlparser::ast::Expr::Cast { expr, data_type, .. }
        | sqlparser::ast::Expr::TryCast { expr, data_type, .. }
            if !temporal_data_type(data_type) => non_temporal_literal(expr),
        _ => false,
    }
}

/// Refuse comparing a date/datetime expression with a numeric literal.
///
/// Polars compares the temporal value with the number's representation instead of raising a
/// type error, so `CAST(text AS DATE) = 1` ran and answered a question SQL does not define.
fn reject_temporal_numeric_pair(
    left: &sqlparser::ast::Expr,
    right: &sqlparser::ast::Expr,
) -> Result<()> {
    // A bare string literal is cast to the date's type (see `typed_string_literal`).
    let is_string = |expr: &sqlparser::ast::Expr| {
        matches!(expr, sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(_)))
    };
    if is_string(left) || is_string(right) {
        return Ok(());
    }
    let (temporal, literal) = if temporal_expression(left) && non_temporal_literal(right) {
        (left, right)
    } else if temporal_expression(right) && non_temporal_literal(left) {
        (right, left)
    } else {
        return Ok(());
    };
    Err(ExpressionError::TypeMismatch(format!(
        "cannot compare a date or datetime ({temporal}) with a numeric, boolean, or string literal \
         ({literal}); cast the literal to DATE or DATETIME first"
    )))
}

fn reject_temporal_numeric_comparison(
    op: &sqlparser::ast::BinaryOperator,
    left: &sqlparser::ast::Expr,
    right: &sqlparser::ast::Expr,
) -> Result<()> {
    if is_comparison_operator(op) {
        reject_temporal_numeric_pair(left, right)
    } else {
        Ok(())
    }
}

/// SQL `NOT` over a null value is null.
///
/// Polars' `Expr::not` rejects a `Null` dtype, so `SELECT NOT NULL` failed with
/// `dtype Null not supported in 'not' operation`.
fn sql_not(expr: Expr) -> Expr {
    expr.map(
        |column| {
            let name = column.name().clone();
            if matches!(column.dtype(), DataType::Null) {
                return Ok(BooleanChunked::full_null(name, column.len()).into_column());
            }
            Ok((!column.bool()?).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
    )
}

fn translate_unary_op(
    op: &sqlparser::ast::UnaryOperator,
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if matches!(op, sqlparser::ast::UnaryOperator::Minus) {
        if let Some(value) = crate::adapters::negated_integer_literal(expr, u32::MAX) {
            // Preserve contextual widths, but fix the type when the positive magnitude
            // exceeds BIGINT: otherwise folding can widen its negation to unsigned.
            return Ok(if value == i64::MIN { lit(Scalar::from(value)) } else { lit(value) });
        }
    }
    let e = translate_inner(expr, now_utc)?;
    match op {
        sqlparser::ast::UnaryOperator::Not => Ok(sql_not(e)),
        sqlparser::ast::UnaryOperator::Minus => {
            let e = if negation_is_safe_literal(expr) {
                e
            } else {
                reject_unrepresentable_negation(e)
            };
            // Multiplication supports Int128 operands, where Polars' unary `neg`
            // does not; the guard above rejects the signed minima first.
            Ok(e * lit(-1))
        }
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
    if list.is_empty() {
        // Programmatic ASTs can contain empty lists even though SQL text rejects them.
        // Retain operand binding, evaluation and cardinality instead of replacing it with a literal.
        return Ok(e.map(
            move |column| Ok(Column::new_scalar(
                column.name().clone(),
                Scalar::new(DataType::Boolean, AnyValue::Boolean(negated)),
                column.len(),
            )),
            |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
        ).alias("literal"));
    }

    // Build OR chain: expr = v1 OR expr = v2 OR ...
    let mut in_expr = lit(false);
    for item in list {
        reject_temporal_numeric_pair(expr, item)?;
        let val = match typed_string_literal(item, expr, &e) {
            Some(typed) => typed,
            None => translate_inner(item, now_utc)?,
        };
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
            reject_temporal_numeric_pair(case_expr, cond)?;
            let (case_val, when_val) = typed_operands(case_expr, cond, now_utc)?;
            case_val.eq(when_val)
        } else {
            // Searched CASE: CASE WHEN cond THEN r1. A literal NULL condition has the Null
            // type, which `when` refuses; it is an unknown (never true) Boolean. The
            // FILTER rewrite wraps the condition in parentheses, so unwrap first.
            fn is_null_literal(cond: &sqlparser::ast::Expr) -> bool {
                match cond {
                    sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null) => true,
                    sqlparser::ast::Expr::Nested(inner) => is_null_literal(inner),
                    _ => false,
                }
            }
            if is_null_literal(cond) {
                lit(NULL).cast(DataType::Boolean)
            } else {
                condition_expression(cond, translate_inner(cond, now_utc)?)
            }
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
        sqlparser::ast::Expr::Overlay {
            expr,
            overlay_what,
            overlay_from,
            overlay_for,
        } => translate_overlay_expr(expr, overlay_what, overlay_from, overlay_for, now_utc),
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
    translate_function_math(name, &[translated], false)
}

/// `OVERLAY(text PLACING replacement FROM start [FOR length])`.
fn translate_overlay_expr(
    expr: &sqlparser::ast::Expr,
    overlay_what: &sqlparser::ast::Expr,
    overlay_from: &sqlparser::ast::Expr,
    overlay_for: &Option<Box<sqlparser::ast::Expr>>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let input = translate_inner(expr, now_utc)?;
    let replacement = translate_inner(overlay_what, now_utc)?;
    let start = translate_overlay_bound(overlay_from, OverlayBound::Start, now_utc)? - lit(1_i64);
    let removed = match overlay_for {
        Some(length) => translate_overlay_bound(length, OverlayBound::Length, now_utc)?,
        None => replacement
            .clone()
            .str()
            .len_chars()
            .cast(DataType::Int64),
    };
    // Both offsets are non-negative; bound the addition before it can wrap.
    // The conditional broadcasts a scalar length over grouped start offsets.
    let max_removed = lit(i64::MAX) - start.clone();
    let removed = when(removed.clone().gt(max_removed.clone()))
        .then(max_removed)
        .otherwise(removed);
    let prefix = input
        .clone()
        .str()
        .slice(lit(0_i64), start.clone().cast(DataType::Int64));
    let suffix = input
        .clone()
        .str()
        .slice(start + removed, lit(i64::MAX));
    Ok(polars_lazy::dsl::concat_str(
        [prefix, replacement, suffix],
        "",
        false,
    ))
}

enum OverlayBound {
    Start,
    Length,
}

fn translate_overlay_bound(
    expr: &sqlparser::ast::Expr,
    bound: OverlayBound,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let (minimum, error) = match bound {
        OverlayBound::Start => (1, "OVERLAY start must be positive"),
        OverlayBound::Length => (0, "OVERLAY length must be non-negative"),
    };
    let translated = translate_inner(expr, now_utc)?.cast(DataType::Int64);
    if let Some(value) = crate::adapters::literal_signed_i64(expr) {
        if value < minimum {
            return Err(ExpressionError::UnsupportedOperation(error.into()));
        }
        return Ok(translated);
    }
    Ok(translated.map(
        move |column| {
            if column.i64()?.iter().flatten().any(|value| value < minimum) {
                return Err(PolarsError::ComputeError(error.into()));
            }
            Ok(column)
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
    ))
}

fn translate_substring_expr(
    expr: &sqlparser::ast::Expr,
    substring_from: &Option<Box<sqlparser::ast::Expr>>,
    substring_for: &Option<Box<sqlparser::ast::Expr>>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let input = translate_inner(expr, now_utc)?;
    let start = match substring_from {
        Some(start) => translate_inner(start, now_utc)?,
        None => lit(1_i64),
    };
    let len_chars = substring_for.as_ref()
        .map(|length| translate_inner(length, now_utc))
        .transpose()?;
    Ok(sql_substring(input, start, len_chars))
}

fn sql_substring(input: Expr, start: Expr, length: Option<Expr>) -> Expr {
    // DuckDB counts a start of 0 as "one before the first character", and a negative
    // length as the characters immediately *before* the start. Convert both to a
    // zero-based [lo, hi) character range: `b = start >= 0 ? start - 1 : len + start`.
    let mut null_arg = input.clone().is_null().or(start.clone().is_null());
    if let Some(length) = &length {
        null_arg = null_arg.or(length.clone().is_null());
    }
    let characters = input.clone().str().len_chars().cast(DataType::Int64);
    let base = when(start.clone().gt(lit(-1_i64)))
        .then(start.clone() - lit(1_i64))
        .otherwise(characters.clone() + start.clone());
    let (lo, count) = match length {
        None => {
            let lo = base.clone().clip_min(lit(0_i64));
            let count = (characters.clone() - lo.clone()).clip_min(lit(0_i64));
            (lo, count)
        }
        Some(length) => {
            let length = length.map(
                |column| {
                    if column.dtype().is_integer() {
                        Ok(column)
                    } else if column.dtype() == &DataType::Null {
                        column.cast(&DataType::Int64)
                    } else {
                        Err(polars_err!(SchemaMismatch: "SUBSTRING length must be an integer or NULL"))
                    }
                },
                |_, field| {
                    let dtype = field.dtype().clone().materialize_unknown(false)?;
                    if !dtype.is_integer() && dtype != DataType::Null {
                        return Err(polars_err!(SchemaMismatch: "SUBSTRING length must be an integer or NULL"));
                    }
                    Ok(Field::new(field.name().clone(), DataType::Int64))
                },
            );
            let negative = length.clone().lt(lit(0_i64));
            let lo_negative = (base.clone() + length.clone()).clip_min(lit(0_i64));
            let hi_negative = base.clone().clip_min(lit(0_i64));
            let count_negative = (hi_negative - lo_negative.clone()).clip_min(lit(0_i64));
            let lo_positive = base.clone().clip_min(lit(0_i64));
            let hi_positive = when((base.clone() + length.clone()).gt(characters.clone()))
                .then(characters.clone())
                .otherwise(base.clone() + length.clone())
                .clip_min(lit(0_i64));
            let count_positive = (hi_positive - lo_positive.clone()).clip_min(lit(0_i64));
            (
                when(negative.clone()).then(lo_negative).otherwise(lo_positive),
                when(negative).then(count_negative).otherwise(count_positive),
            )
        }
    };
    let sliced = input.clone().str().slice(lo, count);
    when(null_arg)
        .then(lit(NULL).cast(DataType::String))
        .otherwise(sliced)
}

fn translate_trim_expr(
    expr: &sqlparser::ast::Expr,
    trim_where: &Option<sqlparser::ast::TrimWhereField>,
    trim_what: &Option<Box<sqlparser::ast::Expr>>,
    trim_characters: &Option<Vec<sqlparser::ast::Expr>>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let input = translate_inner(expr, now_utc)?;
    let trim_chars = if let Some(what) = trim_what {
        Some(translate_inner(what, now_utc)?)
    } else if let Some(characters) = trim_characters {
        match characters.as_slice() {
            [only] => Some(translate_inner(only, now_utc)?),
            _ => {
                return Err(unsupported_feature(UnsupportedFeature {
                    function_name: "TRIM",
                    detail: "TRIM accepts one custom character set",
                }))
            }
        }
    } else {
        None
    };
    Ok(trim_string(input, trim_chars, trim_where.as_ref()))
}

/// Omitted characters mean space; explicit NULL character sets propagate NULL.
fn trim_string(
    input: Expr,
    characters: Option<Expr>,
    direction: Option<&sqlparser::ast::TrimWhereField>,
) -> Expr {
    let input = string_pattern_input(input);
    let null_characters = characters.as_ref().map(|value| value.clone().is_null());
    let characters = characters.map(string_pattern_input).unwrap_or_else(|| lit(" "));
    let trimmed = match direction {
        None | Some(sqlparser::ast::TrimWhereField::Both) => input.str().strip_chars(characters),
        Some(sqlparser::ast::TrimWhereField::Leading) => input.str().strip_chars_start(characters),
        Some(sqlparser::ast::TrimWhereField::Trailing) => input.str().strip_chars_end(characters),
    };
    match null_characters {
        Some(is_null) => when(is_null).then(lit(NULL).cast(DataType::String)).otherwise(trimmed),
        None => trimmed,
    }
}

/// `value + INTERVAL`, `INTERVAL + value`, or `value - INTERVAL` as `offset_by`, so
/// months and years follow the calendar (`2024-01-31 + INTERVAL '1 month'` is
/// `2024-02-29`). `None` when neither operand is an interval.
fn interval_shift(
    left: &sqlparser::ast::Expr,
    op: &sqlparser::ast::BinaryOperator,
    right: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Option<Expr>> {
    use sqlparser::ast::{BinaryOperator, Expr as Ast};
    let (value, interval, negate) = match (left, op, right) {
        (value, BinaryOperator::Plus, Ast::Interval(interval)) => (value, interval, false),
        (Ast::Interval(interval), BinaryOperator::Plus, value) => (value, interval, false),
        (value, BinaryOperator::Minus, Ast::Interval(interval)) => (value, interval, true),
        _ => return Ok(None),
    };
    let duration = interval_duration(interval)?;
    if is_static_time_expression(value) {
        // A TIME has no date; DuckDB shifts it as a time of day and wraps modulo 24h.
        // Whole-day/month/year amounts contribute nothing to the clock.
        let offset = interval_clock_micros(&duration) * if negate { -1 } else { 1 };
        return Ok(Some(shift_time_of_day(translate_inner(value, now_utc)?, offset)));
    }
    let duration = if negate { format!("-{duration}") } else { duration };
    // A DATE has no time of day; reading it as midnight makes interval shifts produce a
    // TIMESTAMP, as DuckDB does, and avoids dropping sub-day amounts.
    let value = translate_inner(value, now_utc)?
        .cast(DataType::Datetime(TimeUnit::Microseconds, None));
    Ok(Some(value.dt().offset_by(lit(duration))))
}

/// A `TIME` value written directly (`TIME '10:00:00'`) or produced by an explicit cast.
fn is_static_time_expression(expr: &sqlparser::ast::Expr) -> bool {
    use sqlparser::ast::DataType;
    match expr {
        sqlparser::ast::Expr::TypedString { data_type, .. } => matches!(data_type, DataType::Time(_, _)),
        sqlparser::ast::Expr::Cast { data_type, .. } => matches!(data_type, DataType::Time(_, _)),
        sqlparser::ast::Expr::Nested(inner) => is_static_time_expression(inner),
        _ => false,
    }
}

/// Microseconds contributed to a time of day: the hour, minute and second amounts, with
/// the leading sign of the Polars duration string. Days and calendar units are ignored.
fn interval_clock_micros(duration: &str) -> i64 {
    let (negative, duration) = match duration.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, duration),
    };
    let bytes = duration.as_bytes();
    let mut index = 0;
    let mut digits = String::new();
    let mut micros: i64 = 0;
    while index < bytes.len() {
        let character = bytes[index] as char;
        if character.is_ascii_digit() {
            digits.push(character);
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index] as char).is_ascii_alphabetic() {
            index += 1;
        }
        let amount: i64 = digits.parse().unwrap_or(0);
        digits.clear();
        let increment = match &duration[start..index] {
            "h" => amount.saturating_mul(3_600_000_000),
            "m" => amount.saturating_mul(60_000_000),
            "s" => amount.saturating_mul(1_000_000),
            "ms" => amount.saturating_mul(1_000),
            "us" => amount,
            "ns" => amount / 1_000,
            _ => 0,
        };
        micros = micros.saturating_add(increment);
    }
    if negative { -micros } else { micros }
}

/// Shift a TIME value by microseconds and wrap it into one day.
fn shift_time_of_day(value: Expr, offset_micros: i64) -> Expr {
    const DAY_NANOS: i64 = 86_400_000_000_000;
    let offset_nanos = offset_micros.saturating_mul(1_000);
    value.map(
        move |column| {
            let nanos = column.cast(&DataType::Int64)?.i64()?.clone();
            let shifted = Int64Chunked::from_iter_options(
                column.name().clone(),
                nanos.iter().map(|value| value.map(|value| (value.saturating_add(offset_nanos)).rem_euclid(DAY_NANOS))),
            );
            Ok(shifted.cast(&DataType::Time)?.into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Time)),
    )
}

/// Pure: a SQL `INTERVAL` as a Polars duration string (`'1 month 2 days'` -> `1mo2d`,
/// `INTERVAL 3 HOUR` -> `3h`). Whole numbers only; `HOUR TO MINUTE` ranges are refused.
fn interval_duration(interval: &sqlparser::ast::Interval) -> Result<String> {
    use sqlparser::ast::{DateTimeField, Expr as Ast, Value};
    let refuse = |detail: &str| ExpressionError::UnsupportedOperation(format!("INTERVAL {}: {detail}", interval.value));
    if interval.last_field.is_some() {
        return Err(refuse("ranges such as HOUR TO MINUTE are not supported"));
    }
    let text = match interval.value.as_ref() {
        Ast::Value(Value::SingleQuotedString(text)) => text.clone(),
        Ast::Value(Value::Number(number, _)) => number.clone(),
        _ => return Err(refuse("the amount must be a literal")),
    };
    let unit_code = |unit: &str| -> Option<&'static str> {
        Some(match unit.to_ascii_lowercase().as_str() {
            "year" | "years" | "yr" | "y" => "y",
            "month" | "months" | "mon" => "mo",
            "week" | "weeks" | "w" => "w",
            "day" | "days" | "d" => "d",
            "hour" | "hours" | "hr" | "h" => "h",
            "minute" | "minutes" | "min" | "m" => "m",
            "second" | "seconds" | "sec" | "s" => "s",
            "millisecond" | "milliseconds" | "msec" | "ms" => "ms",
            "microsecond" | "microseconds" | "usec" | "us" => "us",
            "nanosecond" | "nanoseconds" | "ns" => "ns",
            _ => return None,
        })
    };
    let leading = interval.leading_field.as_ref().map(|field| match field {
        DateTimeField::Year => Ok("y"),
        DateTimeField::Month => Ok("mo"),
        DateTimeField::Week => Ok("w"),
        DateTimeField::Day => Ok("d"),
        DateTimeField::Hour => Ok("h"),
        DateTimeField::Minute => Ok("m"),
        DateTimeField::Second => Ok("s"),
        DateTimeField::Millisecond | DateTimeField::Milliseconds => Ok("ms"),
        DateTimeField::Microsecond | DateTimeField::Microseconds => Ok("us"),
        DateTimeField::Nanosecond | DateTimeField::Nanoseconds => Ok("ns"),
        _ => Err(refuse("unsupported unit")),
    });
    let mut duration = String::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    match leading {
        // `INTERVAL '3' MONTH` / `INTERVAL 3 MONTH`: one amount of the given unit.
        Some(unit) => {
            let [amount] = words.as_slice() else { return Err(refuse("expected one amount")) };
            let amount: i64 = amount.parse().map_err(|_| refuse("the amount must be a whole number"))?;
            duration.push_str(&format!("{amount}{}", unit?));
        }
        // `INTERVAL '1 month 2 days'`: amount/unit pairs.
        None => {
            if words.is_empty() || words.len() % 2 != 0 {
                return Err(refuse("expected amount/unit pairs such as '1 month 2 days'"));
            }
            for pair in words.chunks(2) {
                let amount: i64 = pair[0].parse().map_err(|_| refuse("amounts must be whole numbers"))?;
                let unit = unit_code(pair[1]).ok_or_else(|| refuse("unknown unit"))?;
                if amount < 0 {
                    return Err(refuse("negative amounts are not supported; subtract the interval instead"));
                }
                duration.push_str(&format!("{amount}{unit}"));
            }
        }
    }
    Ok(duration)
}

/// A bare string literal compared with a non-literal operand: against a DATE or
/// TIMESTAMP operand (decided at run time) it is parsed as one, so `date_col =
/// '2024-01-15'` compares dates and an unparseable text fails the query; against any
/// other type it stays text. `None` when the literal is not a bare string.
fn typed_string_literal(
    literal: &sqlparser::ast::Expr,
    other_ast: &sqlparser::ast::Expr,
    other: &Expr,
) -> Option<Expr> {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) = literal else {
        return None;
    };
    if matches!(other_ast, sqlparser::ast::Expr::Value(_)) {
        return None;
    }
    let text = text.clone();
    // Read the other operand's type at run time and convert the text to it once; the
    // result is broadcast, so the other operand's values are never read here.
    Some(other.clone().map(
        move |column| {
            let name = column.name().clone();
            let dtype = column.dtype().clone();
            let invalid = |kind: &str| {
                polars_err!(ComputeError: "'{text}' is not a valid {kind} to compare with a {dtype} value")
            };
            let typed = match &dtype {
                DataType::Date => {
                    let date = chrono::NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").map_err(|_| invalid("date (YYYY-MM-DD)"))?;
                    let days = date.signed_duration_since(chrono::NaiveDate::default()).num_days();
                    let days = i32::try_from(days).map_err(|_| invalid("date"))?;
                    Series::new(name.clone(), [days]).cast(&DataType::Date)?
                }
                DataType::Datetime(unit, _) => {
                    let trimmed = text.trim();
                    let moment = ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M"]
                        .iter()
                        .find_map(|layout| chrono::NaiveDateTime::parse_from_str(trimmed, layout).ok())
                        .or_else(|| {
                            chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").ok().and_then(|day| day.and_hms_opt(0, 0, 0))
                        })
                        .ok_or_else(|| invalid("timestamp (YYYY-MM-DD[ HH:MM:SS])"))?
                        .and_utc();
                    let ticks = match unit {
                        TimeUnit::Milliseconds => Some(moment.timestamp_millis()),
                        TimeUnit::Microseconds => Some(moment.timestamp_micros()),
                        TimeUnit::Nanoseconds => moment.timestamp_nanos_opt(),
                    }
                    .ok_or_else(|| invalid("timestamp"))?;
                    Series::new(name.clone(), [ticks]).cast(&dtype)?
                }
                // `int_col = '10'`: the text reads as the column's number type, as in
                // PostgreSQL and DuckDB; text that is not such a number is refused.
                numeric if numeric.is_primitive_numeric() => Series::new(name.clone(), [text.trim()])
                    .strict_cast(numeric)
                    .map_err(|_| invalid("number"))?,
                // Other types keep the text, so their comparison rules are unchanged.
                _ => {
                    let text = Scalar::new(DataType::String, AnyValue::StringOwned(text.as_str().into()));
                    return Ok(Column::new_scalar(name, text, column.len()));
                }
            };
            let value = typed.get(0)?.into_static();
            Ok(Column::new_scalar(name, Scalar::new(dtype, value), column.len()))
        },
        |_, field| {
            Ok(if field.dtype().is_primitive_numeric()
                || (field.dtype().is_temporal() && !matches!(field.dtype(), DataType::Duration(_) | DataType::Time))
            {
                field.clone()
            } else {
                Field::new(field.name().clone(), DataType::String)
            })
        },
    ))
}

/// Both comparison operands, with a bare string literal on either side given the other
/// side's date type (see `typed_string_literal`).
fn typed_operands(
    left: &sqlparser::ast::Expr,
    right: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<(Expr, Expr)> {
    let l = translate_inner(left, now_utc)?;
    let r = translate_inner(right, now_utc)?;
    let typed_right = typed_string_literal(right, left, &l).unwrap_or(r);
    let typed_left = typed_string_literal(left, right, &typed_right).unwrap_or(l);
    Ok((typed_left, typed_right))
}

/// An integer literal added to or subtracted from a non-literal operand: a duration of
/// that many days when the operand is a DATE at run time, otherwise the integer itself.
fn day_count_literal(
    literal: &sqlparser::ast::Expr,
    other_ast: &sqlparser::ast::Expr,
    other: &Expr,
) -> Option<Expr> {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = literal else {
        return None;
    };
    let count: i64 = text.parse().ok()?;
    if matches!(other_ast, sqlparser::ast::Expr::Value(_)) {
        return None;
    }
    Some(other.clone().map(
        move |column| {
            let name = column.name().clone();
            let scalar = if column.dtype() == &DataType::Date {
                let millis = count.checked_mul(86_400_000).ok_or_else(|| polars_err!(ComputeError: "{count} days is too large a date offset"))?;
                Scalar::new(DataType::Duration(TimeUnit::Milliseconds), AnyValue::Duration(millis, TimeUnit::Milliseconds))
            } else {
                // Like an untyped integer literal: take a numeric operand's own type when
                // the value fits, so `int32_col - 1` stays Int32.
                let dtype = literal_numeric_type(column.dtype(), count);
                let value = AnyValue::Int64(count).strict_cast(&dtype).map(AnyValue::into_static).unwrap_or(AnyValue::Int64(count));
                Scalar::new(value.dtype(), value)
            };
            Ok(Column::new_scalar(name, scalar, column.len()))
        },
        move |_, field| {
            Ok(Field::new(
                field.name().clone(),
                if field.dtype() == &DataType::Date {
                    DataType::Duration(TimeUnit::Milliseconds)
                } else {
                    literal_numeric_type(field.dtype(), count)
                },
            ))
        },
    ))
}

/// The type an integer literal takes beside a numeric operand: the operand's type when
/// the literal fits it, otherwise Int64.
fn literal_numeric_type(operand: &DataType, value: i64) -> DataType {
    if !operand.is_primitive_numeric() {
        return DataType::Int64;
    }
    let fits = AnyValue::Int64(value).strict_cast(operand).is_some_and(|cast| !cast.is_null());
    if fits { operand.clone() } else { DataType::Int64 }
}



/// Polars divides a float array by a scalar as `x * (1 / d)`, which is up to one ulp
/// off: `7.0 / 3` gives 2.333333333333333, not the correctly rounded 2.3333333333333335
/// that IEEE division, PostgreSQL, and DuckDB return. When the quotient is a float
/// column over a scalar divisor, recompute it with true division; other results pass
/// through unchanged.
fn correctly_rounded_scalar_division(quotient: Expr, dividend: Expr, divisor: Expr) -> Expr {
    quotient.map_many(
        |columns| {
            let (quotient, dividend, divisor) = (&columns[0], &columns[1], &columns[2]);
            if quotient.dtype() != &DataType::Float64 || divisor.len() != 1 || dividend.len() <= 1 {
                return Ok(quotient.clone());
            }
            let Some(divisor) = divisor.cast(&DataType::Float64)?.f64()?.get(0) else {
                return Ok(quotient.clone());
            };
            let dividend = dividend.cast(&DataType::Float64)?;
            let mut exact = dividend.f64()?.apply_values(|value| value / divisor);
            exact.rename(quotient.name().clone());
            Ok(exact.into_column())
        },
        &[dividend, divisor],
        |_, fields| materialized_output_field(&fields[0]),
    )
}

/// `date - date` is the whole number of days between them, as in PostgreSQL and DuckDB;
/// Polars returns a Duration that cannot even be written as text. Other operand types
/// pass `difference` through unchanged (a timestamp difference stays an interval).
fn date_difference_in_days(left: Expr, right: Expr, difference: Expr) -> Expr {
    left.map_many(
        |columns| {
            if columns[0].dtype() == &DataType::Date && columns[1].dtype() == &DataType::Date {
                let days = |column: &Column| column.cast(&DataType::Int64);
                return days(&columns[0])? - days(&columns[1])?;
            }
            Ok(columns[2].clone())
        },
        &[right, difference],
        |_, fields| {
            Ok(if fields[0].dtype() == &DataType::Date && fields[1].dtype() == &DataType::Date {
                Field::new(fields[0].name().clone(), DataType::Int64)
            } else {
                fields[2].clone()
            })
        },
    )
}
