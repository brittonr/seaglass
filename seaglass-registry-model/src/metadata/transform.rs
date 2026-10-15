/// Metadata describing a transformation.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct TransformationMetadata {
    pub name: String,
    pub category: TransformationCategory,
    pub description: String,
    pub parameters: Vec<ParameterDef>,
    pub output_modes: Vec<RegistryOutputMode>,
    pub examples: Vec<Example>,
    pub validation_rules: Vec<ValidationRule>,
    pub performance_hints: PerformanceHints,
    pub memory_hints: MemoryHints,
}

impl TransformationMetadata {
    pub fn new(name: impl Into<String>, parameters: Vec<ParameterDef>) -> Self {
        Self {
            name: name.into(),
            parameters,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformationCatalogRequest {
    pub name: String,
}

pub fn prepare_transformation_catalog_request(
    name: impl Into<String>,
) -> Result<TransformationCatalogRequest, RegistryModelError> {
    let name = name.into();
    if name.trim().is_empty() {
        return Err(RegistryModelError::EmptyTransformationName);
    }
    Ok(TransformationCatalogRequest { name })
}

pub fn lookup_transformation_metadata(
    request: &TransformationCatalogRequest,
    metadata: &[TransformationMetadata],
) -> Result<TransformationMetadata, RegistryModelError> {
    validate_unique_transformation_names(metadata)?;
    metadata
        .iter()
        .find(|candidate| candidate.name == request.name)
        .cloned()
        .ok_or_else(|| RegistryModelError::UnknownTransformationName {
            name: request.name.clone(),
        })
}

/// Return metadata in deterministic name order without requiring registry storage.
pub fn sorted_transformation_metadata(
    metadata: &[TransformationMetadata],
) -> Vec<TransformationMetadata> {
    let mut sorted = metadata.to_vec();
    sorted.sort_by(|left, right| left.name.cmp(&right.name));
    sorted
}

/// Return metadata matching a category in deterministic name order.
pub fn sorted_transformation_metadata_by_category(
    metadata: &[TransformationMetadata],
    category: &TransformationCategory,
) -> Vec<TransformationMetadata> {
    let mut matching: Vec<TransformationMetadata> = metadata
        .iter()
        .filter(|entry| &entry.category == category)
        .cloned()
        .collect();
    matching.sort_by(|left, right| left.name.cmp(&right.name));
    matching
}

/// Validate and return metadata in deterministic name order.
pub fn validated_transformation_metadata_inventory(
    metadata: &[TransformationMetadata],
) -> Result<Vec<TransformationMetadata>, RegistryModelError> {
    validate_unique_transformation_names(metadata)?;
    Ok(sorted_transformation_metadata(metadata))
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    const VALID_TRANSFORMATION: &str = "UpperCase";
    const OTHER_TRANSFORMATION: &str = "LowerCase";
    const UNKNOWN_TRANSFORMATION: &str = "Missing";

    fn metadata(name: &str) -> TransformationMetadata {
        TransformationMetadata::new(name, Vec::new())
    }

    #[test]
    fn catalog_lookup_returns_matching_metadata() {
        let request = prepare_transformation_catalog_request(VALID_TRANSFORMATION)
            .expect("catalog request is valid");
        let catalog = vec![
            metadata(OTHER_TRANSFORMATION),
            metadata(VALID_TRANSFORMATION),
        ];

        let selected = lookup_transformation_metadata(&request, &catalog)
            .expect("matching metadata should be selected");

        assert_eq!(selected.name, VALID_TRANSFORMATION);
    }

    #[test]
    fn catalog_inventory_sorts_valid_metadata() {
        let catalog = vec![
            metadata(VALID_TRANSFORMATION),
            metadata(OTHER_TRANSFORMATION),
        ];

        let sorted = validated_transformation_metadata_inventory(&catalog)
            .expect("metadata names are unique");

        let names: Vec<_> = sorted.into_iter().map(|metadata| metadata.name).collect();
        assert_eq!(names, vec![OTHER_TRANSFORMATION, VALID_TRANSFORMATION]);
    }

    #[test]
    fn catalog_lookup_rejects_empty_name() {
        let error = prepare_transformation_catalog_request("  ")
            .expect_err("empty transformation name should be rejected");

        assert_eq!(error, RegistryModelError::EmptyTransformationName);
    }

    #[test]
    fn catalog_lookup_rejects_unknown_name() {
        let request = prepare_transformation_catalog_request(UNKNOWN_TRANSFORMATION)
            .expect("catalog request is valid");

        let error = lookup_transformation_metadata(&request, &[metadata(VALID_TRANSFORMATION)])
            .expect_err("unknown transformation should be rejected");

        assert_eq!(
            error,
            RegistryModelError::UnknownTransformationName {
                name: UNKNOWN_TRANSFORMATION.to_string()
            }
        );
    }

    #[test]
    fn catalog_lookup_rejects_duplicate_metadata() {
        let request = prepare_transformation_catalog_request(VALID_TRANSFORMATION)
            .expect("catalog request is valid");

        let error = lookup_transformation_metadata(
            &request,
            &[
                metadata(VALID_TRANSFORMATION),
                metadata(VALID_TRANSFORMATION),
            ],
        )
        .expect_err("duplicate metadata names should be rejected");

        assert_eq!(
            error,
            RegistryModelError::DuplicateTransformationName {
                name: VALID_TRANSFORMATION.to_string()
            }
        );
    }
}

/// Categories for organizing transformations.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Default)]
pub enum TransformationCategory {
    #[default]
    String,
    Numeric,
    DateTime,
    Data,
    Conditional,
    Regex,
    DataType,
    Custom(std::string::String),
}

/// Parameter definition.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct ParameterDef {
    pub name: std::string::String,
    pub param_type: ParameterType,
    pub required: bool,
    pub default_value: Option<std::string::String>,
    pub description: std::string::String,
    pub validation: Option<ParameterValidation>,
    pub ui_hint: UiHint,
}

impl ParameterDef {
    pub fn new(name: impl Into<std::string::String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    pub fn required(name: impl Into<std::string::String>, param_type: ParameterType) -> Self {
        Self {
            name: name.into(),
            param_type,
            required: true,
            ..Self::default()
        }
    }
}

impl Default for ParameterDef {
    fn default() -> Self {
        Self {
            name: std::string::String::new(),
            param_type: ParameterType::String,
            required: false,
            default_value: None,
            description: std::string::String::new(),
            validation: None,
            ui_hint: UiHint::TextField,
        }
    }
}
