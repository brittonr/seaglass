use seaglass_preserves::{
    decode_json_preserves, encode_json_preserves, CanonicalPreservesArtifact, PreservesError,
    PreservesLimits, PreservesProfile, PreservesSyntax,
};
#[cfg(test)]
use seaglass_preserves::encode_preserves;

/// Versioned Preserves Schema identity for the selected plugin-manifest slice.
pub const PLUGIN_ABI_PRESERVES_SCHEMA_VERSION: &str = "seaglass.plugin-abi-preserves.v1";
/// Preserves envelope kind for plugin manifests.
pub const PLUGIN_ABI_PRESERVES_KIND: &str = "plugin-manifest";
/// Checked-in Preserves Schema source for the selected ABI slice.
pub const PLUGIN_ABI_PRESERVES_SCHEMA: &str =
    include_str!("../../../schemas/preserves/plugin-abi.prs");

const REQUIRED_SCHEMA_TOKENS: &[&str] = &[
    "PluginManifest",
    "ProviderMetadata",
    "ProviderAdapterKind",
    "ProviderCapability",
    "OperationMetadata",
    "EndpointMetadata",
    "EndpointMode",
    "ParameterSchema",
    "ParameterField",
    "ParameterValueType",
    "TableSchemaRef",
    "AbiDataType",
    "PluginSinkDeclaration",
    "PluginSinkWriteMode",
    "seaglass.plugin-abi.v1",
];

/// Plugin-manifest Preserves parsing or Rust-policy failure.
#[derive(Debug, Clone, PartialEq)]
pub enum PluginAbiPreservesError {
    Codec(PreservesError),
    Policy(AbiError),
    StaleSchema { missing_token: String },
}

impl std::fmt::Display for PluginAbiPreservesError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Codec(error) => write!(formatter, "plugin ABI Preserves codec failed: {error}"),
            Self::Policy(error) => write!(
                formatter,
                "plugin ABI Rust policy rejected value ({:?}): {}",
                error.code, error.message
            ),
            Self::StaleSchema { missing_token } => write!(
                formatter,
                "plugin ABI Preserves schema is missing Rust-owned token {missing_token:?}"
            ),
        }
    }
}

impl std::error::Error for PluginAbiPreservesError {}

impl From<PreservesError> for PluginAbiPreservesError {
    fn from(error: PreservesError) -> Self {
        Self::Codec(error)
    }
}

/// Encode a Rust-policy-valid plugin manifest as text and canonical packed Preserves.
pub fn encode_plugin_manifest_preserves(
    manifest: &PluginManifest,
    abi_limits: AbiLimits,
    preserves_limits: PreservesLimits,
) -> Result<CanonicalPreservesArtifact, PluginAbiPreservesError> {
    validate_plugin_manifest(manifest, abi_limits).map_err(PluginAbiPreservesError::Policy)?;
    let projection = serde_json::to_value(manifest).map_err(|error| {
        PluginAbiPreservesError::Codec(PreservesError::TypedEncode(error.to_string()))
    })?;
    encode_json_preserves(
        &projection,
        plugin_abi_preserves_profile(),
        preserves_limits,
    )
    .map_err(PluginAbiPreservesError::Codec)
}

/// Decode a plugin manifest and apply existing Rust ABI policy before admission.
pub fn decode_plugin_manifest_preserves(
    input: &[u8],
    syntax: PreservesSyntax,
    abi_limits: AbiLimits,
    preserves_limits: PreservesLimits,
) -> Result<PluginManifest, PluginAbiPreservesError> {
    let projection: serde_json::Value = decode_json_preserves(
        input,
        syntax,
        plugin_abi_preserves_profile(),
        preserves_limits,
    )?;
    let manifest = serde_json::from_value(projection).map_err(|error| {
        PluginAbiPreservesError::Codec(PreservesError::TypedDecode(error.to_string()))
    })?;
    validate_plugin_manifest(&manifest, abi_limits).map_err(PluginAbiPreservesError::Policy)?;
    Ok(manifest)
}

/// Deterministically prove that the checked-in schema names every selected Rust ABI family.
pub fn validate_plugin_abi_preserves_schema(schema: &str) -> Result<(), PluginAbiPreservesError> {
    for token in REQUIRED_SCHEMA_TOKENS {
        if !schema.contains(token) {
            return Err(PluginAbiPreservesError::StaleSchema {
                missing_token: (*token).to_string(),
            });
        }
    }
    Ok(())
}

const fn plugin_abi_preserves_profile() -> PreservesProfile<'static> {
    PreservesProfile {
        schema_version: PLUGIN_ABI_PRESERVES_SCHEMA_VERSION,
        kind: PLUGIN_ABI_PRESERVES_KIND,
    }
}

#[cfg(test)]
mod preserves_abi_tests {
    use super::*;

    const TEST_MAX_NAME_BYTES: u32 = 64;
    const TEST_MAX_PARAMETERS: u32 = 8;
    const TEST_MAX_PLAN_DEPTH: u32 = 4;
    const TEST_MAX_PLAN_STEPS: u32 = 8;
    const TEST_MAX_PAYLOAD_BYTES: u64 = 1_024;
    const TEST_MAX_ROWS: u64 = 100;
    const TEST_MAX_ENDPOINT_BYTES: u32 = 64;
    const OVERSIZED_NAME_BYTES: usize = 65;
    const FUTURE_ABI_VERSION: &str = "seaglass.plugin-abi.v99";

    fn limits() -> AbiLimits {
        AbiLimits {
            max_name_bytes: TEST_MAX_NAME_BYTES,
            max_parameters: TEST_MAX_PARAMETERS,
            max_plan_depth: TEST_MAX_PLAN_DEPTH,
            max_plan_steps: TEST_MAX_PLAN_STEPS,
            max_payload_bytes: TEST_MAX_PAYLOAD_BYTES,
            max_rows: TEST_MAX_ROWS,
            max_endpoint_bytes: TEST_MAX_ENDPOINT_BYTES,
        }
    }

    fn manifest() -> PluginManifest {
        PluginManifest::new(ProviderMetadata {
            name: "fixture-provider".to_string(),
            version: "1.0.0".to_string(),
            display_name: "Fixture provider".to_string(),
            description: "A bounded fixture provider".to_string(),
            adapter: ProviderAdapterKind::StaticNative,
            capabilities: vec![ProviderCapability::PureTransformPlan],
        })
    }

    fn encode_manifest_shape_unchecked(manifest: &PluginManifest) -> CanonicalPreservesArtifact {
        let projection =
            serde_json::to_value(manifest).expect("manifest fixture should project to a value");
        encode_preserves(
            &projection,
            plugin_abi_preserves_profile(),
            PreservesLimits::default(),
        )
        .expect("shape fixture should encode")
    }

    #[test]
    fn plugin_manifest_roundtrips_in_text_packed_and_json() {
        let expected = manifest();
        let encoded =
            encode_plugin_manifest_preserves(&expected, limits(), PreservesLimits::default())
                .expect("valid manifest should encode");
        let text = decode_plugin_manifest_preserves(
            encoded.text_projection.as_bytes(),
            PreservesSyntax::Text,
            limits(),
            PreservesLimits::default(),
        )
        .expect("text manifest should decode");
        let packed = decode_plugin_manifest_preserves(
            &encoded.packed_bytes,
            PreservesSyntax::Packed,
            limits(),
            PreservesLimits::default(),
        )
        .expect("packed manifest should decode");
        let json = serde_json::to_vec(&expected).expect("JSON compatibility should serialize");
        let from_json: PluginManifest =
            serde_json::from_slice(&json).expect("JSON compatibility should deserialize");

        assert_eq!(text, expected);
        assert_eq!(packed, expected);
        assert_eq!(from_json, expected);
    }

    #[test]
    fn schema_valid_but_policy_invalid_capabilities_are_rejected() {
        let mut invalid = manifest();
        invalid.operations.push(OperationMetadata {
            name: "network-plan".to_string(),
            display_name: "Network plan".to_string(),
            description: "Invalid authority escalation fixture".to_string(),
            parameter_schema: ParameterSchema {
                fields: Vec::new(),
                allow_extra: false,
            },
            input_schema: TableSchemaRef::Any,
            output_schema: TableSchemaRef::SameAsInput,
            capabilities: vec![ProviderCapability::Network],
            deterministic: true,
        });
        let encoded = encode_manifest_shape_unchecked(&invalid);

        let error = decode_plugin_manifest_preserves(
            &encoded.packed_bytes,
            PreservesSyntax::Packed,
            limits(),
            PreservesLimits::default(),
        )
        .expect_err("undeclared network authority must fail closed");

        assert!(
            matches!(
                error,
                PluginAbiPreservesError::Policy(AbiError {
                    code: AbiErrorCode::CapabilityDenied,
                    ..
                })
            ),
            "unexpected error: {error:?}"
        );
    }

    #[test]
    fn future_versions_and_oversized_names_are_rejected_by_rust_policy() {
        let mut future = manifest();
        future.abi_version = FUTURE_ABI_VERSION.to_string();
        let future_bytes = encode_manifest_shape_unchecked(&future);
        let future_error = decode_plugin_manifest_preserves(
            &future_bytes.packed_bytes,
            PreservesSyntax::Packed,
            limits(),
            PreservesLimits::default(),
        )
        .expect_err("unknown future ABI versions must fail closed");

        let mut oversized = manifest();
        oversized.provider.name = "n".repeat(OVERSIZED_NAME_BYTES);
        let oversized_bytes = encode_manifest_shape_unchecked(&oversized);
        let oversized_error = decode_plugin_manifest_preserves(
            &oversized_bytes.packed_bytes,
            PreservesSyntax::Packed,
            limits(),
            PreservesLimits::default(),
        )
        .expect_err("oversized provider names must fail closed");

        assert!(matches!(
            future_error,
            PluginAbiPreservesError::Policy(AbiError {
                code: AbiErrorCode::InvalidManifest,
                ..
            })
        ));
        assert!(matches!(
            oversized_error,
            PluginAbiPreservesError::Policy(AbiError {
                code: AbiErrorCode::LimitExceeded,
                ..
            })
        ));
    }

    #[test]
    fn malformed_missing_and_unknown_enum_inputs_are_rejected() {
        let malformed_error = decode_plugin_manifest_preserves(
            b"<not-a-plugin-manifest>",
            PreservesSyntax::Text,
            limits(),
            PreservesLimits::default(),
        )
        .expect_err("malformed payload must fail closed");

        let mut missing_value =
            serde_json::to_value(manifest()).expect("fixture should convert to JSON value");
        missing_value
            .as_object_mut()
            .expect("manifest should be a JSON object")
            .remove("provider");
        let missing = encode_preserves(
            &missing_value,
            plugin_abi_preserves_profile(),
            PreservesLimits::default(),
        )
        .expect("missing-field shape fixture should encode");
        let missing_error = decode_plugin_manifest_preserves(
            &missing.packed_bytes,
            PreservesSyntax::Packed,
            limits(),
            PreservesLimits::default(),
        )
        .expect_err("missing required fields must fail closed");

        let mut unknown_enum_value =
            serde_json::to_value(manifest()).expect("fixture should convert to JSON value");
        unknown_enum_value["provider"]["adapter"] =
            serde_json::Value::String("ambient_magic".to_string());
        let unknown_enum = encode_preserves(
            &unknown_enum_value,
            plugin_abi_preserves_profile(),
            PreservesLimits::default(),
        )
        .expect("unknown-enum shape fixture should encode");
        let unknown_enum_error = decode_plugin_manifest_preserves(
            &unknown_enum.packed_bytes,
            PreservesSyntax::Packed,
            limits(),
            PreservesLimits::default(),
        )
        .expect_err("unknown enum tags must fail closed");

        let mut wrong_type_value =
            serde_json::to_value(manifest()).expect("fixture should convert to JSON value");
        wrong_type_value["provider"]["capabilities"] =
            serde_json::Value::String("not-a-list".to_string());
        let wrong_type = encode_preserves(
            &wrong_type_value,
            plugin_abi_preserves_profile(),
            PreservesLimits::default(),
        )
        .expect("wrong-type shape fixture should encode");
        let wrong_type_error = decode_plugin_manifest_preserves(
            &wrong_type.packed_bytes,
            PreservesSyntax::Packed,
            limits(),
            PreservesLimits::default(),
        )
        .expect_err("wrong field types must fail closed");

        assert!(matches!(malformed_error, PluginAbiPreservesError::Codec(_)));
        assert!(matches!(missing_error, PluginAbiPreservesError::Codec(_)));
        assert!(matches!(
            unknown_enum_error,
            PluginAbiPreservesError::Codec(_)
        ));
        assert!(matches!(
            wrong_type_error,
            PluginAbiPreservesError::Codec(_)
        ));
    }

    #[test]
    fn checked_in_schema_covers_selected_rust_abi_families() {
        validate_plugin_abi_preserves_schema(PLUGIN_ABI_PRESERVES_SCHEMA)
            .expect("checked-in schema should cover selected Rust ABI families");
        let stale = PLUGIN_ABI_PRESERVES_SCHEMA.replace("ParameterField", "StaleField");
        let error = validate_plugin_abi_preserves_schema(&stale)
            .expect_err("schema drift fixture must fail closed");

        assert_eq!(
            error,
            PluginAbiPreservesError::StaleSchema {
                missing_token: "ParameterField".to_string(),
            }
        );
    }
}
