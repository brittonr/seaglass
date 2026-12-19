// Pure JSON path parsing, evaluation, and rendering helpers.

enum JsonPathStep {
    Key(String),
    Index(usize),
    ArrayWildcard,
    ObjectWildcard,
}

fn parse_json_path(path: &str) -> std::result::Result<Vec<JsonPathStep>, &'static str> {
    let mut rest = path.trim();
    if let Some(stripped) = rest.strip_prefix('$') {
        rest = stripped;
        if !rest.is_empty() && !rest.starts_with(['.', '[']) {
            return Err("expected '.' or '[' after '$'");
        }
    }
    let mut steps = Vec::with_capacity(4);
    let max_steps = rest.len().saturating_add(1);
    let mut step_count: usize = 0;
    while !rest.is_empty() {
        step_count = step_count.saturating_add(1);
        debug_assert!(step_count <= max_steps);
        if !steps.is_empty() && !rest.starts_with(['.', '[']) {
            return Err("expected '.' or '[' between path steps");
        }
        if let Some(stripped) = rest.strip_prefix('.') {
            rest = stripped;
            if rest.starts_with('[') {
                return Err("empty object key before bracket step");
            }
        }
        if let Some(stripped) = rest.strip_prefix('[') {
            let (step, next_rest) = parse_json_bracket_step(stripped)?;
            steps.push(step);
            rest = next_rest;
        } else {
            let end_idx = rest.find(['.', '[']).unwrap_or(rest.len());
            let key = &rest[..end_idx];
            if key.is_empty() {
                return Err("empty object key");
            }
            if key == "*" {
                steps.push(JsonPathStep::ObjectWildcard);
            } else {
                steps.push(JsonPathStep::Key(key.to_string()));
            }
            rest = &rest[end_idx..];
        }
    }
    debug_assert_eq!(rest.len(), 0);
    Ok(steps)
}

fn parse_json_bracket_step(
    stripped: &str,
) -> std::result::Result<(JsonPathStep, &str), &'static str> {
    let quoted = stripped.trim_start();
    if quoted.starts_with('"') {
        let mut key = serde_json::Deserializer::from_str(quoted).into_iter::<String>();
        let name = key
            .next()
            .ok_or("missing object key")?
            .map_err(|_| "invalid quoted object key")?;
        let rest = quoted[key.byte_offset()..]
            .trim_start()
            .strip_prefix(']')
            .ok_or("unclosed object key")?;
        debug_assert!(rest.len() < stripped.len());
        return Ok((JsonPathStep::Key(name), rest));
    }
    let end_idx = stripped.find(']').ok_or("unclosed index")?;
    let content = &stripped[..end_idx];
    let step = if content == "*" {
        JsonPathStep::ArrayWildcard
    } else {
        if content.bytes().any(|byte| !byte.is_ascii_digit()) {
            return Err("index must contain decimal digits only");
        }
        let target_idx: usize = content
            .parse()
            .map_err(|_| "index must be a non-negative integer")?;
        JsonPathStep::Index(target_idx)
    };
    debug_assert!(end_idx < stripped.len());
    Ok((step, &stripped[end_idx.saturating_add(1)..]))
}

struct JsonPathResult<'a> {
    value: std::borrow::Cow<'a, serde_json::Value>,
    wildcard: bool,
}

fn json_path_value<'a>(
    root: &'a serde_json::Value,
    path: &str,
) -> std::result::Result<Option<JsonPathResult<'a>>, &'static str> {
    let steps = parse_json_path(path)?;
    if steps.is_empty() {
        return Ok(Some(JsonPathResult {
            value: std::borrow::Cow::Borrowed(root),
            wildcard: false,
        }));
    }
    let mut is_collected = false;
    let mut candidates = Vec::with_capacity(4);
    candidates.push(root);
    let mut next_candidates = Vec::with_capacity(4);
    for step in steps {
        next_candidates.clear();
        for candidate in &candidates {
            match &step {
                JsonPathStep::Key(key) => {
                    if let Some(val) = candidate.as_object().and_then(|obj| obj.get(key)) {
                        next_candidates.push(val);
                    }
                }
                JsonPathStep::Index(index) => {
                    if let Some(val) = candidate.as_array().and_then(|items| items.get(*index)) {
                        next_candidates.push(val);
                    }
                }
                JsonPathStep::ArrayWildcard => {
                    is_collected = true;
                    if let Some(items) = candidate.as_array() {
                        next_candidates.extend(items.iter());
                    }
                }
                JsonPathStep::ObjectWildcard => {
                    is_collected = true;
                    if let Some(obj) = candidate.as_object() {
                        next_candidates.extend(obj.values());
                    }
                }
            }
        }
        std::mem::swap(&mut candidates, &mut next_candidates);
    }
    debug_assert_ne!(path.len(), 0);
    if is_collected {
        Ok(Some(JsonPathResult {
            value: std::borrow::Cow::Owned(serde_json::Value::Array(
                candidates.into_iter().cloned().collect(),
            )),
            wildcard: true,
        }))
    } else {
        Ok(candidates.into_iter().next().map(|val| JsonPathResult {
            value: std::borrow::Cow::Borrowed(val),
            wildcard: false,
        }))
    }
}

fn render_json_path(value: &serde_json::Value, is_wildcard: bool) -> String {
    if is_wildcard {
        if let serde_json::Value::Array(items) = value {
            let mut output = Vec::with_capacity(items.len().saturating_mul(4).saturating_add(2));
            output.push(b'[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    output.extend_from_slice(b", ");
                }
                if serde_json::to_writer(&mut output, item).is_err() {
                    return render_json(value);
                }
            }
            output.push(b']');
            debug_assert!(output.len() >= 2);
            debug_assert_eq!(output[0], b'[');
            let rendered = String::from_utf8(output).unwrap_or_default();
            return strip_json_nonfinite_markers(rendered);
        }
    }
    render_json(value)
}
