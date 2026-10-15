pub const MAX_MAPPINGS: u32 = 500;

const FORMAT_FIELD: &str = "format";
const SCHEMA_FIELD: &str = "schema";
const OPTIONS_FIELD: &str = "options";
const SOURCE_FIELD: &str = "source_field";
const TARGET_FIELD: &str = "target_field";
const MAPPINGS_FIELD: &str = "mappings";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub enum MappingEndpointKind {
    Source,
    Target,
}

impl MappingEndpointKind {
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "stable mapping endpoint domain requires every source and target variant to have an explicit wire name"))]
    pub const fn subject(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Target => "target",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndpointValidationRequest<'a> {
    pub value: &'a serde_json::Value,
    pub subject: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub struct MappingValidationRequest<'a> {
    pub value: &'a serde_json::Value,
    pub subject: MappingValidationSubject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub enum MappingValidationSubject {
    HydrationIndex(u32),
    Mutation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetadataUpdateRequest<'a> {
    pub name: Option<&'a str>,
    pub version: Option<&'a str>,
    pub description: Option<&'a str>,
    pub author: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub struct MappingDocumentFacts {
    pub mapping_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub struct MappingAdditionPlan {
    pub target_field: Option<String>,
    pub canonical_mapping: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub struct MappingRemovalPlan {
    pub stored_index: usize,
    pub mapping_count: u32,
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
pub fn validate_endpoint_request(
    request: EndpointValidationRequest<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(map) = request.value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "mapping {} endpoint must be a JSON object",
            request.subject
        )));
    };

    if let Some(format) = map.get(FORMAT_FIELD).and_then(|value| value.as_str()) {
        if format.is_empty() {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "mapping {} format must not be empty",
                request.subject
            )));
        }
    }
    if let Some(schema) = map.get(SCHEMA_FIELD).and_then(|value| value.as_str()) {
        if schema.is_empty() {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "mapping {} schema must not be empty",
                request.subject
            )));
        }
    }
    if let Some(options) = map.get(OPTIONS_FIELD) {
        if !options.is_null() && !options.is_object() {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "mapping {} options must be a JSON object",
                request.subject
            )));
        }
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub fn validate_mapping_request(
    request: MappingValidationRequest<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    let subject = mapping_subject(request.subject);
    let Some(map) = request.value.as_object() else {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "{subject} must be a JSON object"
        )));
    };
    let Some(target_field) = map.get(TARGET_FIELD).and_then(|value| value.as_str()) else {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "{subject} target_field must be a string"
        )));
    };
    if target_field.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "{subject} target_field must not be empty"
        )));
    }
    if let Some(source_field) = map.get(SOURCE_FIELD).and_then(|value| value.as_str()) {
        if source_field.is_empty() {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "{subject} source_field must not be empty"
            )));
        }
    }
    Ok(())
}

pub fn validate_metadata_update_request(
    request: MetadataUpdateRequest<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    validate_optional_non_empty("mapping metadata name", request.name)?;
    validate_optional_non_empty("mapping metadata version", request.version)?;
    validate_optional_non_empty("mapping metadata description", request.description)?;
    validate_optional_non_empty("mapping metadata author", request.author)?;
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub fn mapping_document_facts(snapshot: &serde_json::Value) -> Result<MappingDocumentFacts, crate::common::error::DocumentError> {
    let Some(mappings) = snapshot.get(MAPPINGS_FIELD) else {
        return Ok(MappingDocumentFacts { mapping_count: 0 });
    };
    let Some(mapping_items) = mappings.as_array() else {
        return Err(crate::common::error::DocumentError::MaterializeError(
            "mapping document mappings must be a JSON array".to_string(),
        ));
    };
    let mapping_count = u32::try_from(mapping_items.len()).map_err(|_| {
        crate::common::error::DocumentError::CapacityExceeded("mapping count exceeds u32 boundary".to_string())
    })?;

    Ok(MappingDocumentFacts { mapping_count })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub fn plan_add_mapping(
    snapshot: &serde_json::Value,
    mapping: &serde_json::Value,
) -> Result<MappingAdditionPlan, crate::common::error::DocumentError> {
    validate_mapping_request(MappingValidationRequest {
        value: mapping,
        subject: MappingValidationSubject::Mutation,
    })?;
    let facts = mapping_document_facts(snapshot)?;
    if facts.mapping_count >= MAX_MAPPINGS {
        return Err(crate::common::error::DocumentError::CapacityExceeded(
            "maximum mappings reached".into(),
        ));
    }

    Ok(MappingAdditionPlan {
        target_field: mapping
            .get(TARGET_FIELD)
            .and_then(|value| value.as_str())
            .map(ToOwned::to_owned),
        canonical_mapping: canonicalize_json_value(mapping),
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub fn plan_remove_mapping(
    snapshot: &serde_json::Value,
    index: u32,
) -> Result<MappingRemovalPlan, crate::common::error::DocumentError> {
    let facts = mapping_document_facts(snapshot)?;
    if index >= facts.mapping_count {
        return Err(crate::common::error::DocumentError::IndexOutOfBounds {
            index,
            item_count: facts.mapping_count,
        });
    }
    let stored_index = usize::try_from(index).map_err(|_| {
        crate::common::error::DocumentError::HydrateError(format!("mapping index exceeds usize: {index}"))
    })?;

    Ok(MappingRemovalPlan {
        stored_index,
        mapping_count: facts.mapping_count,
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub fn validate_stored_mapping_value(index: u32, mapping: &serde_json::Value) -> Result<(), crate::common::error::DocumentError> {
    let Some(map) = mapping.as_object() else {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "mapping at index {index} must be a JSON object"
        )));
    };
    let Some(target_field) = map.get(TARGET_FIELD).and_then(|value| value.as_str()) else {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "mapping at index {index} target_field must be a string"
        )));
    };
    if target_field.is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "mapping at index {index} target_field must not be empty"
        )));
    }
    Ok(())
}

pub(crate) fn canonicalize_json_value(value: &serde_json::Value) -> serde_json::Value {
    let mut canonical = value.clone();
    canonical.sort_all_objects();
    canonical
}

fn validate_optional_non_empty(subject: &str, value: Option<&str>) -> Result<(), crate::common::error::DocumentError> {
    if value.is_some_and(str::is_empty) {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "{subject} must not be empty"
        )));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "stable mapping validation domain requires distinct hydration and mutation subjects"))]
fn mapping_subject(subject: MappingValidationSubject) -> String {
    match subject {
        MappingValidationSubject::HydrationIndex(index) => format!("mapping {index}"),
        MappingValidationSubject::Mutation => "mapping".to_string(),
    }
}
