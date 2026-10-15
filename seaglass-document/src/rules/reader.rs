//! Materialize: Automerge document → rule library as serde_json::Value.
//!
//! Returns a serde_json::Value that the caller deserializes into
//! RuleLibrary/RuleCollection. Keeps seaglass-document free of
//! the seaglass-validation dependency.

use automerge::ReadDoc;

use crate::common::schema_helpers::*;

/// Materialize a rule library from an Automerge document as JSON Value.
pub fn materialize(
    doc: &automerge::AutoCommit,
) -> Result<serde_json::Value, crate::common::error::DocumentError> {
    materialize_from(doc, &automerge::ROOT)
}

/// Materialize from a specific parent object.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
pub fn materialize_from(
    doc: &automerge::AutoCommit,
    parent: &automerge::ObjId,
) -> Result<serde_json::Value, crate::common::error::DocumentError> {
    let mut result = serde_json::Map::new();

    // Metadata
    let metadata = match get_map(doc, parent, super::schema::METADATA)? {
        Some(obj) => materialize_scalar_map(doc, &obj)?,
        None => serde_json::Value::Object(serde_json::Map::new()),
    };
    result.insert("metadata".to_string(), metadata);

    // Global tags
    let global_tags = materialize_string_list_from_parent(doc, parent, super::schema::GLOBAL_TAGS)?;
    result.insert(
        "global_tags".to_string(),
        serde_json::Value::Array(global_tags),
    );

    // Collections
    let mut collections = serde_json::Map::new();
    if let Some(colls_obj) = get_map(doc, parent, super::schema::COLLECTIONS)? {
        for coll_id in doc.keys(&colls_obj) {
            if let Some(coll_obj) = get_map(doc, &colls_obj, &coll_id)? {
                let coll_val = materialize_collection(doc, &coll_obj)?;
                collections.insert(coll_id.to_string(), coll_val);
            }
        }
    }
    result.insert(
        "collections".to_string(),
        serde_json::Value::Object(collections),
    );

    // Derived fields — empty, rebuilt by caller
    result.insert(
        "search_index".to_string(),
        serde_json::Value::Object(serde_json::Map::new()),
    );
    result.insert(
        "recent_collections".to_string(),
        serde_json::Value::Array(Vec::new()),
    );

    Ok(serde_json::Value::Object(result))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
fn materialize_collection(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
) -> Result<serde_json::Value, crate::common::error::DocumentError> {
    let mut map = serde_json::Map::new();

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
        match get_string(doc, obj, key)? {
            Some(val) => {
                map.insert(key.to_string(), serde_json::Value::String(val));
            }
            None => {
                map.insert(key.to_string(), serde_json::Value::Null);
            }
        }
    }

    // String list fields
    for key in &[
        super::schema::TAGS,
        super::schema::RULE_ORDER,
        super::schema::SUBCOLLECTIONS,
        super::schema::CONTRIBUTORS,
    ] {
        let items = materialize_string_list_from_parent(doc, obj, key)?;
        map.insert(key.to_string(), serde_json::Value::Array(items));
    }

    // Rules — each stored as ID + JSON blob, deserialize back
    let mut rules = Vec::new();
    if let Some(rules_list) = get_list(doc, obj, super::schema::RULES)? {
        let len = list_length(doc, &rules_list);
        for i in 0..len {
            if let Some(rule_obj) = get_list_map(doc, &rules_list, i)? {
                let json_str =
                    get_string(doc, &rule_obj, super::schema::RULE_JSON)?.ok_or_else(|| {
                        crate::common::error::DocumentError::MaterializeError(format!(
                            "rule at index {i} is missing stored rule JSON"
                        ))
                    })?;
                let rule_val: serde_json::Value = serde_json::from_str(&json_str).map_err(|e| {
                    crate::common::error::DocumentError::MaterializeError(format!(
                        "rule at index {i} has invalid stored rule JSON: {e}"
                    ))
                })?;
                validate_materialized_rule(i, &rule_val)?;
                rules.push(rule_val);
            }
        }
    }
    map.insert("rules".to_string(), serde_json::Value::Array(rules));

    Ok(serde_json::Value::Object(map))
}

fn validate_materialized_rule(
    index: usize,
    rule: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(rule_object) = rule.as_object() else {
        return Err(crate::common::error::DocumentError::MaterializeError(
            format!("rule at index {index} must be a JSON object"),
        ));
    };
    let Some(rule_id) = rule_object.get("id").and_then(|value| value.as_str()) else {
        return Err(crate::common::error::DocumentError::MaterializeError(
            format!("rule at index {index} id must be a string"),
        ));
    };
    if rule_id.is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(
            format!("rule at index {index} id must not be empty"),
        ));
    }
    Ok(())
}

/// Materialize a flat Automerge map into a JSON object (scalars only).
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
fn materialize_scalar_field(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
) -> Result<Option<serde_json::Value>, crate::common::error::DocumentError> {
    let Some((stored_value, _)) = doc.get(obj, key).map_err(|err| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "get metadata field '{key}': {err}"
        ))
    })?
    else {
        return Ok(None);
    };

    match stored_value {
        automerge::Value::Scalar(scalar) => match scalar.as_ref() {
            automerge::ScalarValue::Str(value) => {
                Ok(Some(serde_json::Value::String(value.to_string())))
            }
            automerge::ScalarValue::F64(value) => {
                let Some(number_value) = serde_json::Number::from_f64(*value) else {
                    return Err(crate::common::error::DocumentError::MaterializeError(
                        format!("metadata field '{key}' must be finite"),
                    ));
                };
                Ok(Some(serde_json::Value::Number(number_value)))
            }
            automerge::ScalarValue::Int(value) => {
                Ok(Some(serde_json::Value::Number((*value).into())))
            }
            automerge::ScalarValue::Uint(value) => {
                Ok(Some(serde_json::Value::Number((*value).into())))
            }
            automerge::ScalarValue::Boolean(value) => Ok(Some(serde_json::Value::Bool(*value))),
            _ => Err(crate::common::error::DocumentError::MaterializeError(
                format!(
                "metadata field '{key}' must be a string, number, or bool; found unsupported scalar"
            ),
            )),
        },
        automerge::Value::Object(_) => Err(crate::common::error::DocumentError::MaterializeError(
            format!("metadata field '{key}' must be a string, number, or bool; found object"),
        )),
    }
}

fn materialize_scalar_map(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
) -> Result<serde_json::Value, crate::common::error::DocumentError> {
    let mut map = serde_json::Map::new();

    for key in doc.keys(obj) {
        let Some(value) = materialize_scalar_field(doc, obj, &key)? else {
            continue;
        };
        map.insert(key.to_string(), value);
    }

    Ok(serde_json::Value::Object(map))
}

fn materialize_string_list_from_parent(
    doc: &automerge::AutoCommit,
    parent: &automerge::ObjId,
    key: &str,
) -> Result<Vec<serde_json::Value>, crate::common::error::DocumentError> {
    match get_list(doc, parent, key)? {
        Some(list) => {
            let len = list_length(doc, &list);
            let mut result = Vec::with_capacity(len);
            for i in 0..len {
                let s = get_list_string(doc, &list, i)?.ok_or_else(|| {
                    crate::common::error::DocumentError::MaterializeError(format!(
                        "list '{key}' item {i} is missing"
                    ))
                })?;
                if s.is_empty() {
                    return Err(crate::common::error::DocumentError::MaterializeError(
                        format!("list '{key}' item {i} must not be empty"),
                    ));
                }
                result.push(serde_json::Value::String(s));
            }
            Ok(result)
        }
        None => Ok(Vec::new()),
    }
}
