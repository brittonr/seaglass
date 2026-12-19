//! Nickel pipeline codec adapter.

use crate::interchange::PipelineNickelCodec;
/// In authored Nickel, an absent optional field is omitted, not written as
/// `null`. Normalize the typed pipeline projection before either encoder.
fn authored_pipeline_value(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Result<serde_json::Value, crate::interchange::PipelineFormatError> {
    let mut value = serde_json::to_value(pipeline).map_err(|error| {
        crate::interchange::PipelineFormatError::DataLoading(format!(
            "Failed to serialize pipeline to Nickel: {error}"
        ))
    })?;
    omit_absent_fields(&mut value);
    if let Some(metadata) = value.get_mut("metadata").and_then(serde_json::Value::as_object_mut) {
        for field in ["created_at", "name"] {
            if metadata.get(field).and_then(serde_json::Value::as_str) == Some("") {
                metadata.remove(field);
            }
        }
    }
    let nodes = value
        .get_mut("pipeline")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| {
            crate::interchange::PipelineFormatError::DataLoading(
                "Serialized pipeline is missing its nodes".to_string(),
            )
        })?;
    for serialized in nodes {
        let record = serialized.as_object_mut().ok_or_else(|| {
            crate::interchange::PipelineFormatError::DataLoading(
                "Serialized pipeline node is not a record".to_string(),
            )
        })?;
        for field in ["input_source", "join_source"] {
            if let Some(serde_json::Value::String(source)) = record.get_mut(field) {
                match source.as_str() {
                    "Original" => *source = "original".to_string(),
                    "File" => *source = "file".to_string(),
                    _ => {}
                }
            }
        }
        for field in ["transformations", "validations"] {
            if let Some(serde_json::Value::Array(items)) = record.get_mut(field) {
                for item in items {
                    if let Some(fields) = item.as_object_mut() {
                        if fields.get("column").and_then(serde_json::Value::as_str) == Some("") {
                            fields.remove("column");
                        }
                    }
                }
            }
        }
        renumber_validations(record);
    }
    Ok(value)
}

/// Authored Nickel requires validation indices to increase strictly along the
/// array: its strict loader rejects duplicates and out-of-order values. Rules
/// authored without explicit indices carry the default `0` in the typed pipeline,
/// so a list where every rule does is emitted without indices, as authored, and
/// converts back to the same pipeline. Any other list that is not strictly
/// increasing is numbered by array position. The executor runs validations in
/// array order, so the order itself never changes.
fn renumber_validations(node: &mut serde_json::Map<String, serde_json::Value>) {
    let Some(serde_json::Value::Array(validations)) = node.get_mut("validations") else {
        return;
    };
    let index_of = |validation: &serde_json::Value| {
        validation
            .get("index")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_default()
    };
    if validations
        .windows(2)
        .all(|pair| matches!(pair, [first, second] if index_of(first) < index_of(second)))
    {
        return;
    }
    let unindexed = validations
        .iter()
        .all(|validation| index_of(validation) == 0);
    for (position, validation) in validations.iter_mut().enumerate() {
        let Some(fields) = validation.as_object_mut() else {
            continue;
        };
        if unindexed {
            fields.remove("index");
        } else {
            fields.insert("index".to_string(), serde_json::Value::from(position));
        }
    }
}

fn omit_absent_fields(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(fields) => {
            fields.retain(|_, field| !field.is_null());
            for field in fields.values_mut() {
                omit_absent_fields(field);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                omit_absent_fields(item);
            }
        }
        _ => {}
    }
}


/// Escape raw control characters the Nickel renderer leaves in string literals.
///
/// Newlines are the renderer's structural separators; every other control character is
/// escaped (`\t`, `\r`, `\u{0}`, ...) so a generated `.ncl` cannot contain a NUL, BEL,
/// or terminal escape sequence.
fn escape_raw_nickel_controls(source: String) -> String {
    use std::fmt::Write;

    if !source
        .chars()
        .any(|character| character.is_control() && character != '\n')
    {
        return source;
    }
    let mut escaped = String::with_capacity(source.len());
    for character in source.chars() {
        match character {
            '\n' => escaped.push(character),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            control if control.is_control() => {
                let _ = write!(escaped, "\\u{{{:x}}}", u32::from(control));
            }
            other => escaped.push(other),
        }
    }
    escaped
}

/// Authored Nickel pipeline codec.
#[derive(Debug, Default, Clone, Copy)]
pub struct NickelPipelineCodec;

impl PipelineNickelCodec for NickelPipelineCodec {
    fn encode(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<String, crate::interchange::PipelineFormatError> {
        let value = authored_pipeline_value(pipeline)?;
        let source = seaglass_config_nickel::to_nickel(&value).map_err(|error| {
            crate::interchange::PipelineFormatError::DataLoading(format!(
                "Failed to serialize pipeline to Nickel: {error}"
            ))
        })?;
        Ok(escape_raw_nickel_controls(source))
    }

    fn encode_styled(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<String, crate::interchange::PipelineFormatError> {
        let value = authored_pipeline_value(pipeline)?;
        Ok(escape_raw_nickel_controls(
            seaglass_config_nickel::pipeline_value_to_nickel_with_stdlib(&value),
        ))
    }

    fn decode(
        &self,
        text: &str,
    ) -> Result<seaglass_types::pipeline::Pipeline, crate::interchange::PipelineFormatError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        seaglass_config_nickel::validate_nickel_source_depth(text).map_err(|error| {
            crate::interchange::PipelineFormatError::DataLoading(format!(
                "Nickel source depth preflight failed: {error}"
            ))
        })?;
        let mut pipeline: seaglass_types::pipeline::Pipeline =
            seaglass_config_nickel::evaluate_pipeline_strict_str(text).map_err(|error| {
                crate::interchange::PipelineFormatError::DataLoading(format!(
                    "Failed to deserialize pipeline from Nickel: {error}"
                ))
            })?;
        pipeline.force_rebuild_index();
        Ok(pipeline)
    }
}
