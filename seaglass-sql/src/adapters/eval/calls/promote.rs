// Pure Polars-compatible supertype promotion for COALESCE and CASE expressions.

/// Literal conditional branches can be eliminated; eager inputs must all satisfy bounds.
enum PromotionScope {
    SelectedValue,
    AllValues,
}

const MAX_SIGNED_I64_AS_U64: u64 = 9_223_372_036_854_775_807;

/// Promote a selected value into the common unsigned width of a COALESCE/CASE set.
fn promote_unsigned_value(selected: AdapterValue, is_wide: bool) -> Result<AdapterValue> {
    if matches!(selected, AdapterValue::Null) {
        return Ok(AdapterValue::Null);
    }
    if is_wide {
        if let AdapterValue::Unsigned(value) = selected {
            return Ok(AdapterValue::Unsigned128(u128::from(value)));
        }
        if let AdapterValue::Unsigned128(value) = selected {
            return Ok(AdapterValue::Unsigned128(value));
        }
        if let AdapterValue::Integer(value) = selected {
            if value >= 0 {
                debug_assert!(value >= 0);
                return u128::try_from(value)
                    .map(AdapterValue::Unsigned128)
                    .map_err(|_| {
                        ExpressionError::TypeMismatch(
                            "cannot promote this value to UHUGEINT".to_string(),
                        )
                    });
            }
        }
        if let AdapterValue::Boolean(is_true) = selected {
            return Ok(AdapterValue::Unsigned128(u128::from(is_true)));
        }
        debug_assert!(is_wide);
        return Err(ExpressionError::TypeMismatch(
            "cannot promote this value to UHUGEINT".to_string(),
        ));
    }
    if let AdapterValue::Unsigned(value) = selected {
        return Ok(AdapterValue::Unsigned(value));
    }
    if let AdapterValue::Integer(value) = selected {
        if value >= 0 {
            debug_assert!(value >= 0);
            return u64::try_from(value)
                .map(AdapterValue::Unsigned)
                .map_err(|_| {
                    ExpressionError::TypeMismatch(
                        "cannot promote this value to UBIGINT".to_string(),
                    )
                });
        }
    }
    if let AdapterValue::Boolean(is_true) = selected {
        return Ok(AdapterValue::Unsigned(u64::from(is_true)));
    }
    debug_assert!(!is_wide);
    Err(ExpressionError::TypeMismatch(
        "cannot promote this value to UBIGINT".to_string(),
    ))
}

fn promote_numeric_family(values: &[AdapterValue], selected: AdapterValue) -> Result<AdapterValue> {
    debug_assert_ne!(values.len(), 0);
    if values
        .iter()
        .any(|value| matches!(value, AdapterValue::Float(_)))
    {
        return cast_adapter_value(selected, &sqlparser::ast::DataType::Double);
    }
    let has_unsigned = values.iter().any(|value| {
        matches!(
            value,
            AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_)
        )
    });
    if has_unsigned {
        let is_wide = values
            .iter()
            .any(|value| matches!(value, AdapterValue::Unsigned128(_)));
        return promote_unsigned_value(selected, is_wide);
    }
    if values
        .iter()
        .any(|value| matches!(value, AdapterValue::Integer(_)))
    {
        return cast_adapter_value(selected, &sqlparser::ast::DataType::Int(None));
    }
    debug_assert!(!has_unsigned);
    Ok(selected)
}

fn promote_temporal_family(
    values: &[AdapterValue],
    selected: AdapterValue,
) -> Result<AdapterValue> {
    debug_assert_ne!(values.len(), 0);
    let has_time = values
        .iter()
        .any(|value| matches!(value, AdapterValue::Time(_)));
    let has_date_like = values
        .iter()
        .any(|value| matches!(value, AdapterValue::Date(_) | AdapterValue::DateTime(_)));
    if has_time && has_date_like {
        return Err(ExpressionError::TypeMismatch(
            "cannot determine a common type for these temporal values".to_string(),
        ));
    }
    let target = if values
        .iter()
        .any(|value| matches!(value, AdapterValue::DateTime(_)))
    {
        sqlparser::ast::DataType::Datetime(None)
    } else if has_time {
        sqlparser::ast::DataType::Time(None, sqlparser::ast::TimezoneInfo::None)
    } else {
        sqlparser::ast::DataType::Date
    };
    debug_assert!(!(has_time && has_date_like));
    cast_adapter_value(selected, &target)
}

fn promote_temporal_numeric_family(
    values: &[AdapterValue],
    selected: AdapterValue,
    scope: PromotionScope,
) -> Result<AdapterValue> {
    debug_assert_ne!(values.len(), 0);
    let is_float_target = values
        .iter()
        .any(|value| matches!(value, AdapterValue::Float(_)));
    let target = if is_float_target {
        sqlparser::ast::DataType::Double
    } else {
        sqlparser::ast::DataType::Int(None)
    };
    if !is_float_target {
        let checked = if matches!(scope, PromotionScope::SelectedValue) {
            std::slice::from_ref(&selected)
        } else {
            values
        };
        if checked.iter().any(
            |value| matches!(value, AdapterValue::Unsigned(num) if *num > MAX_SIGNED_I64_AS_U64),
        ) {
            return Err(ExpressionError::EvaluationError(
                "temporal/numeric common-type conversion exceeds the signed 64-bit integer range"
                    .to_string(),
            ));
        }
    }
    debug_assert!(is_float_target || matches!(target, sqlparser::ast::DataType::Int(None)));
    cast_adapter_value(selected, &target)
}

fn is_numeric_promotion_value(value: &AdapterValue) -> bool {
    matches!(
        value,
        AdapterValue::Null
            | AdapterValue::Integer(_)
            | AdapterValue::Unsigned(_)
            | AdapterValue::Unsigned128(_)
            | AdapterValue::Float(_)
            | AdapterValue::Boolean(_)
    )
}

fn is_temporal_promotion_value(value: &AdapterValue) -> bool {
    matches!(
        value,
        AdapterValue::Null
            | AdapterValue::Date(_)
            | AdapterValue::DateTime(_)
            | AdapterValue::Time(_)
    )
}

fn is_time_numeric_promotion_set(values: &[AdapterValue]) -> bool {
    values
        .iter()
        .any(|value| matches!(value, AdapterValue::Time(_)))
        && values.iter().all(|value| {
            matches!(
                value,
                AdapterValue::Null
                    | AdapterValue::Time(_)
                    | AdapterValue::Integer(_)
                    | AdapterValue::Unsigned(_)
                    | AdapterValue::Unsigned128(_)
                    | AdapterValue::Float(_)
            )
        })
}

fn is_temporal_numeric_promotion_value(value: &AdapterValue) -> bool {
    matches!(
        value,
        AdapterValue::Null
            | AdapterValue::Date(_)
            | AdapterValue::DateTime(_)
            | AdapterValue::Integer(_)
            | AdapterValue::Unsigned(_)
            | AdapterValue::Float(_)
    )
}

/// Model Polars supertypes for `COALESCE` and `CASE`.
fn promote_value_to_common_type(
    values: &[AdapterValue],
    selected: AdapterValue,
    scope: PromotionScope,
) -> Result<AdapterValue> {
    debug_assert_ne!(values.len(), 0);
    if values
        .iter()
        .any(|value| matches!(value, AdapterValue::String(_)))
    {
        if let AdapterValue::Time(text) = &selected {
            let time = parse_validation_time(text).ok_or_else(|| {
                ExpressionError::EvaluationError(format!("could not parse time '{text}'"))
            })?;
            return Ok(AdapterValue::String(time.format("%H:%M:%S").to_string()));
        }
        return cast_adapter_value(selected, &sqlparser::ast::DataType::Text);
    }
    if values.iter().all(is_numeric_promotion_value) {
        return promote_numeric_family(values, selected);
    }
    if values.iter().all(is_temporal_promotion_value) {
        return promote_temporal_family(values, selected);
    }
    if is_time_numeric_promotion_set(values) {
        let target = if values
            .iter()
            .any(|value| matches!(value, AdapterValue::Float(_)))
        {
            sqlparser::ast::DataType::Double
        } else {
            sqlparser::ast::DataType::BigInt(None)
        };
        return cast_adapter_value(selected, &target);
    }
    if values.iter().all(is_temporal_numeric_promotion_value) {
        return promote_temporal_numeric_family(values, selected, scope);
    }
    let is_all_lists = values
        .iter()
        .all(|value| matches!(value, AdapterValue::Null | AdapterValue::List(_)));
    debug_assert!(!values.iter().all(is_numeric_promotion_value));
    if is_all_lists {
        return Ok(selected);
    }
    Err(ExpressionError::TypeMismatch(
        "cannot determine a common type for these values".to_string(),
    ))
}
