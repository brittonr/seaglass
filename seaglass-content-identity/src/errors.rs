#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FingerprintDomainError {
    EmptyDomain,
    UnknownDomain { domain: String },
    UnversionedDomain { domain: String },
    SecretMaterialDomain { domain: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FingerprintMaterialError {
    EmptyContractIdentity,
    EmptyCanonicalization,
    UnversionedCanonicalization { canonicalization: String },
    Serialization { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FingerprintMetadataError {
    UnsupportedAlgorithm { algorithm: String },
    InvalidDomain(FingerprintDomainError),
    UnsupportedCanonicalization { canonicalization: String },
    InvalidDigestLength { actual_hex_chars: usize },
    InvalidDigestHex { character: char },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FingerprintVerificationError {
    InvalidMetadata(FingerprintMetadataError),
    UnexpectedDomain { expected: String, actual: String },
    UnexpectedCanonicalization { expected: String, actual: String },
    ContentMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegacyDigestError {
    DigestTooShort { actual_hex_chars: usize },
    InvalidHex { character: char },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedactionError {
    MissingKey,
}

impl std::fmt::Display for FingerprintDomainError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyDomain => formatter.write_str("fingerprint domain must not be empty"),
            Self::UnknownDomain { domain } => {
                write!(
                    formatter,
                    "unknown authoritative fingerprint domain: {domain}"
                )
            }
            Self::UnversionedDomain { domain } => write!(
                formatter,
                "fingerprint domain must include a semantic version: {domain}"
            ),
            Self::SecretMaterialDomain { domain } => write!(
                formatter,
                "fingerprint domain is not valid for password, secret, credential, or KDF material: {domain}"
            ),
        }
    }
}

impl std::error::Error for FingerprintDomainError {}

impl std::fmt::Display for FingerprintMaterialError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyContractIdentity => {
                formatter.write_str("contract identity must not be empty")
            }
            Self::EmptyCanonicalization => {
                formatter.write_str("canonicalization label must not be empty")
            }
            Self::UnversionedCanonicalization { canonicalization } => write!(
                formatter,
                "canonicalization label must end in a version suffix: {canonicalization:?}"
            ),
            Self::Serialization { reason } => {
                write!(
                    formatter,
                    "fingerprint material serialization failed: {reason}"
                )
            }
        }
    }
}

impl std::error::Error for FingerprintMaterialError {}

impl std::fmt::Display for FingerprintMetadataError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard Display trait method cannot be declared const"
        )
    )]
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedAlgorithm { algorithm } => {
                write!(
                    formatter,
                    "unsupported content digest algorithm: {algorithm}"
                )
            }
            Self::InvalidDomain(error) => {
                write!(formatter, "invalid content digest domain: {error}")
            }
            Self::UnsupportedCanonicalization { canonicalization } => write!(
                formatter,
                "unsupported Seaglass canonicalization: {canonicalization}"
            ),
            Self::InvalidDigestLength { actual_hex_chars } => write!(
                formatter,
                "content digest must contain {} hex characters, got {actual_hex_chars}",
                crate::DIGEST_HEX_LEN
            ),
            Self::InvalidDigestHex { character } => write!(
                formatter,
                "content digest contains invalid hex character: {character}"
            ),
        }
    }
}

impl std::error::Error for FingerprintMetadataError {}

impl std::fmt::Display for FingerprintVerificationError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard Display trait method cannot be declared const"
        )
    )]
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidMetadata(error) => {
                write!(formatter, "invalid fingerprint metadata: {error}")
            }
            Self::UnexpectedDomain { expected, actual } => {
                write!(
                    formatter,
                    "fingerprint domain must be {expected}, got {actual}"
                )
            }
            Self::UnexpectedCanonicalization { expected, actual } => write!(
                formatter,
                "fingerprint canonicalization must be {expected}, got {actual}"
            ),
            Self::ContentMismatch => {
                formatter.write_str("fingerprint digest does not match the supplied content")
            }
        }
    }
}

impl std::error::Error for FingerprintVerificationError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard Error trait method cannot be declared const"
        )
    )]
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidMetadata(error) => Some(error),
            Self::UnexpectedDomain { .. }
            | Self::UnexpectedCanonicalization { .. }
            | Self::ContentMismatch => None,
        }
    }
}

impl std::fmt::Display for LegacyDigestError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DigestTooShort { actual_hex_chars } => write!(
                formatter,
                "digest needs at least {} hex chars for a legacy u64 hint, got {actual_hex_chars}",
                crate::LEGACY_U64_HEX_CHARS
            ),
            Self::InvalidHex { character } => {
                write!(
                    formatter,
                    "digest contains invalid hex character: {character}"
                )
            }
        }
    }
}

impl std::error::Error for LegacyDigestError {}

impl std::fmt::Display for RedactionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingKey => {
                formatter.write_str("redaction key is required for sensitive material")
            }
        }
    }
}

impl std::error::Error for RedactionError {}
