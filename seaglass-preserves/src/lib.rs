//! Seaglass compatibility adapter over the reviewed Kamacite Preserves codec.
//!
//! DTO owners supply explicit profiles and perform domain validation after decode.
//! Seaglass owns its envelope, compatibility labels, and public error categories.
//! Kamacite owns bounded parsing, canonical writing, and typed conversion mechanics.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod adapter;
#[cfg(test)]
mod tests;

/// Canonical codec label recorded by Seaglass identity metadata.
pub const PRESERVES_CANONICAL_CODEC: &str =
    "seaglass-preserves-packed-canonical-v1-preserves-rs-5.0.0-rc.7";
/// Preserves crate version used by the codec.
pub const PRESERVES_PACKAGE_VERSION: &str = "5.0.0-rc.7";
/// Preserves text media type.
pub const PRESERVES_TEXT_MEDIA_TYPE: &str = "text/preserves";
/// Preserves packed media type.
pub const PRESERVES_PACKED_MEDIA_TYPE: &str = "application/preserves";
/// Preserves text extension.
pub const PRESERVES_TEXT_EXTENSION: &str = "pr";
/// Preserves packed extension.
pub const PRESERVES_PACKED_EXTENSION: &str = "prb";
/// Root record used by every typed Seaglass interchange artifact.
pub const PRESERVES_ENVELOPE_ROOT: &str = "seaglass-preserves-envelope-v1";

const DEFAULT_MAX_INPUT_BYTES: usize = 1_048_576;
const DEFAULT_MAX_OUTPUT_BYTES: usize = 2_097_152;
const DEFAULT_MAX_DEPTH: usize = 64;
const DEFAULT_MAX_COLLECTION_ITEMS: usize = 4_096;
const DEFAULT_MAX_ATOM_BYTES: usize = 262_144;
const DEFAULT_MAX_VALUES: usize = 65_536;

/// Explicit parser and output budgets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreservesLimits {
    pub max_input_bytes: usize,
    pub max_output_bytes: usize,
    pub max_depth: usize,
    pub max_collection_items: usize,
    pub max_atom_bytes: usize,
    pub max_values: usize,
}

impl PreservesLimits {
    /// Return the component-owned standard parser and output budget profile.
    pub const fn standard() -> Self {
        Self {
            max_input_bytes: DEFAULT_MAX_INPUT_BYTES,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            max_depth: DEFAULT_MAX_DEPTH,
            max_collection_items: DEFAULT_MAX_COLLECTION_ITEMS,
            max_atom_bytes: DEFAULT_MAX_ATOM_BYTES,
            max_values: DEFAULT_MAX_VALUES,
        }
    }
}

impl Default for PreservesLimits {
    fn default() -> Self {
        Self::standard()
    }
}

/// Supported Preserves transfer syntaxes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreservesSyntax {
    Text,
    Packed,
}

/// Domain-owned schema/version discriminator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreservesProfile<'a> {
    pub schema_version: &'a str,
    pub kind: &'a str,
}

/// Canonical result shared by text and packed inputs.
#[derive(Clone, Debug)]
pub struct CanonicalPreservesArtifact {
    pub schema_version: String,
    pub kind: String,
    pub canonical_codec: String,
    pub packed_bytes: Vec<u8>,
    pub text_projection: String,
}

// r[impl seaglass.kamacite_preserves.delegation]
// r[impl seaglass.kamacite_preserves.authority]
/// Encode a typed DTO as canonical packed Preserves and review text.
pub fn encode_preserves<T: serde::Serialize>(
    payload: &T,
    profile: PreservesProfile<'_>,
    limits: PreservesLimits,
) -> Result<CanonicalPreservesArtifact, PreservesError> {
    adapter::encode_preserves(payload, profile, limits)
}

/// Encode a JSON-projected DTO without feature-dependent numeric record tags.
///
/// Domain owners still validate the DTO before encoding or after decoding.
pub fn encode_json_preserves(
    payload: &serde_json::Value,
    profile: PreservesProfile<'_>,
    limits: PreservesLimits,
) -> Result<CanonicalPreservesArtifact, PreservesError> {
    adapter::encode_json_preserves(payload, profile, limits)
}

// r[impl seaglass.kamacite_preserves.delegation]
// r[impl seaglass.kamacite_preserves.authority]
/// Decode one bounded text or canonical-packed payload and verify its profile.
pub fn decode_preserves<T: serde::de::DeserializeOwned>(
    input: &[u8],
    syntax: PreservesSyntax,
    profile: PreservesProfile<'_>,
    limits: PreservesLimits,
) -> Result<T, PreservesError> {
    adapter::decode_preserves(input, syntax, profile, limits)
}

/// Decode a bounded Preserves envelope whose payload was serialized from JSON.
///
/// Unlike the fixed-shape typed decoder, this preserves JSON nulls and map keys
/// while rejecting records, symbols, and numbers JSON cannot represent.
pub fn decode_json_preserves(
    input: &[u8],
    syntax: PreservesSyntax,
    profile: PreservesProfile<'_>,
    limits: PreservesLimits,
) -> Result<serde_json::Value, PreservesError> {
    adapter::decode_json_preserves(input, syntax, profile, limits)
}

// r[impl seaglass.kamacite_preserves.delegation]
// r[impl seaglass.kamacite_preserves.authority]
/// Canonicalize and profile-check an input without exposing its typed payload.
pub fn canonicalize_preserves<T: serde::de::DeserializeOwned>(
    input: &[u8],
    syntax: PreservesSyntax,
    profile: PreservesProfile<'_>,
    limits: PreservesLimits,
) -> Result<CanonicalPreservesArtifact, PreservesError> {
    adapter::canonicalize_preserves::<T>(input, syntax, profile, limits)
}

/// Structured bounded-codec failure.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::numeric_units,
        reason = "public actual and limit fields are retained for API compatibility"
    )
)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PreservesError {
    InvalidPolicy(&'static str),
    InvalidProfile(&'static str),
    InputLimit { actual: usize, limit: usize },
    OutputLimit { actual: usize, limit: usize },
    DepthLimit { actual: usize, limit: usize },
    CollectionLimit { actual: usize, limit: usize },
    AtomLimit { actual: usize, limit: usize },
    ValueLimit { actual: usize, limit: usize },
    Malformed(String),
    UnsupportedAnnotation,
    UnsupportedEmbeddedValue,
    UnsupportedRoot { actual: String },
    UnsupportedSchemaVersion { expected: String, actual: String },
    UnsupportedKind { expected: String, actual: String },
    NonCanonicalPacked,
    TypedEncode(String),
    TypedDecode(String),
}

impl std::fmt::Display for PreservesError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPolicy(field) => {
                write!(formatter, "Preserves limit {field} must be nonzero")
            }
            Self::InvalidProfile(field) => {
                write!(formatter, "Preserves profile {field} must not be empty")
            }
            Self::InputLimit {
                actual: actual_bytes,
                limit: limit_bytes,
            } => write!(
                formatter,
                "Preserves input size {actual_bytes} exceeds limit {limit_bytes}"
            ),
            Self::OutputLimit {
                actual: actual_bytes,
                limit: limit_bytes,
            } => write!(
                formatter,
                "Preserves output size {actual_bytes} exceeds limit {limit_bytes}"
            ),
            Self::DepthLimit {
                actual: actual_depth_levels,
                limit: maximum_depth_levels,
            } => write!(
                formatter,
                "Preserves value depth {actual_depth_levels} exceeds limit {maximum_depth_levels}"
            ),
            Self::CollectionLimit {
                actual: actual_item_count,
                limit: maximum_item_count,
            } => write!(
                formatter,
                "Preserves collection size {actual_item_count} exceeds limit {maximum_item_count}"
            ),
            Self::AtomLimit {
                actual: actual_bytes,
                limit: limit_bytes,
            } => write!(
                formatter,
                "Preserves atom size {actual_bytes} exceeds limit {limit_bytes}"
            ),
            Self::ValueLimit {
                actual: actual_value_count,
                limit: maximum_value_count,
            } => write!(
                formatter,
                "Preserves value count {actual_value_count} exceeds limit {maximum_value_count}"
            ),
            Self::Malformed(message) => write!(formatter, "malformed Preserves input: {message}"),
            Self::UnsupportedAnnotation => {
                formatter.write_str("Preserves annotations are not admitted by this profile")
            }
            Self::UnsupportedEmbeddedValue => {
                formatter.write_str("embedded Preserves values are not admitted by this profile")
            }
            Self::UnsupportedRoot { actual } => write!(
                formatter,
                "Preserves root schema label {actual:?} does not match {:?}",
                PRESERVES_ENVELOPE_ROOT
            ),
            Self::UnsupportedSchemaVersion { expected, actual } => write!(
                formatter,
                "Preserves schema version {actual:?} does not match {expected:?}"
            ),
            Self::UnsupportedKind { expected, actual } => write!(
                formatter,
                "Preserves artifact kind {actual:?} does not match {expected:?}"
            ),
            Self::NonCanonicalPacked => {
                formatter.write_str("packed Preserves input is not canonical")
            }
            Self::TypedEncode(message) => {
                write!(formatter, "Preserves typed encode failed: {message}")
            }
            Self::TypedDecode(message) => {
                write!(formatter, "Preserves typed decode failed: {message}")
            }
        }
    }
}

impl std::error::Error for PreservesError {}
