// Pure STRPOS, SPLIT_PART, and INITCAP text search helpers.

fn evaluate_position_values(
    text: &AdapterValue,
    needle: &AdapterValue,
    name: &str,
) -> Result<AdapterValue> {
    let haystack_opt = if let AdapterValue::String(text_str) = text {
        Some(text_str.as_str())
    } else if matches!(text, AdapterValue::Null) {
        None
    } else {
        return Err(ExpressionError::TypeMismatch(format!(
            "{name} requires a text haystack"
        )));
    };
    if matches!(needle, AdapterValue::List(_) | AdapterValue::Struct(_)) {
        return Err(ExpressionError::TypeMismatch(format!(
            "{name} cannot cast a list or struct needle to text"
        )));
    }
    let Some(haystack) = haystack_opt else {
        return Ok(AdapterValue::Null);
    };
    let needle_text: std::borrow::Cow<'_, str> = if let Some(temporal) =
        native_temporal_text(needle)
    {
        std::borrow::Cow::Owned(temporal?)
    } else {
        match needle {
            AdapterValue::String(text_str) => std::borrow::Cow::Borrowed(text_str.as_str()),
            AdapterValue::Integer(value) => std::borrow::Cow::Owned(value.to_string()),
            AdapterValue::Unsigned(value) => std::borrow::Cow::Owned(value.to_string()),
            AdapterValue::Unsigned128(value) => std::borrow::Cow::Owned(value.to_string()),
            AdapterValue::Boolean(is_true) => std::borrow::Cow::Owned(is_true.to_string()),
            AdapterValue::Float(value) if value.is_nan() => std::borrow::Cow::Borrowed("NaN"),
            AdapterValue::Float(value) => std::borrow::Cow::Owned(format_float_like_polars(*value)),
            AdapterValue::Null => return Ok(AdapterValue::Null),
            AdapterValue::Date(_)
            | AdapterValue::DateTime(_)
            | AdapterValue::Time(_)
            | AdapterValue::List(_)
            | AdapterValue::Struct(_) => {
                return Err(ExpressionError::TypeMismatch(format!(
                    "{name} cannot cast a list or struct needle to text"
                )))
            }
        }
    };
    let pos_chars = haystack.find(needle_text.as_ref()).map_or(0, |byte_idx| {
        haystack[..byte_idx].chars().count().saturating_add(1)
    });
    let pos_i64 = match i64::try_from(pos_chars) {
        Ok(converted) => converted,
        Err(_) => i64::MAX,
    };
    debug_assert!(pos_i64 >= 0);
    debug_assert_ne!(name.len(), 0);
    Ok(AdapterValue::Integer(pos_i64))
}

fn eval_split_part_text(source: &str, separator: &str, field_idx: i64) -> AdapterValue {
    if separator.is_empty() {
        let found_char = match field_idx.cmp(&0) {
            std::cmp::Ordering::Greater => usize::try_from(field_idx.saturating_sub(1))
                .ok()
                .and_then(|pos| source.chars().nth(pos)),
            std::cmp::Ordering::Less => usize::try_from(field_idx.unsigned_abs().saturating_sub(1))
                .ok()
                .and_then(|pos| source.chars().rev().nth(pos)),
            std::cmp::Ordering::Equal => None,
        };
        return AdapterValue::String(
            found_char.map_or_else(String::new, |character| character.to_string()),
        );
    }
    if field_idx < 0 {
        let mut sep_chars = separator.chars();
        if let Some(single_sep) = sep_chars.next() {
            if sep_chars.next().is_none() {
                let part = usize::try_from(field_idx.unsigned_abs().saturating_sub(1))
                    .ok()
                    .and_then(|pos| source.rsplit(single_sep).nth(pos));
                return part.map_or(AdapterValue::Null, |segment| {
                    AdapterValue::String(segment.to_owned())
                });
            }
        }
    }
    let part = match field_idx.cmp(&0) {
        std::cmp::Ordering::Greater => usize::try_from(field_idx.saturating_sub(1))
            .ok()
            .and_then(|pos| source.split(separator).nth(pos)),
        std::cmp::Ordering::Less => {
            let mut parts = source.split(separator);
            usize::try_from(field_idx.unsigned_abs())
                .ok()
                .and_then(|offset| parts.clone().count().checked_sub(offset))
                .and_then(|pos| parts.nth(pos))
        }
        std::cmp::Ordering::Equal => None,
    };
    debug_assert_ne!(separator.len(), 0);
    debug_assert!(field_idx != 0 || part.is_none());
    part.map_or(AdapterValue::Null, |segment| {
        AdapterValue::String(segment.to_string())
    })
}

fn eval_initcap_text(source: &str) -> String {
    let mut result = String::with_capacity(source.len());
    let mut is_word_start = true;
    for character in source.chars() {
        if character.is_ascii() {
            if character.is_ascii_alphanumeric() {
                let mapped = if is_word_start {
                    character.to_ascii_uppercase()
                } else {
                    character.to_ascii_lowercase()
                };
                result.push(mapped);
                is_word_start = false;
            } else {
                result.push(character);
                is_word_start = true;
            }
            continue;
        }
        if character.is_alphanumeric() {
            if is_word_start {
                result.extend(character.to_uppercase());
            } else {
                result.extend(character.to_lowercase());
            }
            is_word_start = false;
        } else {
            result.push(character);
            is_word_start = true;
        }
    }
    debug_assert!(result.len() >= source.len() || !source.is_ascii());
    debug_assert_eq!(source.is_empty(), result.is_empty());
    result
}

/// STRPOS, SPLIT_PART and INITCAP over already evaluated arguments.
fn evaluate_text_search_function(name: &str, values: &[AdapterValue]) -> Result<AdapterValue> {
    if name == "STRPOS" {
        let [text, needle] = values else {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name.to_string(),
                expected: 2,
                actual: values.len(),
            });
        };
        return evaluate_position_values(text, needle, name);
    }
    let mut texts = [""; 3];
    let mut has_null = false;
    for (idx, value) in values.iter().enumerate() {
        match value {
            AdapterValue::Null => has_null = true,
            AdapterValue::String(text) => texts[idx] = text.as_str(),
            AdapterValue::Integer(_)
            | AdapterValue::Float(_)
            | AdapterValue::Boolean(_)
            | AdapterValue::Unsigned(_)
            | AdapterValue::Unsigned128(_)
            | AdapterValue::Date(_)
            | AdapterValue::DateTime(_)
            | AdapterValue::Time(_)
                if name == "SPLIT_PART" && idx == 2 => {}
            _ => {
                return Err(ExpressionError::TypeMismatch(format!(
                    "{name} argument {} has an unsupported type",
                    idx.saturating_add(1)
                )));
            }
        }
    }
    if has_null {
        return Ok(AdapterValue::Null);
    }
    debug_assert_ne!(values.len(), 0);
    if name == "SPLIT_PART" {
        let Some(field_idx) = int64_bound_value(&values[2], || {
            ExpressionError::TypeMismatch("SPLIT_PART field must be an integer".to_string())
        })?
        else {
            return Ok(AdapterValue::Null);
        };
        return Ok(eval_split_part_text(texts[0], texts[1], field_idx));
    }
    Ok(AdapterValue::String(eval_initcap_text(texts[0])))
}
