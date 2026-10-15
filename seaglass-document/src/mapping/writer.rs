//! Hydrate: mapping document data → Automerge document.
//!
//! Works with serde_json::Value to avoid depending on seaglass-mapping.

use crate::common::schema_helpers::*;

/// Hydrate a MappingDocument from a serde_json::Value.
pub fn hydrate(
    value: &serde_json::Value,
) -> Result<automerge::AutoCommit, crate::common::error::DocumentError> {
    try_hydrate(value)
}

pub fn try_hydrate(
    value: &serde_json::Value,
) -> Result<automerge::AutoCommit, crate::common::error::DocumentError> {
    validate_mapping_document_for_hydration(value)?;
    let mut doc = automerge::AutoCommit::new();
    hydrate_into(&mut doc, &automerge::ROOT, value)?;
    Ok(doc)
}

/// Hydrate into an existing document at the given parent.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
pub fn hydrate_into(
    doc: &mut automerge::AutoCommit,
    parent: &automerge::ObjId,
    value: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    validate_mapping_document_for_hydration(value)?;

    let Some(root_map) = value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "mapping document must be a JSON object".to_string(),
        ));
    };

    // Metadata
    if let Some(meta) = root_map.get("metadata") {
        let meta_obj = put_map(doc, parent, super::schema::METADATA)?;
        hydrate_json_scalars(doc, &meta_obj, meta)?;
    }

    // Source endpoint
    if let Some(source) = root_map.get("source") {
        let src_obj = put_map(doc, parent, super::schema::SOURCE)?;
        hydrate_endpoint(doc, &src_obj, source)?;
    }

    // Target endpoint
    if let Some(target) = root_map.get("target") {
        let tgt_obj = put_map(doc, parent, super::schema::TARGET)?;
        hydrate_endpoint(doc, &tgt_obj, target)?;
    }

    // Mappings — each stored as a JSON blob with extracted key fields
    if let Some(serde_json::Value::Array(mappings)) = root_map.get("mappings") {
        let mappings_list = put_list(doc, parent, super::schema::MAPPINGS)?;
        for (i, mapping) in mappings.iter().enumerate() {
            let m_obj = insert_map_in_list(doc, &mappings_list, i)?;
            // Extract target_field for keying
            if let Some(tf) = mapping.get("target_field").and_then(|v| v.as_str()) {
                put_string(doc, &m_obj, super::schema::TARGET_FIELD, Some(tf))?;
            }
            // Store full mapping as canonical JSON.
            let canonical_mapping = super::boundary::canonicalize_json_value(mapping);
            let json_str = serde_json::to_string(&canonical_mapping).map_err(|e| {
                crate::common::error::DocumentError::HydrateError(format!(
                    "serialize mapping JSON: {e}"
                ))
            })?;
            put_string(doc, &m_obj, super::schema::MAPPING_JSON, Some(&json_str))?;
        }
    }

    // Validation config
    if let Some(val) = root_map.get("validation") {
        if !val.is_null() {
            let val_obj = put_map(doc, parent, super::schema::VALIDATION)?;
            let json_str = serde_json::to_string(val).map_err(|e| {
                crate::common::error::DocumentError::HydrateError(format!(
                    "serialize validation JSON: {e}"
                ))
            })?;
            put_string(doc, &val_obj, "json", Some(&json_str))?;
        }
    }

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
fn validate_mapping_document_for_hydration(
    value: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(root_map) = value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "mapping document must be a JSON object".to_string(),
        ));
    };

    if let Some(metadata) = root_map.get("metadata") {
        validate_json_object(metadata, "mapping metadata")?;
    }
    if let Some(source) = root_map.get("source") {
        validate_endpoint_for_hydration(source, "source")?;
    }
    if let Some(target) = root_map.get("target") {
        validate_endpoint_for_hydration(target, "target")?;
    }
    if let Some(mappings) = root_map.get("mappings") {
        let Some(mapping_items) = mappings.as_array() else {
            return Err(crate::common::error::DocumentError::ValidationError(
                "mapping document mappings must be a JSON array".to_string(),
            ));
        };
        for (index, mapping) in mapping_items.iter().enumerate() {
            let mapping_index = u32::try_from(index).map_err(|_| {
                crate::common::error::DocumentError::HydrateError(
                    "mapping index exceeds u32 boundary".to_string(),
                )
            })?;
            validate_mapping_for_hydration(mapping_index, mapping)?;
        }
    }

    Ok(())
}

fn validate_json_object(
    value: &serde_json::Value,
    subject: &str,
) -> Result<(), crate::common::error::DocumentError> {
    if !value.is_object() {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!("{subject} must be a JSON object"),
        ));
    }
    Ok(())
}

fn validate_endpoint_for_hydration(
    value: &serde_json::Value,
    subject: &str,
) -> Result<(), crate::common::error::DocumentError> {
    super::boundary::validate_endpoint_request(super::boundary::EndpointValidationRequest {
        value,
        subject,
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
fn validate_mapping_for_hydration(
    index: u32,
    mapping: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    super::boundary::validate_mapping_request(super::boundary::MappingValidationRequest {
        value: mapping,
        subject: super::boundary::MappingValidationSubject::HydrationIndex(index),
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
pub(crate) fn hydrate_endpoint(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    value: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(map) = value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "mapping endpoint must be a JSON object".to_string(),
        ));
    };
    if let Some(fmt) = map.get("format").and_then(|v| v.as_str()) {
        put_string(doc, obj, super::schema::FORMAT, Some(fmt))?;
    }
    if let Some(schema) = map.get("schema").and_then(|v| v.as_str()) {
        put_string(doc, obj, super::schema::SCHEMA_PATH, Some(schema))?;
    }
    if let Some(opts) = map.get("options") {
        if !opts.is_null() {
            let opts_obj = put_map(doc, obj, super::schema::OPTIONS)?;
            hydrate_json_scalars(doc, &opts_obj, opts)?;
        }
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
fn hydrate_json_scalars(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    value: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(map) = value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(
            "mapping scalar map must be a JSON object".to_string(),
        ));
    };
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort();
    for key in keys {
        let val = &map[key];
        match val {
            serde_json::Value::String(s) => put_string(doc, obj, key, Some(s))?,
            serde_json::Value::Number(n) => {
                if let Some(f) = n.as_f64() {
                    put_f64(doc, obj, key, f)?;
                }
            }
            serde_json::Value::Bool(b) => put_bool(doc, obj, key, *b)?,
            _ => {}
        }
    }
    Ok(())
}
