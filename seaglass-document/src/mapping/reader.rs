//! Materialize: Automerge document → mapping data as serde_json::Value.

use automerge::ReadDoc;

use crate::common::schema_helpers::*;

/// Materialize a mapping document as JSON Value.
pub fn materialize(
    doc: &automerge::AutoCommit,
) -> Result<serde_json::Value, crate::common::error::DocumentError> {
    materialize_from(doc, &automerge::ROOT)
}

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

    // Source
    let source = match get_map(doc, parent, super::schema::SOURCE)? {
        Some(obj) => materialize_endpoint(doc, &obj)?,
        None => serde_json::Value::Null,
    };
    result.insert("source".to_string(), source);

    // Target
    let target = match get_map(doc, parent, super::schema::TARGET)? {
        Some(obj) => materialize_endpoint(doc, &obj)?,
        None => serde_json::Value::Null,
    };
    result.insert("target".to_string(), target);

    // Mappings
    let mut mappings = Vec::new();
    if let Some(list) = get_list(doc, parent, super::schema::MAPPINGS)? {
        let len = list_length(doc, &list);
        for i in 0..len {
            if let Some(m_obj) = get_list_map(doc, &list, i)? {
                let json_str =
                    get_string(doc, &m_obj, super::schema::MAPPING_JSON)?.ok_or_else(|| {
                        crate::common::error::DocumentError::MaterializeError(format!(
                            "mapping at index {i} is missing stored mapping JSON"
                        ))
                    })?;
                let mapping_val: serde_json::Value =
                    serde_json::from_str(&json_str).map_err(|e| {
                        crate::common::error::DocumentError::MaterializeError(format!(
                            "mapping at index {i} has invalid stored mapping JSON: {e}"
                        ))
                    })?;
                let mapping_index = u32::try_from(i).map_err(|_| {
                    crate::common::error::DocumentError::MaterializeError(
                        "mapping index exceeds u32 boundary".to_string(),
                    )
                })?;
                super::boundary::validate_stored_mapping_value(mapping_index, &mapping_val)?;
                mappings.push(mapping_val);
            }
        }
    }
    result.insert("mappings".to_string(), serde_json::Value::Array(mappings));

    // Validation
    let validation = match get_map(doc, parent, super::schema::VALIDATION)? {
        Some(val_obj) => {
            let json_str = get_string(doc, &val_obj, "json")?.ok_or_else(|| {
                crate::common::error::DocumentError::MaterializeError(
                    "validation config is missing stored JSON".to_string(),
                )
            })?;
            serde_json::from_str(&json_str).map_err(|e| {
                crate::common::error::DocumentError::MaterializeError(format!(
                    "validation config has invalid stored JSON: {e}"
                ))
            })?
        }
        None => serde_json::Value::Null,
    };
    result.insert("validation".to_string(), validation);

    Ok(serde_json::Value::Object(result))
}

fn materialize_endpoint(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
) -> Result<serde_json::Value, crate::common::error::DocumentError> {
    let mut map = serde_json::Map::new();

    if let Some(fmt) = get_string(doc, obj, super::schema::FORMAT)? {
        map.insert("format".to_string(), serde_json::Value::String(fmt));
    }
    if let Some(schema) = get_string(doc, obj, super::schema::SCHEMA_PATH)? {
        map.insert("schema".to_string(), serde_json::Value::String(schema));
    }
    if let Some(opts_obj) = get_map(doc, obj, super::schema::OPTIONS)? {
        let opts = materialize_scalar_map(doc, &opts_obj)?;
        map.insert("options".to_string(), opts);
    }

    Ok(serde_json::Value::Object(map))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
fn materialize_scalar_map(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
) -> Result<serde_json::Value, crate::common::error::DocumentError> {
    let mut map = serde_json::Map::new();
    let mut keys: Vec<String> = doc.keys(obj).map(|key| key.to_string()).collect();
    keys.sort();
    for key in keys {
        let value = doc.get(obj, key.as_str()).map_err(|e| {
            crate::common::error::DocumentError::MaterializeError(format!(
                "get mapping scalar '{key}': {e}"
            ))
        })?;
        let Some((automerge::Value::Scalar(scalar), _)) = value else {
            continue;
        };
        match scalar.as_ref() {
            automerge::ScalarValue::Str(s) => {
                map.insert(key, serde_json::Value::String(s.to_string()));
            }
            automerge::ScalarValue::F64(f) => {
                let Some(n) = serde_json::Number::from_f64(*f) else {
                    return Err(crate::common::error::DocumentError::MaterializeError(
                        format!("mapping scalar field '{key}' must be finite"),
                    ));
                };
                map.insert(key, serde_json::Value::Number(n));
            }
            automerge::ScalarValue::Int(i) => {
                map.insert(key, serde_json::Value::Number((*i).into()));
            }
            automerge::ScalarValue::Uint(u) => {
                map.insert(key, serde_json::Value::Number((*u).into()));
            }
            automerge::ScalarValue::Boolean(b) => {
                map.insert(key, serde_json::Value::Bool(*b));
            }
            automerge::ScalarValue::Null => {
                map.insert(key, serde_json::Value::Null);
            }
            _ => {}
        }
    }
    Ok(serde_json::Value::Object(map))
}
