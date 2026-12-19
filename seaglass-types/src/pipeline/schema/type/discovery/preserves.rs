use super::{SchemaTypeDiscoveryCatalog, SchemaTypeDiscoveryError};
use seaglass_preserves::{
    decode_json_preserves, encode_json_preserves, CanonicalPreservesArtifact, PreservesError,
    PreservesLimits, PreservesProfile, PreservesSyntax,
};
#[cfg(test)]
use seaglass_preserves::encode_preserves;

/// Versioned Preserves Schema identity for schema/type discovery catalogs.
pub const SCHEMA_TYPE_DISCOVERY_PRESERVES_VERSION: &str =
    "seaglass.schema-type-discovery-preserves.v1";
/// Preserves envelope kind for schema/type discovery catalogs.
pub const SCHEMA_TYPE_DISCOVERY_PRESERVES_KIND: &str = "schema-type-discovery-catalog";
/// Checked-in Preserves Schema source for discovery catalog DTOs.
pub const SCHEMA_TYPE_DISCOVERY_PRESERVES_SCHEMA: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../schemas/preserves/schema-discovery-catalog.prs"
));

const REQUIRED_SCHEMA_TOKENS: &[&str] = &[
    "SchemaTypeDiscoveryCatalog",
    "TransformationDiscoveryRecord",
    "ProducedTableDiscoveryRecord",
    "ValidationRuleDiscoveryRecord",
    "TranscriptExampleDiscoveryRecord",
    "DiscoveryTableSchema",
    "DiscoveryColumn",
    "DiscoverySchemaCompatibility",
    "ProvenanceStatus",
];

/// Preserves codec, projection, domain-policy, or checked-schema failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaTypeDiscoveryPreservesError {
    Codec(PreservesError),
    Projection(String),
    Catalog(SchemaTypeDiscoveryError),
    StaleSchema { missing_token: String },
}

impl std::fmt::Display for SchemaTypeDiscoveryPreservesError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Codec(error) => write!(
                formatter,
                "schema/type discovery Preserves codec failed: {error}"
            ),
            Self::Projection(message) => write!(
                formatter,
                "schema/type discovery Preserves projection failed: {message}"
            ),
            Self::Catalog(error) => write!(
                formatter,
                "schema/type discovery catalog validation failed: {error}"
            ),
            Self::StaleSchema { missing_token } => write!(
                formatter,
                "schema/type discovery Preserves schema is missing Rust-owned token {missing_token:?}"
            ),
        }
    }
}

impl std::error::Error for SchemaTypeDiscoveryPreservesError {}

impl From<PreservesError> for SchemaTypeDiscoveryPreservesError {
    fn from(error: PreservesError) -> Self {
        Self::Codec(error)
    }
}

/// Validate and encode one in-memory discovery catalog as text and packed Preserves.
pub fn encode_schema_type_discovery_catalog_preserves(
    catalog: &SchemaTypeDiscoveryCatalog,
    limits: PreservesLimits,
) -> Result<CanonicalPreservesArtifact, SchemaTypeDiscoveryPreservesError> {
    catalog
        .validate()
        .map_err(SchemaTypeDiscoveryPreservesError::Catalog)?;
    let projection = serde_json::to_value(catalog)
        .map_err(|error| SchemaTypeDiscoveryPreservesError::Projection(error.to_string()))?;
    encode_json_preserves(&projection, schema_type_discovery_profile(), limits)
        .map_err(SchemaTypeDiscoveryPreservesError::Codec)
}

/// Decode Preserves catalog metadata and apply existing Rust catalog validation.
pub fn decode_schema_type_discovery_catalog_preserves(
    input: &[u8],
    syntax: PreservesSyntax,
    limits: PreservesLimits,
) -> Result<SchemaTypeDiscoveryCatalog, SchemaTypeDiscoveryPreservesError> {
    let projection =
        decode_json_preserves(input, syntax, schema_type_discovery_profile(), limits)?;
    let catalog: SchemaTypeDiscoveryCatalog = serde_json::from_value(projection)
        .map_err(|error| SchemaTypeDiscoveryPreservesError::Projection(error.to_string()))?;
    catalog
        .validate()
        .map_err(SchemaTypeDiscoveryPreservesError::Catalog)?;
    Ok(catalog)
}

/// Prove deterministically that the checked-in schema names every selected DTO family.
pub fn validate_schema_type_discovery_preserves_schema(
    schema: &str,
) -> Result<(), SchemaTypeDiscoveryPreservesError> {
    for token in REQUIRED_SCHEMA_TOKENS {
        if !schema.contains(token) {
            return Err(SchemaTypeDiscoveryPreservesError::StaleSchema {
                missing_token: (*token).to_string(),
            });
        }
    }
    Ok(())
}

const fn schema_type_discovery_profile() -> PreservesProfile<'static> {
    PreservesProfile {
        schema_version: SCHEMA_TYPE_DISCOVERY_PRESERVES_VERSION,
        kind: SCHEMA_TYPE_DISCOVERY_PRESERVES_KIND,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::{
        DiscoveryColumn, DiscoverySchemaCompatibility, DiscoveryTableSchema,
        ProducedTableDiscoveryRecord, TranscriptExampleDiscoveryRecord,
        TransformationDiscoveryRecord, ValidationRuleDiscoveryRecord,
        SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION,
    };

    const OVERSIZED_INPUT_BYTES: usize = 64;
    const SMALL_INPUT_LIMIT: usize = 8;
    const FUTURE_CATALOG_VERSION: u32 = 99;

    fn column(name: &str, data_type: &str) -> DiscoveryColumn {
        DiscoveryColumn {
            name: name.to_string(),
            data_type: data_type.to_string(),
            nullable: false,
        }
    }

    fn table(column_name: &str) -> DiscoveryTableSchema {
        DiscoveryTableSchema {
            schema_fingerprint: Some("blake3:schema".to_string()),
            columns: vec![column(column_name, "utf8")],
        }
    }

    fn catalog() -> SchemaTypeDiscoveryCatalog {
        SchemaTypeDiscoveryCatalog {
            schema_version: SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION,
            transformations: vec![TransformationDiscoveryRecord {
                transformation_id: "normalize-email".to_string(),
                display_name: "Normalize email".to_string(),
                input: DiscoverySchemaCompatibility::RequiresColumns(table("email")),
                output_schema: Some(table("email_normalized")),
                transformation_fingerprint: Some("blake3:transform".to_string()),
            }],
            produced_tables: vec![ProducedTableDiscoveryRecord {
                artifact_id: "artifact.customers-normalized".to_string(),
                pipeline_fingerprint: "blake3:pipeline".to_string(),
                node_fingerprint: Some("blake3:node".to_string()),
                output_schema: table("email_normalized"),
                validation_report_type: Some("quality-report".to_string()),
                provenance_status: "fresh".to_string(),
            }],
            validation_rules: vec![ValidationRuleDiscoveryRecord {
                validation_rule_id: "validation.required-email".to_string(),
                target_type: "table".to_string(),
                required_schema: Some(table("email")),
                validation_fingerprint: Some("blake3:validation".to_string()),
            }],
            transcript_examples: vec![TranscriptExampleDiscoveryRecord {
                transcript_id: "transcript.customer-cleanup".to_string(),
                pipeline_artifact_fingerprint: "blake3:pipeline".to_string(),
                input_schema: Some(table("email")),
                output_schema: Some(table("email_normalized")),
            }],
        }
    }

    fn encode_shape_unchecked(value: &serde_json::Value) -> CanonicalPreservesArtifact {
        encode_preserves(
            value,
            schema_type_discovery_profile(),
            PreservesLimits::default(),
        )
        .expect("shape fixture should encode")
    }

    #[test]
    fn catalog_roundtrips_as_text_packed_and_existing_json() {
        let expected = catalog();
        let artifact =
            encode_schema_type_discovery_catalog_preserves(&expected, PreservesLimits::default())
                .expect("valid catalog should encode");
        let text = decode_schema_type_discovery_catalog_preserves(
            artifact.text_projection.as_bytes(),
            PreservesSyntax::Text,
            PreservesLimits::default(),
        )
        .expect("text catalog should decode");
        let packed = decode_schema_type_discovery_catalog_preserves(
            &artifact.packed_bytes,
            PreservesSyntax::Packed,
            PreservesLimits::default(),
        )
        .expect("packed catalog should decode");
        let json = serde_json::to_vec(&expected).expect("JSON compatibility should serialize");
        let from_json: SchemaTypeDiscoveryCatalog =
            serde_json::from_slice(&json).expect("JSON compatibility should deserialize");

        assert_eq!(text, expected);
        assert_eq!(packed, expected);
        assert_eq!(from_json, expected);
    }

    #[test]
    fn malformed_oversized_stale_and_unknown_fields_fail_closed() {
        let malformed = decode_schema_type_discovery_catalog_preserves(
            b"<not-a-discovery-catalog>",
            PreservesSyntax::Text,
            PreservesLimits::default(),
        );
        let oversized = vec![b'x'; OVERSIZED_INPUT_BYTES];
        let oversized = decode_schema_type_discovery_catalog_preserves(
            &oversized,
            PreservesSyntax::Packed,
            PreservesLimits {
                max_input_bytes: SMALL_INPUT_LIMIT,
                ..PreservesLimits::default()
            },
        );
        let projection = serde_json::to_value(catalog()).expect("catalog should project");
        let stale = encode_preserves(
            &projection,
            PreservesProfile {
                schema_version: "seaglass.schema-type-discovery-preserves.v99",
                kind: SCHEMA_TYPE_DISCOVERY_PRESERVES_KIND,
            },
            PreservesLimits::default(),
        )
        .expect("stale profile fixture should encode");
        let stale = decode_schema_type_discovery_catalog_preserves(
            &stale.packed_bytes,
            PreservesSyntax::Packed,
            PreservesLimits::default(),
        );
        let mut unknown = projection;
        unknown["ambient_loader"] = serde_json::json!(true);
        let unknown = encode_shape_unchecked(&unknown);
        let unknown = decode_schema_type_discovery_catalog_preserves(
            &unknown.packed_bytes,
            PreservesSyntax::Packed,
            PreservesLimits::default(),
        );

        assert!(malformed.is_err());
        assert!(oversized.is_err());
        assert!(stale.is_err());
        assert!(unknown.is_err());
    }

    #[test]
    fn existing_catalog_policy_rejects_every_required_negative_family() {
        let mut duplicate = catalog();
        duplicate
            .transformations
            .push(duplicate.transformations[0].clone());
        let duplicate =
            encode_schema_type_discovery_catalog_preserves(&duplicate, PreservesLimits::default());

        let mut future = catalog();
        future.schema_version = FUTURE_CATALOG_VERSION;
        let future =
            encode_schema_type_discovery_catalog_preserves(&future, PreservesLimits::default());

        let mut empty = catalog();
        empty.produced_tables[0].output_schema.columns.clear();
        let empty =
            encode_schema_type_discovery_catalog_preserves(&empty, PreservesLimits::default());

        let mut invalid_type = catalog();
        invalid_type.produced_tables[0].output_schema.columns[0].data_type =
            "Ambient Type".to_string();
        let invalid_type = encode_schema_type_discovery_catalog_preserves(
            &invalid_type,
            PreservesLimits::default(),
        );

        assert!(duplicate.is_err());
        assert!(future.is_err());
        assert!(empty.is_err());
        assert!(invalid_type.is_err());
    }

    #[test]
    fn checked_in_schema_has_positive_and_negative_conformance_fixtures() {
        validate_schema_type_discovery_preserves_schema(SCHEMA_TYPE_DISCOVERY_PRESERVES_SCHEMA)
            .expect("checked-in schema should cover selected discovery DTOs");
        let stale = SCHEMA_TYPE_DISCOVERY_PRESERVES_SCHEMA
            .replace("TranscriptExampleDiscoveryRecord", "StaleTranscriptRecord");
        let error = validate_schema_type_discovery_preserves_schema(&stale)
            .expect_err("schema drift fixture must fail closed");

        assert_eq!(
            error,
            SchemaTypeDiscoveryPreservesError::StaleSchema {
                missing_token: "TranscriptExampleDiscoveryRecord".to_string(),
            }
        );
    }
}
