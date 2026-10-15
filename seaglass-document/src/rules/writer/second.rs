fn validate_optional_object(value: &serde_json::Value, subject: &str) -> Result<(), crate::common::error::DocumentError> {
    if !value.is_object() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "{subject} must be a JSON object"
        )));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_string_array(value: &serde_json::Value, subject: &str) -> Result<(), crate::common::error::DocumentError> {
    let Some(items) = value.as_array() else {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "{subject} must be a JSON array"
        )));
    };
    for (index, item) in items.iter().enumerate() {
        match item.as_str() {
            Some(text) if !text.is_empty() => {}
            Some(_) => {
                return Err(crate::common::error::DocumentError::ValidationError(format!(
                    "{subject}[{index}] must not be empty"
                )));
            }
            None => {
                return Err(crate::common::error::DocumentError::ValidationError(format!(
                    "{subject}[{index}] must be a string"
                )));
            }
        }
    }
    Ok(())
}

fn validate_collection_id(collection_id: &str) -> Result<(), crate::common::error::DocumentError> {
    if collection_id.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule collection id must not be empty".to_string(),
        ));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_collection_for_hydration(
    collection_id: &str,
    value: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(map) = value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "rule collection '{collection_id}' must be a JSON object"
        )));
    };

    if let Some(id) = map.get("id").and_then(|value| value.as_str()) {
        validate_collection_id(id)?;
    }

    for key in ["tags", "rule_order", "subcollections", "contributors"] {
        if let Some(value) = map.get(key) {
            validate_string_array(value, &format!("rule collection '{collection_id}' {key}"))?;
        }
    }

    if let Some(rules) = map.get("rules") {
        let Some(rule_items) = rules.as_array() else {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "rule collection '{collection_id}' rules must be a JSON array"
            )));
        };
        for (index, rule) in rule_items.iter().enumerate() {
            validate_rule_for_hydration(collection_id, index, rule)?;
        }
    }

    Ok(())
}

fn validate_rule_for_hydration(
    collection_id: &str,
    index: usize,
    rule: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(rule_map) = rule.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "rule collection '{collection_id}' rule {index} must be a JSON object"
        )));
    };

    let Some(rule_id) = rule_map.get("id").and_then(|value| value.as_str()) else {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "rule collection '{collection_id}' rule {index} id must be a string"
        )));
    };
    if rule_id.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "rule collection '{collection_id}' rule id must not be empty"
        )));
    }

    Ok(())
}

/// Hydrate a flat JSON map's scalar fields into an Automerge map object.
fn hydrate_json_number(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
    number: &serde_json::Number,
) -> Result<(), crate::common::error::DocumentError> {
    if let Some(float_value) = number.as_f64() {
        put_f64(doc, obj, key, float_value)?;
        return Ok(());
    }
    if let Some(unsigned_value) = number.as_u64() {
        put_u64(doc, obj, key, unsigned_value)?;
        return Ok(());
    }
    if let Some(integer_value) = number.as_i64() {
        put_i64(doc, obj, key, integer_value)?;
    }
    Ok(())
}

fn hydrate_json_map(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    value: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(map) = value.as_object() else {
        return Ok(());
    };
    for (key, val) in map {
        match val {
            serde_json::Value::String(s) => put_string(doc, obj, key, Some(s))?,
            serde_json::Value::Number(n) => hydrate_json_number(doc, obj, key, n)?,
            serde_json::Value::Bool(b) => put_bool(doc, obj, key, *b)?,
            serde_json::Value::Null => {} // Skip nulls
            _ => {}                       // Skip nested objects/arrays in metadata
        }
    }
    Ok(())
}
