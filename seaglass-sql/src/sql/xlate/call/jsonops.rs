// Pure JSON type inspection, non-finite sanitization, and Polars AnyValue conversion helpers.

const JSON_NONFINITE_PREFIX: &str = "\u{1}seaglass-json:";
const JSON_NONFINITE_JSON_PREFIX: &str = "\"\\u0001seaglass-json:";
const MAX_JSON_STRUCTURE_NODES: usize = 262_144;

fn json_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "NULL",
        serde_json::Value::Bool(_) => "BOOLEAN",
        serde_json::Value::Number(number) if number.is_u64() => "UBIGINT",
        serde_json::Value::Number(number) if number.is_i64() => "BIGINT",
        serde_json::Value::Number(_) => "DOUBLE",
        serde_json::Value::String(text) if json_nonfinite_marker(text).is_some() => "DOUBLE",
        serde_json::Value::String(_) => "VARCHAR",
        serde_json::Value::Array(_) => "ARRAY",
        serde_json::Value::Object(_) => "OBJECT",
    }
}

enum JsonStructureFrame {
    Object {
        pending: Vec<(String, serde_json::Value)>,
        built: serde_json::Map<String, serde_json::Value>,
    },
    Array,
}

struct JsonStructureStack {
    frames: Vec<JsonStructureFrame>,
}

fn unwind_json_structure_frames(
    stack: &mut JsonStructureStack,
    mut produced: serde_json::Value,
) -> std::result::Result<serde_json::Value, serde_json::Value> {
    while let Some(frame) = stack.frames.pop() {
        if let JsonStructureFrame::Array = frame {
            produced = serde_json::Value::Array(vec![produced]);
        } else if let JsonStructureFrame::Object {
            mut pending,
            mut built,
        } = frame
        {
            if let Some((key, _)) = pending.pop() {
                built.insert(key, produced);
            }
            if let Some((next_key, next_val)) = pending.pop() {
                pending.push((next_key, serde_json::Value::Null));
                stack
                    .frames
                    .push(JsonStructureFrame::Object { pending, built });
                return Err(next_val);
            }
            produced = serde_json::Value::Object(built);
        }
    }
    debug_assert_eq!(stack.frames.len(), 0);
    Ok(produced)
}

/// Iterative JSON structure summary without recursion.
fn json_structure_value(root: serde_json::Value) -> serde_json::Value {
    let mut stack = JsonStructureStack {
        frames: Vec::with_capacity(8),
    };
    let mut current_opt: Option<serde_json::Value> = Some(root);
    let mut visited_count: usize = 0;
    while let Some(value) = current_opt.take() {
        visited_count = visited_count.saturating_add(1);
        debug_assert!(visited_count <= MAX_JSON_STRUCTURE_NODES);
        if visited_count > MAX_JSON_STRUCTURE_NODES {
            return serde_json::Value::String("JSON".to_string());
        }
        let produced = match value {
            serde_json::Value::Object(object) if object.is_empty() => {
                serde_json::Value::String("JSON".to_string())
            }
            serde_json::Value::Object(object) => {
                let mut entries: Vec<(String, serde_json::Value)> = object.into_iter().collect();
                entries.reverse();
                let built = serde_json::Map::with_capacity(entries.len());
                if let Some((key, next_val)) = entries.pop() {
                    entries.push((key, serde_json::Value::Null));
                    stack.frames.push(JsonStructureFrame::Object {
                        pending: entries,
                        built,
                    });
                    current_opt = Some(next_val);
                    continue;
                }
                serde_json::Value::Object(built)
            }
            serde_json::Value::Array(mut items) => {
                items.truncate(1);
                if let Some(first) = items.pop() {
                    stack.frames.push(JsonStructureFrame::Array);
                    current_opt = Some(first);
                    continue;
                }
                serde_json::Value::Array(vec![serde_json::Value::String("NULL".to_string())])
            }
            other => serde_json::Value::String(json_type_name(&other).to_string()),
        };
        match unwind_json_structure_frames(&mut stack, produced) {
            Ok(finished) => {
                debug_assert_eq!(stack.frames.len(), 0);
                return finished;
            }
            Err(next_val) => current_opt = Some(next_val),
        }
    }
    serde_json::Value::Null
}

fn is_json_nonfinite_word(word: &str) -> bool {
    let trimmed = word.strip_prefix('-').unwrap_or(word);
    trimmed.eq_ignore_ascii_case("nan")
        || trimmed.eq_ignore_ascii_case("inf")
        || trimmed.eq_ignore_ascii_case("infinity")
}

fn json_nonfinite_marker(text: &str) -> Option<&str> {
    text.strip_prefix(JSON_NONFINITE_PREFIX)
}

fn json_nonfinite_value(token: &str) -> serde_json::Value {
    serde_json::Value::String(format!("{JSON_NONFINITE_PREFIX}{token}"))
}

fn json_nonfinite_literal(token: &str) -> String {
    format!("\"\\u0001seaglass-json:{token}\"")
}

fn strip_json_nonfinite_markers(text: String) -> String {
    let Some(first_marker) = text.find(JSON_NONFINITE_JSON_PREFIX) else {
        return text;
    };
    let mut output = String::with_capacity(text.len());
    output.push_str(&text[..first_marker]);
    let mut remaining = &text[first_marker..];
    while let Some(pos_bytes) = remaining.find(JSON_NONFINITE_JSON_PREFIX) {
        output.push_str(&remaining[..pos_bytes]);
        let token_start = pos_bytes.saturating_add(JSON_NONFINITE_JSON_PREFIX.len());
        let Some(end_offset) = remaining[token_start..].find('"') else {
            output.push_str(&remaining[pos_bytes..]);
            return output;
        };
        let token_end = token_start.saturating_add(end_offset);
        output.push_str(&remaining[token_start..token_end]);
        remaining = &remaining[token_end.saturating_add(1)..];
    }
    output.push_str(remaining);
    debug_assert!(!output.contains(JSON_NONFINITE_JSON_PREFIX));
    debug_assert_ne!(text.len(), 0);
    output
}

fn sanitize_json_nonfinite(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut output = String::with_capacity(text.len());
    let mut is_in_string = false;
    let mut is_escaped = false;
    let mut idx: usize = 0;
    while idx < chars.len() {
        let current = chars[idx];
        if is_in_string {
            output.push(current);
            let is_next_escaped = !is_escaped && current == '\\';
            let is_closing = !is_escaped && current == '"';
            is_escaped = is_next_escaped;
            if is_closing {
                is_in_string = false;
            }
            idx = idx.saturating_add(1);
            continue;
        }
        if current == '"' {
            is_in_string = true;
            output.push(current);
            idx = idx.saturating_add(1);
            continue;
        }
        let token_start = idx;
        let mut cursor = idx;
        if chars.get(cursor) == Some(&'-') {
            cursor = cursor.saturating_add(1);
        }
        let word_start = cursor;
        while cursor < chars.len() && chars[cursor].is_ascii_alphabetic() {
            cursor = cursor.saturating_add(1);
        }
        if cursor > word_start {
            let word: String = chars[word_start..cursor].iter().collect();
            let is_boundary = chars
                .get(cursor)
                .is_none_or(|next| !(next.is_alphanumeric() || *next == '_'));
            if is_boundary && is_json_nonfinite_word(&word) {
                let token: String = chars[token_start..cursor].iter().collect();
                output.push_str(&json_nonfinite_literal(&token));
                idx = cursor;
                continue;
            }
        }
        output.push(current);
        idx = idx.saturating_add(1);
    }
    debug_assert_eq!(idx, chars.len());
    debug_assert!(output.len() >= text.len());
    output
}

fn parse_json_text(text: &str) -> serde_json::Result<serde_json::Value> {
    match serde_json::from_str(text) {
        Ok(value) => Ok(value),
        Err(_)
            if text
                .bytes()
                .any(|byte| matches!(byte, b'n' | b'N' | b'i' | b'I')) =>
        {
            serde_json::from_str(&sanitize_json_nonfinite(text))
        }
        Err(error) => Err(error),
    }
}

fn json_number(value: f64) -> serde_json::Value {
    if value.is_nan() {
        json_nonfinite_value("NaN")
    } else if value == f64::INFINITY {
        json_nonfinite_value("Infinity")
    } else if value == f64::NEG_INFINITY {
        json_nonfinite_value("-Infinity")
    } else {
        serde_json::Value::from(value)
    }
}

fn render_json(value: &serde_json::Value) -> String {
    strip_json_nonfinite_markers(serde_json::to_string(value).unwrap_or_default())
}

fn render_json_pretty(value: &serde_json::Value) -> String {
    strip_json_nonfinite_markers(serde_json::to_string_pretty(value).unwrap_or_default())
}

fn json_from_any(value: AnyValue<'_>) -> polars::prelude::PolarsResult<serde_json::Value> {
    Ok(match value {
        AnyValue::Null => serde_json::Value::Null,
        AnyValue::Boolean(is_true) => serde_json::Value::Bool(is_true),
        AnyValue::Int8(num) => serde_json::Value::from(i64::from(num)),
        AnyValue::Int16(num) => serde_json::Value::from(i64::from(num)),
        AnyValue::Int32(num) => serde_json::Value::from(i64::from(num)),
        AnyValue::Int64(num) => serde_json::Value::from(num),
        AnyValue::UInt8(num) => serde_json::Value::from(u64::from(num)),
        AnyValue::UInt16(num) => serde_json::Value::from(u64::from(num)),
        AnyValue::UInt32(num) => serde_json::Value::from(u64::from(num)),
        AnyValue::UInt64(num) => serde_json::Value::from(num),
        AnyValue::Float32(num) => json_number(f64::from(num)),
        AnyValue::Float64(num) => json_number(num),
        AnyValue::String(text) => serde_json::Value::String(text.to_string()),
        AnyValue::StringOwned(text) => serde_json::Value::String(text.to_string()),
        other => serde_json::Value::String(other.to_string()),
    })
}
