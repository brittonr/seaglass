/// Hydrate a rule library JSON value into a fresh document.
pub fn hydrate(value: &serde_json::Value) -> Result<automerge::AutoCommit, crate::common::error::DocumentError> {
    try_hydrate(value)
}

pub fn try_hydrate(value: &serde_json::Value) -> Result<automerge::AutoCommit, crate::common::error::DocumentError> {
    validate_rule_library_for_hydration(value)?;
    let mut doc = automerge::AutoCommit::new();
    hydrate_into(&mut doc, &automerge::ROOT, value)?;
    Ok(doc)
}

/// Hydrate into an existing document at the given parent.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
pub fn hydrate_into(
    doc: &mut automerge::AutoCommit,
    parent: &automerge::ObjId,
    value: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    validate_rule_library_for_hydration(value)?;

    let Some(root_map) = value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule library must be a JSON object".to_string(),
        ));
    };

    // Metadata
    if let Some(meta) = root_map.get("metadata") {
        let meta_obj = put_map(doc, parent, super::schema::METADATA)?;
        hydrate_json_map(doc, &meta_obj, meta)?;
    }

    // Global tags
    if let Some(serde_json::Value::Array(tags)) = root_map.get("global_tags") {
        let tags_list = put_list(doc, parent, super::schema::GLOBAL_TAGS)?;
        for (i, tag) in tags.iter().enumerate() {
            if let Some(s) = tag.as_str() {
                insert_string_in_list(doc, &tags_list, i, s)?;
            }
        }
    }

    // Collections — stored as a map keyed by collection ID
    if let Some(serde_json::Value::Object(collections)) = root_map.get("collections") {
        let colls_obj = put_map(doc, parent, super::schema::COLLECTIONS)?;
        for (coll_id, coll_val) in collections {
            let coll_obj = put_map(doc, &colls_obj, coll_id)?;
            hydrate_collection(doc, &coll_obj, coll_val)?;
        }
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
pub(crate) fn hydrate_collection(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    value: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(map) = value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule collection must be a JSON object".to_string(),
        ));
    };

    // Scalar fields
    for key in &[
        super::schema::ID,
        super::schema::NAME,
        super::schema::DESCRIPTION,
        super::schema::CREATED_AT,
        super::schema::UPDATED_AT,
        super::schema::CREATED_BY,
        super::schema::VERSION,
        super::schema::CHECKSUM,
        super::schema::SHARE_URL,
        super::schema::VISIBILITY,
    ] {
        if let Some(val) = map.get(*key) {
            put_string(doc, obj, key, val.as_str())?;
        }
    }

    // String list fields
    for key in &[super::schema::TAGS, super::schema::RULE_ORDER, super::schema::SUBCOLLECTIONS, super::schema::CONTRIBUTORS] {
        if let Some(serde_json::Value::Array(arr)) = map.get(*key) {
            let list = put_list(doc, obj, key)?;
            for (i, item) in arr.iter().enumerate() {
                if let Some(s) = item.as_str() {
                    insert_string_in_list(doc, &list, i, s)?;
                }
            }
        }
    }

    // Rules — each rule stored as a JSON string blob for full fidelity
    if let Some(serde_json::Value::Array(rules)) = map.get("rules") {
        let rules_list = put_list(doc, obj, super::schema::RULES)?;
        for (i, rule) in rules.iter().enumerate() {
            let rule_obj = insert_map_in_list(doc, &rules_list, i)?;
            // Extract the rule ID for keying
            if let Some(id) = rule.get("id").and_then(|v| v.as_str()) {
                put_string(doc, &rule_obj, super::schema::ID, Some(id))?;
            }
            // Store full rule JSON
            let json_str = serde_json::to_string(rule)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("serialize rule JSON: {e}")))?;
            put_string(doc, &rule_obj, super::schema::RULE_JSON, Some(&json_str))?;
        }
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_rule_library_for_hydration(value: &serde_json::Value) -> Result<(), crate::common::error::DocumentError> {
    let Some(root_map) = value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule library must be a JSON object".to_string(),
        ));
    };

    if let Some(metadata) = root_map.get("metadata") {
        validate_optional_object(metadata, "rule library metadata")?;
    }

    if let Some(tags) = root_map.get("global_tags") {
        validate_string_array(tags, "rule library global_tags")?;
    }

    let Some(collections) = root_map.get("collections") else {
        return Ok(());
    };
    let Some(collection_map) = collections.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "rule library collections must be a JSON object".to_string(),
        ));
    };

    for (collection_id, collection_value) in collection_map {
        validate_collection_id(collection_id)?;
        validate_collection_for_hydration(collection_id, collection_value)?;
    }

    Ok(())
}
