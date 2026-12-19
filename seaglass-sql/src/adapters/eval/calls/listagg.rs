// Pure LIST_AGGREGATE dispatch and reduction helpers.

fn list_aggregate_extreme(values: &[AdapterValue], is_minimum: bool) -> Result<AdapterValue> {
    let mut selected = None;
    let mut has_float = false;
    for value in values {
        has_float |= matches!(value, AdapterValue::Float(_));
        if matches!(value, AdapterValue::List(_)) {
            return Err(ExpressionError::TypeMismatch(
                "LIST_AGGREGATE min/max does not support list values".to_string(),
            ));
        }
        if matches!(value, AdapterValue::Null) {
            continue;
        }
        if selected.is_none_or(|current| list_extreme_prefers_right(current, value, is_minimum)) {
            selected = Some(value);
        }
    }
    debug_assert!(selected.is_none() || !values.is_empty());
    let chosen = selected.cloned().unwrap_or(AdapterValue::Null);
    debug_assert!(!matches!(chosen, AdapterValue::List(_)));
    Ok(match chosen {
        AdapterValue::Integer(number) if has_float => AdapterValue::Float(number as f64),
        other => other,
    })
}

fn list_aggregate_bool_or_count_if(values: &[AdapterValue], mode: &str) -> Result<AdapterValue> {
    let is_count_if = mode == "count_if";
    let is_conjunction = mode == "bool_and";
    let mut true_count: i64 = 0;
    let mut is_bool_result = is_conjunction;
    let mut has_value = false;
    for value in values
        .iter()
        .filter(|value| !matches!(value, AdapterValue::Null))
    {
        has_value = true;
        let is_truthy = match value {
            AdapterValue::Boolean(is_true) => *is_true,
            AdapterValue::Integer(num) => *num != 0,
            AdapterValue::Float(num) => *num != 0.0,
            _ => {
                let msg = if is_count_if {
                    "LIST_AGGREGATE count_if requires Boolean or numeric values"
                } else {
                    "LIST_AGGREGATE bool aggregates require Boolean or numeric values"
                };
                return Err(ExpressionError::TypeMismatch(msg.to_string()));
            }
        };
        if is_count_if {
            if is_truthy {
                true_count = true_count.saturating_add(1);
            }
        } else if is_conjunction {
            is_bool_result &= is_truthy;
        } else {
            is_bool_result |= is_truthy;
        }
    }
    debug_assert!(true_count >= 0);
    debug_assert!(has_value || true_count == 0);
    if !has_value {
        return Ok(AdapterValue::Null);
    }
    if is_count_if {
        Ok(AdapterValue::Integer(true_count))
    } else {
        Ok(AdapterValue::Boolean(is_bool_result))
    }
}

fn list_aggregate_string_agg(values: &[AdapterValue]) -> Result<AdapterValue> {
    let mut non_null = values
        .iter()
        .filter(|value| !matches!(value, AdapterValue::Null))
        .peekable();
    if non_null.peek().is_none() {
        return Ok(AdapterValue::Null);
    }
    let mut output = String::new();
    let has_float = values
        .iter()
        .any(|value| matches!(value, AdapterValue::Float(_)));
    for (idx, value) in non_null.enumerate() {
        if idx > 0 {
            output.push(',');
        }
        match value {
            AdapterValue::String(text) => output.push_str(text),
            AdapterValue::Integer(num) if has_float => {
                output.push_str(&native_float_text(*num as f64));
            }
            AdapterValue::Integer(num) => output.push_str(&num.to_string()),
            AdapterValue::Boolean(is_true) => {
                output.push_str(if *is_true { "true" } else { "false" });
            }
            AdapterValue::Float(num) => output.push_str(&native_float_text(*num)),
            AdapterValue::Time(text) => {
                let time = parse_validation_time(text).ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "LIST_AGGREGATE could not parse time '{text}'"
                    ))
                })?;
                output.push_str(&time.format("%H:%M:%S").to_string());
            }
            other => {
                let rendered = native_temporal_text(other).ok_or_else(|| {
                    ExpressionError::TypeMismatch(
                        "LIST_AGGREGATE string_agg requires text-convertible values".to_string(),
                    )
                })??;
                output.push_str(&rendered);
            }
        }
    }
    debug_assert_ne!(values.len(), 0);
    Ok(AdapterValue::String(output))
}

/// Evaluate a named aggregate over a list for LIST_AGGREGATE.
fn list_aggregate(values: &[AdapterValue], name: &str) -> Result<AdapterValue> {
    let lowered = name.to_ascii_lowercase();
    debug_assert_ne!(lowered.len(), 0);
    match lowered.as_str() {
        "count" => {
            let count = values
                .iter()
                .filter(|value| !matches!(value, AdapterValue::Null))
                .count();
            let count_i64 = match i64::try_from(count) {
                Ok(converted) => converted,
                Err(_) => i64::MAX,
            };
            Ok(AdapterValue::Integer(count_i64))
        }
        "first" | "last" | "any_value" => {
            let mut non_null = values
                .iter()
                .filter(|value| !matches!(value, AdapterValue::Null));
            let selected = if lowered == "last" {
                non_null.next_back()
            } else {
                non_null.next()
            }
            .cloned()
            .unwrap_or(AdapterValue::Null);
            Ok(promote_list_selection(values, selected))
        }
        "product" => {
            let mut product: Option<f64> = None;
            for value in values
                .iter()
                .filter(|value| !matches!(value, AdapterValue::Null))
            {
                let num = list_metric_number(value, "list")?;
                product = Some(product.unwrap_or(1.0) * num);
            }
            Ok(product.map_or(AdapterValue::Null, AdapterValue::Float))
        }
        "min" => list_aggregate_extreme(values, true),
        "max" => list_aggregate_extreme(values, false),
        "list" => list_aggregate_copy_list(values),
        "count_if" | "bool_and" | "bool_or" => list_aggregate_bool_or_count_if(values, &lowered),
        "bit_and" | "bit_or" | "bit_xor" => list_aggregate_bitwise(values, &lowered),
        "median" => {
            let mut numbers = values
                .iter()
                .filter(|value| !matches!(value, AdapterValue::Null))
                .map(|value| list_metric_number(value, "list"))
                .collect::<Result<Vec<f64>>>()?;
            Ok(list_median(&mut numbers).map_or(AdapterValue::Null, AdapterValue::Float))
        }
        "string_agg" => list_aggregate_string_agg(values),
        other => list_aggregate_stats(values, other),
    }
}

fn list_aggregate_copy_list(values: &[AdapterValue]) -> Result<AdapterValue> {
    if values.is_empty() {
        return Ok(AdapterValue::Null);
    }
    let has_float = values
        .iter()
        .any(|value| matches!(value, AdapterValue::Float(_)));
    let mut output: Vec<AdapterValue> = values.to_vec();
    if has_float {
        for value in &mut output {
            if let AdapterValue::Integer(num) = value {
                *value = AdapterValue::Float(*num as f64);
            }
        }
    }
    Ok(AdapterValue::List(output))
}

fn list_aggregate_bitwise(values: &[AdapterValue], lowered_name: &str) -> Result<AdapterValue> {
    debug_assert_ne!(lowered_name.len(), 0);
    let mut accumulator: Option<i64> = None;
    for value in values
        .iter()
        .filter(|value| !matches!(value, AdapterValue::Null))
    {
        let AdapterValue::Integer(num) = value else {
            return Err(ExpressionError::TypeMismatch(
                "LIST_AGGREGATE bit reductions require integer values".to_string(),
            ));
        };
        accumulator = Some(match accumulator {
            None => *num,
            Some(current) if lowered_name == "bit_and" => current & num,
            Some(current) if lowered_name == "bit_or" => current | num,
            Some(current) => current ^ num,
        });
    }
    debug_assert!(accumulator.is_none() || !values.is_empty());
    Ok(accumulator.map_or(AdapterValue::Null, AdapterValue::Integer))
}
