fn validate_collection_id(collection_id: &str) -> Result<(), crate::common::error::DocumentError> {
    if collection_id.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule collection id must not be empty".to_string(),
        ));
    }
    Ok(())
}

fn validate_rule_id(rule_id: &str) -> Result<(), crate::common::error::DocumentError> {
    if rule_id.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule id must not be empty".to_string(),
        ));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_new_collection(collection: &NewCollection<'_>) -> Result<(), crate::common::error::DocumentError> {
    validate_collection_id(collection.id)?;
    if collection.name.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule collection name must not be empty".to_string(),
        ));
    }
    if collection.visibility.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule collection visibility must not be empty".to_string(),
        ));
    }
    if collection.now_rfc3339.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule collection timestamp must not be empty".to_string(),
        ));
    }
    for (index, tag) in collection.tags.iter().enumerate() {
        if tag.is_empty() {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "rule collection tag {index} must not be empty"
            )));
        }
    }
    Ok(())
}

fn validate_rule_json(rule: &serde_json::Value) -> Result<(), crate::common::error::DocumentError> {
    let Some(rule_object) = rule.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule must be a JSON object".to_string(),
        ));
    };
    let Some(rule_id) = rule_object.get("id").and_then(|value| value.as_str()) else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule id must be a string".to_string(),
        ));
    };
    validate_rule_id(rule_id)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_rule_can_be_added(
    value: &serde_json::Value,
    collection_id: &str,
    rule: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let collections = value["collections"].as_object().ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError("rule document collections must be an object".to_string())
    })?;
    let collection = collections
        .get(collection_id)
        .ok_or_else(|| crate::common::error::DocumentError::NotFound(format!("collection '{collection_id}'")))?;
    let rules = collection["rules"].as_array().ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "rule collection '{collection_id}' rules must be an array"
        ))
    })?;
    let rule_id = rule
        .get("id")
        .and_then(|value| value.as_str())
        .ok_or_else(|| crate::common::error::DocumentError::ValidationError("rule id must be a string".to_string()))?;
    if rules
        .iter()
        .any(|stored_rule| stored_rule.get("id").and_then(|value| value.as_str()) == Some(rule_id))
    {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "rule '{rule_id}' already exists in collection '{collection_id}'"
        )));
    }
    Ok(())
}

impl Default for RuleDocument {
    fn default() -> Self {
        Self::new()
    }
}
