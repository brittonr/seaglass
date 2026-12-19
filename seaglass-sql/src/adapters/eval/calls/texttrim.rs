// Pure BTRIM and TRANSLATE string helpers.

fn eval_btrim_or_translate(name: &str, mut values: Vec<AdapterValue>) -> Result<AdapterValue> {
    debug_assert_ne!(name.len(), 0);
    debug_assert!(values.len() <= 3);
    let type_error =
        || ExpressionError::TypeMismatch(format!("{name} argument has an unsupported type"));
    let mut texts = [" "; 3];
    let mut has_null = false;
    for (idx, value) in values.iter().enumerate() {
        if let AdapterValue::String(text) = value {
            texts[idx] = text.as_str();
        } else if matches!(value, AdapterValue::Null) {
            has_null = true;
        } else {
            return Err(type_error());
        }
    }
    if has_null {
        return Ok(AdapterValue::Null);
    }
    if name == "BTRIM" {
        let trim_set = texts[1];
        if texts[0].is_empty() || trim_set.is_empty() {
            return Ok(values.swap_remove(0));
        }
        return Ok(AdapterValue::String(btrim_text(texts[0], trim_set)));
    }
    if texts[0].is_empty() || texts[1].is_empty() {
        return Ok(values.swap_remove(0));
    }
    Ok(AdapterValue::String(translate_text(
        texts[0], texts[1], texts[2],
    )))
}

fn btrim_text(source: &str, trim_set: &str) -> String {
    debug_assert_ne!(source.len(), 0);
    debug_assert_ne!(trim_set.len(), 0);
    let mut chars = trim_set.chars();
    if let Some(single_char) = chars.next() {
        if chars.next().is_none() {
            return source.trim_matches(single_char).to_owned();
        }
    }
    if trim_set.is_ascii() {
        let mut members = [false; 128];
        for byte in trim_set.bytes() {
            members[usize::from(byte)] = true;
        }
        return source
            .trim_matches(|character: char| {
                character.is_ascii() && members[usize::from(character as u8)]
            })
            .to_owned();
    }
    source.trim_matches(|ch| trim_set.contains(ch)).to_owned()
}

fn translate_text(source: &str, from_chars: &str, to_chars: &str) -> String {
    let mut destinations = to_chars.chars();
    let is_indexed = from_chars.chars().nth(64).is_some();
    let mut mapping: Vec<(char, Option<char>)> = Vec::with_capacity(from_chars.len().min(256));
    for src_char in from_chars.chars() {
        let dst_char = destinations.next();
        if is_indexed || !mapping.iter().any(|(seen, _)| *seen == src_char) {
            mapping.push((src_char, dst_char));
        }
    }
    if is_indexed {
        mapping.sort_by_key(|(src_char, _)| *src_char);
        mapping.dedup_by_key(|(src_char, _)| *src_char);
    }
    debug_assert_ne!(mapping.len(), 0);
    let result: String = source
        .chars()
        .filter_map(|character| {
            if is_indexed {
                mapping
                    .binary_search_by_key(&character, |(src_char, _)| *src_char)
                    .map_or(Some(character), |idx| mapping[idx].1)
            } else {
                mapping
                    .iter()
                    .find(|(src_char, _)| *src_char == character)
                    .map_or(Some(character), |(_, dst)| *dst)
            }
        })
        .collect();
    debug_assert_ne!(from_chars.len(), 0);
    result
}
