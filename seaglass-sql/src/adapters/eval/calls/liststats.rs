// Pure list comparison, median, metric, and statistical aggregate helpers.

fn list_extreme_prefers_right(left: &AdapterValue, right: &AdapterValue, is_minimum: bool) -> bool {
    if matches!(left, AdapterValue::Float(value) if value.is_nan()) {
        return !matches!(right, AdapterValue::Float(value) if value.is_nan());
    }
    if matches!(right, AdapterValue::Float(value) if value.is_nan()) {
        return false;
    }
    let order = adapter_value_order(left, right);
    (is_minimum && order.is_gt()) || (!is_minimum && order.is_lt())
}

fn list_float_order(left: &f64, right: &f64) -> std::cmp::Ordering {
    left.is_nan()
        .cmp(&right.is_nan())
        .then_with(|| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal))
}

fn list_median(numbers: &mut [f64]) -> Option<f64> {
    if numbers.is_empty() {
        return None;
    }
    let mid_idx = numbers.len() / 2;
    let is_even = numbers.len() % 2 == 0;
    let (lower, middle, _) = numbers.select_nth_unstable_by(mid_idx, list_float_order);
    Some(if is_even {
        f64::midpoint(lower.iter().copied().max_by(list_float_order)?, *middle)
    } else {
        *middle
    })
}

/// Numeric conversion shared by list metric functions.
fn list_metric_number(value: &AdapterValue, side: &str) -> Result<f64> {
    match value {
        AdapterValue::Integer(num) => Ok(*num as f64),
        AdapterValue::Unsigned(num) => Ok(*num as f64),
        AdapterValue::Unsigned128(num) => Ok(*num as f64),
        AdapterValue::Float(num) => Ok(*num),
        AdapterValue::Boolean(is_true) => Ok(if *is_true { 1.0 } else { 0.0 }),
        AdapterValue::String(text) => text.trim().parse::<f64>().map_err(|_| {
            ExpressionError::TypeMismatch("list metric values must be numeric".to_string())
        }),
        AdapterValue::Null => Err(ExpressionError::EvaluationError(format!(
            "list metric: {side} argument can not contain NULL values"
        ))),
        AdapterValue::Date(_)
        | AdapterValue::DateTime(_)
        | AdapterValue::Time(_)
        | AdapterValue::List(_)
        | AdapterValue::Struct(_) => Err(ExpressionError::TypeMismatch(
            "list metric values must be numeric".to_string(),
        )),
    }
}

/// Promote a selected list element to Float64 when the list mixes integers and floats.
fn promote_list_selection(values: &[AdapterValue], selected: AdapterValue) -> AdapterValue {
    if let AdapterValue::Integer(number) = selected {
        if values
            .iter()
            .any(|value| matches!(value, AdapterValue::Float(_)))
        {
            return AdapterValue::Float(number as f64);
        }
    }
    selected
}

/// List set operations use native NaN equality and numeric promotion.
fn list_values_equal(left: &AdapterValue, right: &AdapterValue) -> Result<bool> {
    if matches!((left, right), (AdapterValue::Float(l), AdapterValue::Float(r)) if l.is_nan() && r.is_nan())
    {
        return Ok(true);
    }
    let is_numeric = matches!(left, AdapterValue::Integer(_) | AdapterValue::Float(_))
        && matches!(right, AdapterValue::Integer(_) | AdapterValue::Float(_));
    if is_numeric {
        ValidationEvaluator::values_equal(left, right)
    } else {
        Ok(left == right)
    }
}

fn list_aggregate_stats(values: &[AdapterValue], lowered_name: &str) -> Result<AdapterValue> {
    debug_assert_ne!(lowered_name.len(), 0);
    let non_null = values
        .iter()
        .filter(|value| !matches!(value, AdapterValue::Null));
    match lowered_name {
        "mode" => {
            let mut best: Option<(&AdapterValue, usize)> = None;
            for value in non_null.clone() {
                let match_count = non_null
                    .clone()
                    .filter(|other| list_values_equal(value, other).unwrap_or(false))
                    .count();
                if best.is_none_or(|(_, best_count)| match_count > best_count) {
                    best = Some((value, match_count));
                }
            }
            debug_assert!(best.is_none_or(|(_, count)| count <= values.len()));
            Ok(best.map_or(AdapterValue::Null, |(value, _)| {
                promote_list_selection(values, value.clone())
            }))
        }
        "avg" | "mean" => {
            let mut count: usize = 0;
            let sum = non_null
                .map(|value| {
                    count = count.saturating_add(1);
                    list_metric_number(value, "list")
                })
                .sum::<Result<f64>>()?;
            debug_assert!(count <= values.len());
            Ok(if count == 0 {
                AdapterValue::Null
            } else {
                AdapterValue::Float(sum / count as f64)
            })
        }
        "sum" => list_aggregate_sum(values),
        "stddev" | "stddev_samp" | "variance" | "var_samp" | "stddev_pop" | "var_pop" => {
            list_aggregate_variance(values, lowered_name)
        }
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "LIST_AGGREGATE aggregate '{lowered_name}' is not supported"
        ))),
    }
}

fn list_aggregate_sum(values: &[AdapterValue]) -> Result<AdapterValue> {
    let mut non_null = values
        .iter()
        .filter(|value| !matches!(value, AdapterValue::Null))
        .peekable();
    if non_null.peek().is_none() {
        return Ok(AdapterValue::Null);
    }
    debug_assert_ne!(values.len(), 0);
    if values
        .iter()
        .filter(|value| !matches!(value, AdapterValue::Null))
        .all(|value| matches!(value, AdapterValue::Integer(_)))
    {
        let mut total: i128 = 0;
        for value in non_null {
            if let AdapterValue::Integer(num) = value {
                total = total.checked_add(i128::from(*num)).ok_or_else(|| {
                    ExpressionError::EvaluationError(
                        "LIST_AGGREGATE sum overflowed the 64-bit integer range".to_string(),
                    )
                })?;
            }
        }
        debug_assert!(values.iter().any(|v| matches!(v, AdapterValue::Integer(_))));
        return i64::try_from(total)
            .map(AdapterValue::Integer)
            .map_err(|_| {
                ExpressionError::EvaluationError(
                    "LIST_AGGREGATE sum overflowed the 64-bit integer range".to_string(),
                )
            });
    }
    let sum = non_null
        .map(|value| list_metric_number(value, "list"))
        .sum::<Result<f64>>()?;
    debug_assert!(values.iter().any(|v| !matches!(v, AdapterValue::Null)));
    Ok(AdapterValue::Float(sum))
}

fn list_aggregate_variance(values: &[AdapterValue], lowered_name: &str) -> Result<AdapterValue> {
    let mut sum = -0.0_f64;
    let numbers = values
        .iter()
        .filter(|value| !matches!(value, AdapterValue::Null))
        .map(|value| {
            let num = list_metric_number(value, "list")?;
            sum += num;
            Ok(num)
        })
        .collect::<Result<Vec<f64>>>()?;
    let is_population = lowered_name == "var_pop" || lowered_name == "stddev_pop";
    let min_samples = if is_population { 1 } else { 2 };
    if numbers.len() < min_samples {
        return Ok(AdapterValue::Null);
    }
    let mean = sum / numbers.len() as f64;
    let divisor = if is_population {
        numbers.len()
    } else {
        numbers.len().saturating_sub(1)
    } as f64;
    let variance = numbers
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / divisor;
    debug_assert!(divisor > 0.0);
    debug_assert!(numbers.len() >= min_samples);
    Ok(AdapterValue::Float(
        if matches!(lowered_name, "variance" | "var_samp" | "var_pop") {
            variance
        } else {
            variance.sqrt()
        },
    ))
}
