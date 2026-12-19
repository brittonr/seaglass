//! Lossless source fields in the Automerge pipeline node schema.

use crate::common::error::DocumentError;
use crate::common::schema_helpers::{get_string, put_string};
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::NodeId;

/// Write the primary source and its explicit variant; the scalar remains readable by older documents.
pub fn put_input_source(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    source: &InputSource,
) -> Result<(), DocumentError> {
    put_source(
        doc,
        obj,
        super::schema::INPUT_SOURCE,
        super::schema::INPUT_SOURCE_KIND,
        source,
    )
}

/// Write or remove both parts of the optional secondary source.
pub fn put_join_source(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    source: Option<&InputSource>,
) -> Result<(), DocumentError> {
    match source {
        Some(source) => put_source(
            doc,
            obj,
            super::schema::JOIN_SOURCE,
            super::schema::JOIN_SOURCE_KIND,
            source,
        ),
        None => {
            put_string(doc, obj, super::schema::JOIN_SOURCE, None)?;
            put_string(doc, obj, super::schema::JOIN_SOURCE_KIND, None)
        }
    }
}

fn put_source(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
    kind_key: &str,
    source: &InputSource,
) -> Result<(), DocumentError> {
    let kind = match source {
        InputSource::Original => "original",
        InputSource::File => "file",
        InputSource::Node(_) => "node",
        InputSource::NodeUnmatched(_) => "node_unmatched",
    };
    put_string(doc, obj, key, Some(source.as_str()))?;
    put_string(doc, obj, kind_key, Some(kind))
}

pub(crate) fn read_input_source(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
) -> Result<InputSource, DocumentError> {
    read_source(
        doc,
        obj,
        super::schema::INPUT_SOURCE,
        super::schema::INPUT_SOURCE_KIND,
    )?
    .ok_or_else(|| {
        DocumentError::MaterializeError("pipeline node input_source must be a string".to_string())
    })
}

pub(crate) fn read_join_source(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
) -> Result<Option<InputSource>, DocumentError> {
    read_source(
        doc,
        obj,
        super::schema::JOIN_SOURCE,
        super::schema::JOIN_SOURCE_KIND,
    )
}

fn read_source(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
    kind_key: &str,
) -> Result<Option<InputSource>, DocumentError> {
    let value = get_string(doc, obj, key)?;
    let kind = get_string(doc, obj, kind_key)?;
    match (value, kind.as_deref()) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err(DocumentError::MaterializeError(format!(
            "pipeline node {kind_key} has no {key}"
        ))),
        (Some(value), None) => InputSource::from_owned_string(value)
            .map(Some)
            .map_err(|error| {
                DocumentError::MaterializeError(format!(
                    "pipeline node {key} has invalid source: {error}"
                ))
            }),
        (Some(value), Some("original")) if value == "original" => Ok(Some(InputSource::Original)),
        (Some(value), Some("file")) if value == "file" => Ok(Some(InputSource::File)),
        (Some(value), Some("node")) => NodeId::try_from(value)
            .map(|id| Some(InputSource::Node(id)))
            .map_err(|error| {
                DocumentError::MaterializeError(format!(
                    "pipeline node {key} has invalid node id: {error}"
                ))
            }),
        (Some(value), Some("node_unmatched")) => NodeId::try_from(value)
            .map(|id| Some(InputSource::NodeUnmatched(id)))
            .map_err(|error| {
                DocumentError::MaterializeError(format!(
                    "pipeline node {key} has invalid node id: {error}"
                ))
            }),
        _ => Err(DocumentError::MaterializeError(format!(
            "pipeline node {key} has invalid source kind or value"
        ))),
    }
}
