// Pure LPAD/RPAD, BTRIM, TRANSLATE, REPEAT, SPACE, ASCII/OCTET_LENGTH, and CONCAT_WS helpers.

const MAX_UTF8_CHAR_BYTES: usize = 4;

fn eval_pad_text(name: &str, values: &[AdapterValue]) -> Result<AdapterValue> {
    let type_error =
        || ExpressionError::TypeMismatch(format!("{name} argument has an unsupported type"));
    let fill = match values.get(2) {
        None => " ",
        Some(AdapterValue::String(fill_text)) => fill_text.as_str(),
        Some(AdapterValue::Null) => return Ok(AdapterValue::Null),
        Some(_) => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{name} fill must be text"
            )));
        }
    };
    let text_opt = if let AdapterValue::String(text) = &values[0] {
        Some(text.as_str())
    } else if matches!(values[0], AdapterValue::Null) {
        None
    } else {
        return Err(type_error());
    };
    let width_opt = int64_bound_value(&values[1], type_error)?;
    let (Some(text), Some(raw_width)) = (text_opt, width_opt) else {
        return Ok(AdapterValue::Null);
    };
    let width_chars = saturating_i64_to_usize(raw_width.max(0));
    let mut kept_bytes: usize = 0;
    let mut kept_chars: usize = 0;
    for character in text.chars().take(width_chars) {
        kept_bytes = kept_bytes.saturating_add(character.len_utf8());
        kept_chars = kept_chars.saturating_add(1);
    }
    let kept = &text[..kept_bytes];
    let pad_chars = width_chars.saturating_sub(kept_chars);
    if pad_chars > 0 && fill.is_empty() {
        return Err(ExpressionError::EvaluationError(
            "Insufficient padding".to_string(),
        ));
    }
    let mut widest_bytes: usize = 1;
    if pad_chars > 0 {
        for character in fill.chars() {
            widest_bytes = widest_bytes.max(character.len_utf8());
            if widest_bytes == MAX_UTF8_CHAR_BYTES {
                break;
            }
        }
    }
    let total_bytes = widest_bytes
        .checked_mul(pad_chars)
        .and_then(|bytes| bytes.checked_add(kept.len()));
    if total_bytes.is_none_or(|total| u32::try_from(total).is_err()) {
        return Err(ExpressionError::EvaluationError(format!(
            "{name} result exceeds the maximum string length"
        )));
    }
    debug_assert!(kept_bytes <= text.len());
    debug_assert!(kept_chars <= width_chars);
    let mut output = String::with_capacity(kept.len().saturating_add(pad_chars));
    if name == "RPAD" {
        output.push_str(kept);
    }
    output.extend(fill.chars().cycle().take(pad_chars));
    if name == "LPAD" {
        output.push_str(kept);
    }
    Ok(AdapterValue::String(output))
}

fn eval_repeat_value(name: &str, mut values: Vec<AdapterValue>) -> Result<AdapterValue> {
    let type_error =
        || ExpressionError::TypeMismatch(format!("{name} argument has an unsupported type"));
    let out_of_range =
        |_| ExpressionError::TypeMismatch(format!("{name} count exceeds the 64-bit integer range"));
    let repeat_times = match &values[1] {
        AdapterValue::Integer(count) => Some((*count).max(0)),
        AdapterValue::Unsigned(count) => Some(i64::try_from(*count).map_err(out_of_range)?),
        AdapterValue::Unsigned128(count) => Some(i64::try_from(*count).map_err(out_of_range)?),
        AdapterValue::Null => None,
        _ => return Err(type_error()),
    };
    match (&values[0], repeat_times) {
        (AdapterValue::String(text), Some(1)) => {
            let _ = bounded_repeat_count(name, text.len(), 1)?;
            Ok(values.swap_remove(0))
        }
        (AdapterValue::List(_), Some(1)) => Ok(values.swap_remove(0)),
        (AdapterValue::String(text), Some(times)) => {
            let count = bounded_repeat_count(name, text.len(), times)?;
            Ok(AdapterValue::String(text.repeat(count)))
        }
        (AdapterValue::List(items), Some(times)) => {
            if items.is_empty() {
                return Ok(AdapterValue::List(Vec::new()));
            }
            let repeat_count = usize::try_from(times).map_err(|_| {
                ExpressionError::EvaluationError("REPEAT count is too large".to_string())
            })?;
            let total_len = items.len().checked_mul(repeat_count).ok_or_else(|| {
                ExpressionError::EvaluationError("REPEAT result is too large".to_string())
            })?;
            let mut output = Vec::new();
            output.try_reserve_exact(total_len).map_err(|_| {
                ExpressionError::EvaluationError("REPEAT result is too large".to_string())
            })?;
            for _ in 1..repeat_count {
                output.extend_from_slice(items);
            }
            if repeat_count > 0 {
                if let AdapterValue::List(mut original) = values.swap_remove(0) {
                    output.append(&mut original);
                }
            }
            debug_assert_eq!(output.len(), total_len);
            Ok(AdapterValue::List(output))
        }
        (AdapterValue::String(_) | AdapterValue::List(_) | AdapterValue::Null, None) => {
            Ok(AdapterValue::Null)
        }
        _ => Err(type_error()),
    }
}

struct ConcatWsBuf {
    out: String,
}

fn eval_concat_ws(name: &str, values: &[AdapterValue]) -> Result<AdapterValue> {
    let type_error =
        || ExpressionError::TypeMismatch(format!("{name} argument has an unsupported type"));
    let separator = if let AdapterValue::String(sep) = &values[0] {
        sep.as_str()
    } else if matches!(values[0], AdapterValue::Null) {
        return Ok(AdapterValue::Null);
    } else {
        return Err(type_error());
    };
    let mut output = ConcatWsBuf { out: String::new() };
    let mut is_first = true;
    for value in &values[1..] {
        if matches!(value, AdapterValue::Null) {
            continue;
        }
        if !is_first {
            output.out.push_str(separator);
        }
        is_first = false;
        append_concat_ws_value(&mut output, value, name)?;
    }
    debug_assert!(is_first || !values[1..].is_empty());
    debug_assert_ne!(values.len(), 0);
    Ok(AdapterValue::String(output.out))
}

fn append_concat_ws_value(
    output: &mut ConcatWsBuf,
    value: &AdapterValue,
    name: &str,
) -> Result<()> {
    let before_len = output.out.len();
    debug_assert_ne!(name.len(), 0);
    match value {
        AdapterValue::String(text) => output.out.push_str(text),
        AdapterValue::Integer(number) => output.out.push_str(&number.to_string()),
        AdapterValue::Unsigned(number) => output.out.push_str(&number.to_string()),
        AdapterValue::Unsigned128(number) => output.out.push_str(&number.to_string()),
        AdapterValue::Boolean(is_true) => {
            output.out.push_str(if *is_true { "true" } else { "false" });
        }
        AdapterValue::Float(number) => output.out.push_str(&native_float_text(*number)),
        AdapterValue::List(_) => output.out.push_str(&adapter_list_text(value)?),
        other => {
            let rendered = native_temporal_text(other).ok_or_else(|| {
                ExpressionError::TypeMismatch(format!("{name} argument has an unsupported type"))
            })??;
            output.out.push_str(&rendered);
        }
    }
    debug_assert!(output.out.len() >= before_len);
    Ok(())
}

/// INSTR, LOCATE, OCTET_LENGTH, ASCII, CHR, REPEAT, SPACE and CONCAT_WS over evaluated arguments.
fn evaluate_text_utility_function(
    name: &str,
    mut values: Vec<AdapterValue>,
) -> Result<AdapterValue> {
    debug_assert_ne!(name.len(), 0);
    debug_assert_ne!(values.len(), 0);
    let type_error =
        || ExpressionError::TypeMismatch(format!("{name} argument has an unsupported type"));
    match name {
        "LPAD" | "RPAD" => eval_pad_text(name, &values),
        "BTRIM" | "TRANSLATE" => eval_btrim_or_translate(name, values),
        "INSTR" | "LOCATE" | "CHARINDEX" => {
            if matches!(name, "LOCATE" | "CHARINDEX") {
                values.swap(0, 1);
            }
            evaluate_text_search_function("STRPOS", &values)
        }
        "OCTET_LENGTH" | "BIT_LENGTH" | "ASCII" | "UNICODE" => {
            eval_text_code_or_length(name, &values[0])
        }
        "CHR" | "CHAR" | "NCHAR" => Ok(int64_bound_value(&values[0], type_error)?
            .and_then(|code| u32::try_from(code).ok())
            .and_then(char::from_u32)
            .map_or(AdapterValue::Null, |ch| {
                AdapterValue::String(ch.to_string())
            })),
        "SPACE" => Ok(match int64_bound_value(&values[0], type_error)? {
            Some(spaces) if spaces >= 0 => {
                AdapterValue::String(" ".repeat(bounded_repeat_count(name, 1, spaces)?))
            }
            Some(_) | None => AdapterValue::Null,
        }),
        "REPEAT" | "REPLICATE" => eval_repeat_value(name, values),
        _ => eval_concat_ws(name, &values),
    }
}

fn eval_text_code_or_length(name: &str, value: &AdapterValue) -> Result<AdapterValue> {
    debug_assert_ne!(name.len(), 0);
    if matches!(value, AdapterValue::Null) {
        return Ok(AdapterValue::Null);
    }
    let AdapterValue::String(text) = value else {
        return Err(ExpressionError::TypeMismatch(format!(
            "{name} argument has an unsupported type"
        )));
    };
    if name == "UNICODE" {
        return Ok(AdapterValue::Integer(
            text.chars()
                .next()
                .map_or(-1, |ch| i64::from(u32::from(ch))),
        ));
    }
    if name == "ASCII" {
        return Ok(AdapterValue::Integer(
            text.chars().next().map_or(0, |ch| i64::from(u32::from(ch))),
        ));
    }
    let byte_count = match i64::try_from(text.len()) {
        Ok(converted) => converted,
        Err(_) => i64::MAX,
    };
    debug_assert!(byte_count >= 0);
    Ok(AdapterValue::Integer(if name == "BIT_LENGTH" {
        byte_count.saturating_mul(8)
    } else {
        byte_count
    }))
}
