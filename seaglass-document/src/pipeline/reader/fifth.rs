fn checked_u32(value: u64, field: &str) -> Result<u32, crate::common::error::DocumentError> {
    u32::try_from(value).map_err(|_| {
        crate::common::error::DocumentError::MaterializeError(format!("{field} value {value} exceeds u32::MAX"))
    })
}

enum PositionCoordinate {
    X,
    Y,
}

impl PositionCoordinate {
    const fn key(&self) -> &'static str {
        match self {
            Self::X => super::schema::X,
            Self::Y => super::schema::Y,
        }
    }
}

fn require_position_coordinate(
    doc: &automerge::AutoCommit,
    position_obj: &automerge::ObjId,
    node_id: &str,
    coordinate: PositionCoordinate,
) -> Result<f32, crate::common::error::DocumentError> {
    let coordinate_key = coordinate.key();
    let coordinate = get_f64(doc, position_obj, coordinate_key)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "pipeline node '{node_id}' position {coordinate_key} coordinate is required"
        ))
    })?;
    Ok(coordinate as f32)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn parse_transformation_type(type_name: &str) -> seaglass_types::parsed::TransformationType {
    match type_name.parse::<seaglass_types::parsed::TransformationType>() {
        Ok(parsed_type) => parsed_type,
        Err(never) => match never {},
    }
}

fn parse_version(version: &str) -> Result<seaglass_types::parsed::SemVer, crate::common::error::DocumentError> {
    version.parse::<seaglass_types::parsed::SemVer>().map_err(|error| {
        crate::common::error::DocumentError::MaterializeError(format!("pipeline version '{version}' is invalid: {error}"))
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
enum PipelineFormatField {
    Input,
    Output,
}

impl PipelineFormatField {
    const fn key(&self) -> &'static str {
        match self {
            Self::Input => super::schema::INPUT_FORMAT,
            Self::Output => super::schema::OUTPUT_FORMAT,
        }
    }
}

fn parse_file_format(
    field: PipelineFormatField,
    format: &str,
) -> Result<seaglass_types::parsed::ParsedFileFormat, crate::common::error::DocumentError> {
    let field_key = field.key();
    format.parse::<seaglass_types::parsed::ParsedFileFormat>().map_err(|error| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "pipeline {field_key} value '{format}' is invalid: {error}"
        ))
    })
}
