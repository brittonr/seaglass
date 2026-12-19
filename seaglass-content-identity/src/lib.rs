#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(clippy::module_name_repetitions)]

//! Pure domain-separated BLAKE3 content identity helpers.
//!
//! Callers own I/O, parsing, validation, canonical serialization, redaction key
//! lookup, and receipt writing. This crate hashes only explicit in-memory facts.
//!
//! The wrapper and compatibility tests retain Seaglass domains around the shared core.
// r[impl polars-compat.engine-policy.identity-stability]
// r[impl seaglass.shared_content_identity.boundary]
// r[verify seaglass.shared_content_identity.boundary.scenario.overreach]
// r[verify seaglass.shared_content_identity.compatibility]
// r[verify seaglass.shared_content_identity.compatibility.scenario.drift]
// r[verify seaglass.shared_content_identity.compatibility.scenario.stable]
// r[verify seaglass.shared_content_identity.cutover]
// r[verify seaglass.shared_content_identity.cutover.scenario.accepted]
// r[verify seaglass.shared_content_identity.cutover.scenario.non-claim]
// r[verify seaglass.shared_content_identity.publication]
// r[verify seaglass.shared_content_identity.publication.scenario.blocked]

mod errors;
mod legacy;
mod model;
mod operations;
mod privacy;
mod writer;

pub use errors::{
    FingerprintDomainError, FingerprintMaterialError, FingerprintMetadataError,
    FingerprintVerificationError, LegacyDigestError, RedactionError,
};
pub use legacy::{legacy_u64_from_digest, legacy_u64_from_digest_hex};
pub use model::{
    ContentDigest, ContractValidatedArtifactFingerprintInput, DomainSeparatedFingerprint,
    FingerprintDomain,
};
pub use operations::{
    contract_validated_artifact_material, fingerprint_authoritative_domain_bytes,
    fingerprint_canonical_bytes, fingerprint_contract_validated_artifact,
    fingerprint_labeled_canonical_bytes, fingerprint_serializable_value,
    validate_fingerprint_contract, validate_fingerprint_metadata,
    verify_canonical_bytes_fingerprint,
};
pub use privacy::{
    keyed_redaction_digest, KeyedRedactionDigest, RedactionContext, RedactionDomain, RedactionKey,
};
pub use writer::{FieldName, HashMaterialWriter};

pub const BLAKE3_256_ALGORITHM: &str = "blake3-256";
pub const BLAKE3_KEYED_256_ALGORITHM: &str = "blake3-keyed-256";
pub const CANONICAL_BYTES_CANONICALIZATION: &str = "seaglass.raw-bytes.v2";
/// Typed, chunk-layout-independent column value streams for DataFrame digests.
pub const DATAFRAME_TYPED_COLUMNS_CANONICALIZATION: &str = "seaglass.dataframe-typed-columns.v1";
pub const FRAMED_MATERIAL_CANONICALIZATION: &str = "seaglass.framed-material.v2";
pub const PRESERVES_PACKED_CANONICALIZATION: &str = "seaglass.preserves-packed.v2";
pub const RUNTIME_CACHE_KEY_VERSION: &str = "v3";

pub(crate) const HEX_CHARS_PER_BYTE: usize = 2;
pub(crate) const DIGEST_HEX_LEN: usize = blake3::OUT_LEN.saturating_mul(HEX_CHARS_PER_BYTE);
pub(crate) const LEGACY_U64_BYTES: usize = std::mem::size_of::<u64>();
pub(crate) const LEGACY_U64_HEX_CHARS: usize = LEGACY_U64_BYTES.saturating_mul(HEX_CHARS_PER_BYTE);

#[cfg(test)]
mod tests;
