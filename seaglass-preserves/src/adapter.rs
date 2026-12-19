//! Product-owned profile and error adapter over Kamacite codec mechanics.

mod json;

#[derive(Debug, serde::Deserialize, serde::Serialize)]
#[serde(rename = "seaglass-preserves-envelope-v1", deny_unknown_fields)]
struct PreservesEnvelope<T> {
    schema_version: String,
    kind: String,
    payload: T,
}

#[derive(serde::Serialize)]
#[serde(rename = "seaglass-preserves-envelope-v1")]
struct PreservesEnvelopeRef<'a, T> {
    schema_version: &'a str,
    kind: &'a str,
    payload: &'a T,
}

impl From<crate::PreservesLimits> for kamacite_core::PreservesLimits {
    fn from(value: crate::PreservesLimits) -> Self {
        Self {
            max_input_bytes: value.max_input_bytes,
            max_output_bytes: value.max_output_bytes,
            max_depth: value.max_depth,
            max_collection_items: value.max_collection_items,
            max_atom_bytes: value.max_atom_bytes,
            max_values: value.max_values,
        }
    }
}

impl From<crate::PreservesSyntax> for kamacite_core::PreservesSyntax {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "the From trait is non-const and new syntax variants require explicit codec mapping"
        )
    )]
    fn from(value: crate::PreservesSyntax) -> Self {
        match value {
            crate::PreservesSyntax::Text => Self::Text,
            crate::PreservesSyntax::Packed => Self::Packed,
        }
    }
}

fn schema(profile: crate::PreservesProfile<'_>) -> kamacite_core::PreservesSchema<'_> {
    kamacite_core::PreservesSchema {
        schema_version: profile.schema_version,
        root_label: crate::PRESERVES_ENVELOPE_ROOT,
    }
}

fn validate_profile(profile: crate::PreservesProfile<'_>) -> Result<(), crate::PreservesError> {
    if profile.schema_version.trim().is_empty() {
        return Err(crate::PreservesError::InvalidProfile("schema_version"));
    }
    if profile.kind.trim().is_empty() {
        return Err(crate::PreservesError::InvalidProfile("kind"));
    }
    Ok(())
}

fn validate_limits(limits: crate::PreservesLimits) -> Result<(), crate::PreservesError> {
    let fields = [
        ("max_input_bytes", limits.max_input_bytes),
        ("max_output_bytes", limits.max_output_bytes),
        ("max_depth", limits.max_depth),
        ("max_collection_items", limits.max_collection_items),
        ("max_atom_bytes", limits.max_atom_bytes),
        ("max_values", limits.max_values),
    ];
    for (field, value) in fields {
        if value == 0 {
            return Err(crate::PreservesError::InvalidPolicy(field));
        }
    }
    Ok(())
}

fn validate_request(
    profile: crate::PreservesProfile<'_>,
    limits: crate::PreservesLimits,
) -> Result<(), crate::PreservesError> {
    validate_profile(profile)?;
    validate_limits(limits)
}

fn validate_envelope_profile<T>(
    envelope: &PreservesEnvelope<T>,
    profile: crate::PreservesProfile<'_>,
) -> Result<(), crate::PreservesError> {
    validate_profile(profile)?;
    if envelope.schema_version != profile.schema_version {
        return Err(crate::PreservesError::UnsupportedSchemaVersion {
            expected: profile.schema_version.to_string(),
            actual: envelope.schema_version.clone(),
        });
    }
    if envelope.kind != profile.kind {
        return Err(crate::PreservesError::UnsupportedKind {
            expected: profile.kind.to_string(),
            actual: envelope.kind.clone(),
        });
    }
    Ok(())
}

mod text;

fn artifact_from_kamacite(
    artifact: kamacite_core::CanonicalPreservesArtifact,
    profile: crate::PreservesProfile<'_>,
) -> crate::CanonicalPreservesArtifact {
    crate::CanonicalPreservesArtifact {
        schema_version: profile.schema_version.to_string(),
        kind: profile.kind.to_string(),
        canonical_codec: crate::PRESERVES_CANONICAL_CODEC.to_string(),
        packed_bytes: artifact.packed_bytes,
        text_projection: text::projection_controls(
            artifact.text_projection,
        ),
    }
}


type CoreError = kamacite_core::PreservesCodecError;
type ProductError = crate::PreservesError;

const TYPED_CONTENT_MISMATCH: &str =
    "Preserves canonical content does not match the typed artifact";

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "codec error translation preserves owned messages and formats typed mismatch diagnostics"
    )
)]
fn map_codec_error(error: CoreError) -> ProductError {
    match error {
        CoreError::InvalidPolicy(field) => ProductError::InvalidPolicy(field),
        CoreError::InputLimit {
            actual: actual_bytes,
            limit: limit_bytes,
        } => ProductError::InputLimit {
            actual: actual_bytes,
            limit: limit_bytes,
        },
        CoreError::OutputLimit {
            actual: actual_bytes,
            limit: limit_bytes,
        } => ProductError::OutputLimit {
            actual: actual_bytes,
            limit: limit_bytes,
        },
        CoreError::DepthLimit {
            actual: actual_depth_levels,
            limit: maximum_depth_levels,
        } => ProductError::DepthLimit {
            actual: actual_depth_levels,
            limit: maximum_depth_levels,
        },
        CoreError::CollectionLimit {
            actual: actual_item_count,
            limit: maximum_item_count,
        } => ProductError::CollectionLimit {
            actual: actual_item_count,
            limit: maximum_item_count,
        },
        CoreError::AtomLimit {
            actual: actual_bytes,
            limit: limit_bytes,
        } => ProductError::AtomLimit {
            actual: actual_bytes,
            limit: limit_bytes,
        },
        CoreError::ValueLimit {
            actual: actual_value_count,
            limit: maximum_value_count,
        } => ProductError::ValueLimit {
            actual: actual_value_count,
            limit: maximum_value_count,
        },
        CoreError::Malformed(message) => ProductError::Malformed(message),
        CoreError::UnsupportedAnnotation => ProductError::UnsupportedAnnotation,
        CoreError::UnsupportedEmbeddedValue => ProductError::UnsupportedEmbeddedValue,
        CoreError::UnsupportedSchema { actual, .. } => ProductError::UnsupportedRoot { actual },
        CoreError::NonCanonicalPacked => ProductError::NonCanonicalPacked,
        CoreError::TypedDecode(message) => ProductError::TypedDecode(message),
        CoreError::TypedContentMismatch => {
            ProductError::TypedDecode(TYPED_CONTENT_MISMATCH.to_string())
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "encode error translation preserves owned messages and formats typed mismatch diagnostics"
    )
)]
fn map_encode_error(error: CoreError) -> ProductError {
    match error {
        CoreError::Malformed(message) | CoreError::TypedDecode(message) => {
            ProductError::TypedEncode(message)
        }
        CoreError::TypedContentMismatch => {
            ProductError::TypedEncode(TYPED_CONTENT_MISMATCH.to_string())
        }
        other => map_codec_error(other),
    }
}

pub(crate) fn encode_preserves<T: serde::Serialize>(
    payload: &T,
    profile: crate::PreservesProfile<'_>,
    limits: crate::PreservesLimits,
) -> Result<crate::CanonicalPreservesArtifact, crate::PreservesError> {
    validate_request(profile, limits)?;
    let envelope = PreservesEnvelopeRef {
        schema_version: profile.schema_version,
        kind: profile.kind,
        payload,
    };
    let artifact = kamacite_core::encode_typed_preserves(&envelope, schema(profile), limits.into())
        .map_err(map_encode_error)?;
    Ok(artifact_from_kamacite(artifact, profile))
}

pub(crate) fn encode_json_preserves(
    payload: &serde_json::Value,
    profile: crate::PreservesProfile<'_>,
    limits: crate::PreservesLimits,
) -> Result<crate::CanonicalPreservesArtifact, crate::PreservesError> {
    encode_preserves(&json::ValueRef(payload), profile, limits)
}

pub(crate) fn decode_preserves<T: serde::de::DeserializeOwned>(
    input: &[u8],
    syntax: crate::PreservesSyntax,
    profile: crate::PreservesProfile<'_>,
    limits: crate::PreservesLimits,
) -> Result<T, crate::PreservesError> {
    validate_request(profile, limits)?;
    let artifact =
        kamacite_core::canonicalize_preserves(input, syntax.into(), schema(profile), limits.into())
            .map_err(map_codec_error)?;
    let envelope: PreservesEnvelope<T> =
        kamacite_core::decode_typed_preserves(&artifact).map_err(map_codec_error)?;
    validate_envelope_profile(&envelope, profile)?;
    Ok(envelope.payload)
}

pub(crate) fn decode_json_preserves(
    input: &[u8],
    syntax: crate::PreservesSyntax,
    profile: crate::PreservesProfile<'_>,
    limits: crate::PreservesLimits,
) -> Result<serde_json::Value, crate::PreservesError> {
    validate_request(profile, limits)?;
    let artifact =
        kamacite_core::canonicalize_preserves(input, syntax.into(), schema(profile), limits.into())
            .map_err(map_codec_error)?;
    json::decode_envelope(artifact.value.into(), profile, limits)
}

pub(crate) fn canonicalize_preserves<T: serde::de::DeserializeOwned>(
    input: &[u8],
    syntax: crate::PreservesSyntax,
    profile: crate::PreservesProfile<'_>,
    limits: crate::PreservesLimits,
) -> Result<crate::CanonicalPreservesArtifact, crate::PreservesError> {
    validate_request(profile, limits)?;
    let artifact =
        kamacite_core::canonicalize_preserves(input, syntax.into(), schema(profile), limits.into())
            .map_err(map_codec_error)?;
    let envelope: PreservesEnvelope<T> =
        kamacite_core::decode_typed_preserves(&artifact).map_err(map_codec_error)?;
    validate_envelope_profile(&envelope, profile)?;
    Ok(artifact_from_kamacite(artifact, profile))
}
