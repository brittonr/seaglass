// Text validation regexes, Polars AnyValue conversion, Levenshtein, and LEFT/RIGHT helpers.

const CE_DAYS_TO_UNIX_EPOCH: i32 = 719_163;
const MAX_PRINTF_LIST_DEPTH: usize = 64;

static IS_ALPHA_REGEX: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^\p{L}+$").ok());
static IS_ALPHANUMERIC_REGEX: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^[\p{L}\p{N}]+$").ok());
static IS_EMAIL_REGEX: std::sync::LazyLock<Option<regex::Regex>> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$").ok()
});
static IS_URL_REGEX: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^(https?|ftp)://[^\s/$.?#][^\s]*$").ok());
static IS_UUID_REGEX: std::sync::LazyLock<Option<regex::Regex>> = std::sync::LazyLock::new(|| {
    regex::Regex::new(
        r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$",
    )
    .ok()
});
static IS_US_PHONE_REGEX: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^(\+1[-.\s]?)?\(?\d{3}\)?[-.\s]?\d{3}[-.\s]?\d{4}$").ok()
    });
static IS_INTL_PHONE_REGEX: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^\+[1-9]\d{1,14}$").ok());

fn matches_validation_text_pattern(function_name: &str, text: &str) -> bool {
    match function_name {
        "IS_ALPHA" => IS_ALPHA_REGEX.as_ref().is_some_and(|re| re.is_match(text)),
        "IS_ALPHANUMERIC" => IS_ALPHANUMERIC_REGEX
            .as_ref()
            .is_some_and(|re| re.is_match(text)),
        "IS_EMAIL" => IS_EMAIL_REGEX.as_ref().is_some_and(|re| re.is_match(text)),
        "IS_URL" => IS_URL_REGEX.as_ref().is_some_and(|re| re.is_match(text)),
        "IS_UUID" => IS_UUID_REGEX.as_ref().is_some_and(|re| re.is_match(text)),
        _ => {
            IS_US_PHONE_REGEX
                .as_ref()
                .is_some_and(|re| re.is_match(text))
                || IS_INTL_PHONE_REGEX
                    .as_ref()
                    .is_some_and(|re| re.is_match(text))
        }
    }
}

fn printf_scalar_any_value(value: AdapterValue) -> Result<polars::prelude::AnyValue<'static>> {
    if matches!(value, AdapterValue::Null) {
        return Ok(polars::prelude::AnyValue::Null);
    }
    if let AdapterValue::Integer(number) = value {
        return Ok(polars::prelude::AnyValue::Int64(number));
    }
    if let AdapterValue::Unsigned(number) = value {
        return Ok(polars::prelude::AnyValue::UInt64(number));
    }
    if let AdapterValue::Unsigned128(number) = value {
        return Ok(polars::prelude::AnyValue::UInt128(number));
    }
    if let AdapterValue::Float(number) = value {
        return Ok(polars::prelude::AnyValue::Float64(number));
    }
    if let AdapterValue::Boolean(is_true) = value {
        return Ok(polars::prelude::AnyValue::Boolean(is_true));
    }
    if let AdapterValue::String(text) = value {
        return Ok(polars::prelude::AnyValue::StringOwned(text.into()));
    }
    if let AdapterValue::Date(text) = value {
        let date = parse_validation_date(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("cannot parse date '{text}'"))
        })?;
        let epoch_days =
            chrono::Datelike::num_days_from_ce(&date).saturating_sub(CE_DAYS_TO_UNIX_EPOCH);
        debug_assert_ne!(text.len(), 0);
        return Ok(polars::prelude::AnyValue::Date(epoch_days));
    }
    if let AdapterValue::DateTime(text) = value {
        let moment = parse_validation_datetime(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("cannot parse datetime '{text}'"))
        })?;
        debug_assert_ne!(text.len(), 0);
        return Ok(polars::prelude::AnyValue::DatetimeOwned(
            moment.and_utc().timestamp_micros(),
            polars::prelude::TimeUnit::Microseconds,
            None,
        ));
    }
    if let AdapterValue::Time(text) = value {
        let time = parse_validation_time(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("cannot parse time '{text}'"))
        })?;
        debug_assert_ne!(text.len(), 0);
        return Ok(polars::prelude::AnyValue::Time(
            naive_time_nanos_since_midnight(time),
        ));
    }
    debug_assert!(matches!(
        value,
        AdapterValue::Struct(_) | AdapterValue::List(_)
    ));
    Err(ExpressionError::TypeMismatch(
        "cannot format a struct value".to_string(),
    ))
}

/// Iterative conversion from `AdapterValue` (including nested lists) to Polars `AnyValue`.
fn printf_any_value(root: AdapterValue) -> Result<polars::prelude::AnyValue<'static>> {
    if !matches!(root, AdapterValue::List(_)) {
        return printf_scalar_any_value(root);
    }
    struct ListFrame {
        remaining: std::vec::IntoIter<AdapterValue>,
        converted: Vec<polars::prelude::AnyValue<'static>>,
    }
    let AdapterValue::List(root_items) = root else {
        return printf_scalar_any_value(root);
    };
    let mut frames = Vec::with_capacity(4);
    frames.push(ListFrame {
        converted: Vec::with_capacity(root_items.len()),
        remaining: root_items.into_iter(),
    });
    while let Some(top) = frames.last_mut() {
        if let Some(next_item) = top.remaining.next() {
            if let AdapterValue::List(nested) = next_item {
                if frames.len() >= MAX_PRINTF_LIST_DEPTH {
                    return Err(ExpressionError::EvaluationError(
                        "cannot format deeply nested list value".to_string(),
                    ));
                }
                frames.push(ListFrame {
                    converted: Vec::with_capacity(nested.len()),
                    remaining: nested.into_iter(),
                });
            } else {
                top.converted.push(printf_scalar_any_value(next_item)?);
            }
            continue;
        }
        let Some(done) = frames.pop() else {
            break;
        };
        let series = polars::prelude::Series::from_any_values(
            polars::prelude::PlSmallStr::EMPTY,
            &done.converted,
            true,
        )
        .map_err(|error| {
            ExpressionError::EvaluationError(format!("cannot format list value: {error}"))
        })?;
        let any_list = polars::prelude::AnyValue::List(series);
        if let Some(parent) = frames.last_mut() {
            parent.converted.push(any_list);
        } else {
            debug_assert_eq!(frames.len(), 0);
            return Ok(any_list);
        }
    }
    debug_assert_eq!(frames.len(), 0);
    Ok(polars::prelude::AnyValue::Null)
}

/// Unicode-character edit distance using one row sized to the shorter operand.
fn levenshtein_chars(left_text: &str, right_text: &str) -> usize {
    if left_text == right_text {
        return 0;
    }
    let prefix_bytes: usize = left_text
        .chars()
        .zip(right_text.chars())
        .take_while(|(left, right)| left == right)
        .map(|(character, _)| character.len_utf8())
        .sum();
    let (left_trim, right_trim) = (&left_text[prefix_bytes..], &right_text[prefix_bytes..]);
    let suffix_bytes: usize = left_trim
        .chars()
        .rev()
        .zip(right_trim.chars().rev())
        .take_while(|(left, right)| left == right)
        .map(|(character, _)| character.len_utf8())
        .sum();
    let left_mid = &left_trim[..left_trim.len().saturating_sub(suffix_bytes)];
    let right_mid = &right_trim[..right_trim.len().saturating_sub(suffix_bytes)];
    if left_mid.is_empty() {
        return right_mid.chars().count();
    }
    if right_mid.is_empty() {
        return left_mid.chars().count();
    }
    let left_count = left_mid.chars().count();
    let right_count = right_mid.chars().count();
    let (long_str, short_str, short_count) = if left_count >= right_count {
        (left_mid, right_mid, right_count)
    } else {
        (right_mid, left_mid, left_count)
    };
    debug_assert!(short_count > 0);
    let mut short_chars = Vec::with_capacity(short_count);
    short_chars.extend(short_str.chars());
    let mut row: Vec<usize> = (0..=short_chars.len()).collect();
    for (row_idx, long_char) in long_str.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = row_idx.saturating_add(1);
        for (col_idx, short_char) in short_chars.iter().enumerate() {
            let next_col = col_idx.saturating_add(1);
            let above = row[next_col];
            let sub_cost = diagonal.saturating_add(usize::from(long_char != *short_char));
            row[next_col] = above
                .saturating_add(1)
                .min(row[col_idx].saturating_add(1))
                .min(sub_cost);
            diagonal = above;
        }
    }
    debug_assert_eq!(row.len(), short_chars.len().saturating_add(1));
    row[short_chars.len()]
}

fn saturating_i64_to_usize(value: i64) -> usize {
    if value <= 0 {
        return 0;
    }
    match usize::try_from(value) {
        Ok(converted) => converted,
        Err(_) => usize::MAX,
    }
}

fn saturating_u64_to_usize(value: u64) -> usize {
    match usize::try_from(value) {
        Ok(converted) => converted,
        Err(_) => usize::MAX,
    }
}

/// Character-based LEFT/RIGHT, including negative counts that exclude characters.
fn sql_left_right(text: &str, count_chars: i64, is_left: bool) -> String {
    if is_left && count_chars >= 0 {
        let take_count = saturating_i64_to_usize(count_chars);
        let end_bytes = text
            .char_indices()
            .nth(take_count)
            .map_or(text.len(), |(index, _)| index);
        return text[..end_bytes].to_string();
    }
    if count_chars >= 0 {
        let take_count = saturating_i64_to_usize(count_chars);
        if take_count == 0 {
            return String::new();
        }
        let start_bytes = text
            .char_indices()
            .rev()
            .nth(take_count.saturating_sub(1))
            .map_or(0, |(index, _)| index);
        return text[start_bytes..].to_string();
    }
    let exclude_count = saturating_u64_to_usize(count_chars.unsigned_abs());
    debug_assert!(exclude_count > 0);
    if is_left {
        let end_bytes = text
            .char_indices()
            .rev()
            .nth(exclude_count.saturating_sub(1))
            .map_or(0, |(index, _)| index);
        text[..end_bytes].to_string()
    } else {
        let start_bytes = text
            .char_indices()
            .nth(exclude_count)
            .map_or(text.len(), |(index, _)| index);
        text[start_bytes..].to_string()
    }
}

/// Reject repetition whose UTF-8 result would exceed Arrow's u32 string width.
fn bounded_repeat_count(name: &str, unit_bytes: usize, repeat_count: i64) -> Result<usize> {
    let times = saturating_i64_to_usize(repeat_count);
    if let Some(total_bytes) = unit_bytes.checked_mul(times) {
        if u32::try_from(total_bytes).is_ok() {
            return Ok(if unit_bytes == 0 { 0 } else { times });
        }
    }
    Err(ExpressionError::EvaluationError(format!(
        "{name} result exceeds the maximum string length"
    )))
}
