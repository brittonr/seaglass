//! Mapping-family Automerge storage adapter.
//!
//! Public document methods validate and plan domain facts before calling this
//! module. This module owns the selected mapping family's Automerge object,
//! list, read, write, and delete mechanics.

use automerge::transaction::Transactable;
use automerge::ReadDoc;

use crate::common::schema_helpers::*;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
pub fn update_metadata(
    doc: &mut automerge::AutoCommit,
    request: super::boundary::MetadataUpdateRequest<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    let meta_obj = match get_map(doc, &automerge::ROOT, super::schema::METADATA)? {
        Some(obj) => obj,
        None => put_map(doc, &automerge::ROOT, super::schema::METADATA)?,
    };

    if let Some(name) = request.name {
        put_string(doc, &meta_obj, super::schema::NAME, Some(name))?;
    }
    if let Some(version) = request.version {
        put_string(doc, &meta_obj, super::schema::VERSION, Some(version))?;
    }
    if let Some(description) = request.description {
        put_string(
            doc,
            &meta_obj,
            super::schema::DESCRIPTION,
            Some(description),
        )?;
    }
    if let Some(author) = request.author {
        put_string(doc, &meta_obj, super::schema::AUTHOR, Some(author))?;
    }

    Ok(())
}

pub fn replace_endpoint(
    doc: &mut automerge::AutoCommit,
    kind: super::boundary::MappingEndpointKind,
    endpoint: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    let key = endpoint_storage_key(kind);
    if get_map(doc, &automerge::ROOT, key)?.is_some() {
        doc.delete(&automerge::ROOT, key).map_err(|error| {
            crate::common::error::DocumentError::HydrateError(format!(
                "delete {}: {error}",
                kind.subject()
            ))
        })?;
    }
    let endpoint_obj = put_map(doc, &automerge::ROOT, key)?;
    super::hydrate::hydrate_endpoint(doc, &endpoint_obj, endpoint)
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
pub fn append_mapping(
    doc: &mut automerge::AutoCommit,
    plan: &super::boundary::MappingAdditionPlan,
) -> Result<(), crate::common::error::DocumentError> {
    let mappings_list = match get_list(doc, &automerge::ROOT, super::schema::MAPPINGS)? {
        Some(list) => list,
        None => put_list(doc, &automerge::ROOT, super::schema::MAPPINGS)?,
    };
    let len = doc.length(&mappings_list);

    let mapping_obj = doc
        .insert_object(&mappings_list, len, automerge::ObjType::Map)
        .map_err(|error| {
            crate::common::error::DocumentError::HydrateError(format!("insert mapping: {error}"))
        })?;

    if let Some(target_field) = plan.target_field.as_deref() {
        put_string(
            doc,
            &mapping_obj,
            super::schema::TARGET_FIELD,
            Some(target_field),
        )?;
    }

    let json_str = serde_json::to_string(&plan.canonical_mapping).map_err(|error| {
        crate::common::error::DocumentError::HydrateError(format!(
            "serialize mapping JSON: {error}"
        ))
    })?;
    put_string(
        doc,
        &mapping_obj,
        super::schema::MAPPING_JSON,
        Some(&json_str),
    )?;

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub fn remove_mapping(
    doc: &mut automerge::AutoCommit,
    plan: super::boundary::MappingRemovalPlan,
) -> Result<(), crate::common::error::DocumentError> {
    let mappings_list = get_list(doc, &automerge::ROOT, super::schema::MAPPINGS)?
        .ok_or_else(|| crate::common::error::DocumentError::NotFound("mappings list".into()))?;

    doc.delete(&mappings_list, plan.stored_index)
        .map_err(|error| {
            crate::common::error::DocumentError::HydrateError(format!("delete mapping: {error}"))
        })?;
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "stable mapping endpoint domain requires every endpoint variant to map to an explicit storage key"
    )
)]
const fn endpoint_storage_key(kind: super::boundary::MappingEndpointKind) -> &'static str {
    match kind {
        super::boundary::MappingEndpointKind::Source => super::schema::SOURCE,
        super::boundary::MappingEndpointKind::Target => super::schema::TARGET,
    }
}
