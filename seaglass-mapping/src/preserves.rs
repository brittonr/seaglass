use crate::MappingParser;
use seaglass_mapping_core::MappingParseError;
use seaglass_preserves::{
    decode_json_preserves, encode_json_preserves, CanonicalPreservesArtifact, PreservesLimits,
    PreservesProfile, PreservesSyntax,
};
#[cfg(test)]
use seaglass_preserves::encode_preserves;
use seaglass_transformations::registry::TransformationRegistryProvider;
use seaglass_types::mapping_schema::MappingDocument;
use thiserror::Error;

pub const MAPPING_DOCUMENT_PRESERVES_VERSION: &str = "seaglass.mapping-document-preserves.v1";
pub const MAPPING_DOCUMENT_PRESERVES_KIND: &str = "mapping-document";
pub const MAPPING_DOCUMENT_PRESERVES_SCHEMA: &str =
    include_str!("../../schemas/preserves/mapping-document.prs");

const REQUIRED_SCHEMA_TOKENS: &[&str] = &[
    "MappingDocument",
    "MappingMetadata",
    "DataEndpoint",
    "DataFormat",
    "FieldMapping",
    "FieldReference",
    "MappingParameterValue",
    "ValidationConfig",
    "MappingCheckType",
    "ErrorHandling",
];

#[derive(Debug, Error)]
pub enum MappingPreservesError {
    #[error("mapping Preserves codec failed: {0}")]
    Preserves(String),
    #[error("mapping projection failed: {0}")]
    Projection(String),
    #[error("mapping domain validation failed: {0}")]
    Domain(#[from] MappingParseError),
    #[error("mapping schema is missing Rust-owned token {0:?}")]
    StaleSchema(String),
}

/// Validate and encode a mapping document without ambient registry or clock access.
pub fn encode_mapping_document_preserves<C: TransformationRegistryProvider + ?Sized>(
    document: &MappingDocument,
    catalog: &C,
    limits: PreservesLimits,
) -> Result<CanonicalPreservesArtifact, MappingPreservesError> {
    MappingParser::validate_document_with_catalog(document, catalog)?;
    let projection = serde_json::to_value(document)
        .map_err(|error| MappingPreservesError::Projection(error.to_string()))?;
    encode_json_preserves(&projection, mapping_document_profile(), limits)
        .map_err(|error| MappingPreservesError::Preserves(error.to_string()))
}

/// Decode a mapping document and run existing mapping/catalog validation before admission.
pub fn decode_mapping_document_preserves<C: TransformationRegistryProvider + ?Sized>(
    input: &[u8],
    syntax: PreservesSyntax,
    catalog: &C,
    limits: PreservesLimits,
) -> Result<MappingDocument, MappingPreservesError> {
    let projection: serde_json::Value =
        decode_json_preserves(input, syntax, mapping_document_profile(), limits)
            .map_err(|error| MappingPreservesError::Preserves(error.to_string()))?;
    let document = serde_json::from_value(projection)
        .map_err(|error| MappingPreservesError::Projection(error.to_string()))?;
    MappingParser::validate_document_with_catalog(&document, catalog)?;
    Ok(document)
}

pub fn validate_mapping_document_schema(schema: &str) -> Result<(), MappingPreservesError> {
    for token in REQUIRED_SCHEMA_TOKENS {
        if !schema.contains(token) {
            return Err(MappingPreservesError::StaleSchema((*token).to_string()));
        }
    }
    Ok(())
}

const fn mapping_document_profile() -> PreservesProfile<'static> {
    PreservesProfile {
        schema_version: MAPPING_DOCUMENT_PRESERVES_VERSION,
        kind: MAPPING_DOCUMENT_PRESERVES_KIND,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_registry_model::{
        ParameterDef, ParameterType, RegistryError, RegistryOutputMode, TransformationCategory,
        TransformationMetadata, UiHint,
    };
    use seaglass_transformations::registry::{ArcTransformation, TransformationRegistryProvider};
    use seaglass_types::mapping_schema::{
        DataEndpoint, DataFormat, FieldMapping, FieldReference, MappingJsonMap, MappingMetadata,
    };

    const KNOWN_TRANSFORM: &str = "UpperCase";
    const PARAMETERIZED_TRANSFORM: &str = "Replace";
    const REQUIRED_PARAM: &str = "replacement";
    const OVERSIZED_INPUT_BYTES: usize = 64;
    const SMALL_INPUT_LIMIT: usize = 8;

    #[derive(Debug, Clone, Copy)]
    struct StaticCatalog;

    impl TransformationRegistryProvider for StaticCatalog {
        fn get_transformation(
            &self,
            _name: &str,
        ) -> Result<Option<ArcTransformation>, RegistryError> {
            Ok(None)
        }

        fn list_transformations(&self) -> Result<Vec<TransformationMetadata>, RegistryError> {
            Ok(vec![
                metadata(KNOWN_TRANSFORM, Vec::new()),
                metadata(
                    PARAMETERIZED_TRANSFORM,
                    vec![ParameterDef {
                        name: REQUIRED_PARAM.to_string(),
                        param_type: ParameterType::String,
                        required: true,
                        default_value: None,
                        description: "replacement text".to_string(),
                        validation: None,
                        ui_hint: UiHint::TextField,
                    }],
                ),
            ])
        }

        fn list_transformations_by_category(
            &self,
            category: &TransformationCategory,
        ) -> Result<Vec<TransformationMetadata>, RegistryError> {
            Ok(self
                .list_transformations()?
                .into_iter()
                .filter(|metadata| metadata.category == *category)
                .collect())
        }
    }

    fn metadata(name: &str, parameters: Vec<ParameterDef>) -> TransformationMetadata {
        TransformationMetadata {
            name: name.to_string(),
            category: TransformationCategory::String,
            description: "fixture transform".to_string(),
            parameters,
            output_modes: vec![RegistryOutputMode::Replace],
            examples: Vec::new(),
            validation_rules: Vec::new(),
            performance_hints: Default::default(),
            memory_hints: Default::default(),
        }
    }

    fn document() -> MappingDocument {
        MappingDocument {
            metadata: MappingMetadata {
                name: "portable mapping".to_string(),
                version: "1.0".to_string(),
                description: Some("fixed fixture".to_string()),
                author: Some("fixture".to_string()),
                created_at: Some("2026-07-19T12:30:00Z".to_string()),
            },
            source: DataEndpoint {
                format: DataFormat::Csv,
                schema: None,
                options: None,
            },
            target: DataEndpoint {
                format: DataFormat::Json,
                schema: None,
                options: None,
            },
            mappings: vec![FieldMapping {
                source_field: FieldReference::Single("name".to_string()),
                target_field: "name_upper".to_string(),
                transformation_type: KNOWN_TRANSFORM.to_string(),
                params: None,
                where_clause: None,
                output_mode: Some("new_column".to_string()),
            }],
            validation: None,
        }
    }

    #[test]
    fn mapping_roundtrips_as_text_packed_and_existing_json() {
        let expected = document();
        let artifact = encode_mapping_document_preserves(
            &expected,
            &StaticCatalog,
            PreservesLimits::default(),
        )
        .expect("valid mapping should encode");
        let text = decode_mapping_document_preserves(
            artifact.text_projection.as_bytes(),
            PreservesSyntax::Text,
            &StaticCatalog,
            PreservesLimits::default(),
        )
        .expect("text mapping should decode");
        let packed = decode_mapping_document_preserves(
            &artifact.packed_bytes,
            PreservesSyntax::Packed,
            &StaticCatalog,
            PreservesLimits::default(),
        )
        .expect("packed mapping should decode");
        let json = serde_json::to_vec(&expected).expect("existing JSON should serialize");
        let from_json: MappingDocument =
            serde_json::from_slice(&json).expect("existing JSON should deserialize");

        assert_eq!(
            serde_json::to_value(text).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
        assert_eq!(
            serde_json::to_value(packed).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
        assert_eq!(
            serde_json::to_value(from_json).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
    }

    #[test]
    fn unknown_transform_empty_mapping_and_bad_parameter_type_fail_closed() {
        let mut unknown = document();
        unknown.mappings[0].transformation_type = "AmbientTransform".to_string();
        let mut empty = document();
        empty.mappings.clear();
        let mut bad_parameter = document();
        bad_parameter.mappings[0].transformation_type = PARAMETERIZED_TRANSFORM.to_string();
        bad_parameter.mappings[0].params = Some(MappingJsonMap::from([(
            REQUIRED_PARAM.to_string(),
            serde_json::json!(false),
        )]));

        assert!(encode_mapping_document_preserves(
            &unknown,
            &StaticCatalog,
            PreservesLimits::default()
        )
        .is_err());
        assert!(encode_mapping_document_preserves(
            &empty,
            &StaticCatalog,
            PreservesLimits::default()
        )
        .is_err());
        assert!(encode_mapping_document_preserves(
            &bad_parameter,
            &StaticCatalog,
            PreservesLimits::default()
        )
        .is_err());
    }

    #[test]
    fn malformed_missing_wrong_enum_stale_and_oversized_payloads_fail_closed() {
        let malformed = decode_mapping_document_preserves(
            b"<not-a-mapping>",
            PreservesSyntax::Text,
            &StaticCatalog,
            PreservesLimits::default(),
        );
        let mut missing = serde_json::to_value(document()).unwrap();
        missing.as_object_mut().unwrap().remove("source");
        let missing = encode_preserves(
            &missing,
            mapping_document_profile(),
            PreservesLimits::default(),
        )
        .unwrap();
        let missing = decode_mapping_document_preserves(
            &missing.packed_bytes,
            PreservesSyntax::Packed,
            &StaticCatalog,
            PreservesLimits::default(),
        );
        let mut wrong_enum = serde_json::to_value(document()).unwrap();
        wrong_enum["source"]["format"] = serde_json::json!("ambient");
        let wrong_enum = encode_preserves(
            &wrong_enum,
            mapping_document_profile(),
            PreservesLimits::default(),
        )
        .unwrap();
        let wrong_enum = decode_mapping_document_preserves(
            &wrong_enum.packed_bytes,
            PreservesSyntax::Packed,
            &StaticCatalog,
            PreservesLimits::default(),
        );
        let stale_projection = serde_json::to_value(document()).unwrap();
        let stale = encode_preserves(
            &stale_projection,
            PreservesProfile {
                schema_version: "seaglass.mapping-document-preserves.v99",
                kind: MAPPING_DOCUMENT_PRESERVES_KIND,
            },
            PreservesLimits::default(),
        )
        .unwrap();
        let stale = decode_mapping_document_preserves(
            &stale.packed_bytes,
            PreservesSyntax::Packed,
            &StaticCatalog,
            PreservesLimits::default(),
        );
        let oversized = vec![b'x'; OVERSIZED_INPUT_BYTES];
        let oversized = decode_mapping_document_preserves(
            &oversized,
            PreservesSyntax::Packed,
            &StaticCatalog,
            PreservesLimits {
                max_input_bytes: SMALL_INPUT_LIMIT,
                ..PreservesLimits::default()
            },
        );

        assert!(malformed.is_err());
        assert!(missing.is_err());
        assert!(wrong_enum.is_err());
        assert!(stale.is_err());
        assert!(oversized.is_err());
    }

    #[test]
    fn schema_conformance_check_has_positive_and_negative_fixtures() {
        validate_mapping_document_schema(MAPPING_DOCUMENT_PRESERVES_SCHEMA)
            .expect("checked-in schema should cover selected mapping types");
        let stale = MAPPING_DOCUMENT_PRESERVES_SCHEMA.replace("FieldMapping", "StaleMapping");

        assert!(validate_mapping_document_schema(&stale).is_err());
    }
}
