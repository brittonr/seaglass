const SECRET_DOMAIN_MARKERS: &[&str] = &["password", "secret", "kdf", "credential"];

/// Known authoritative content-identity domains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FingerprintDomain {
    /// Durable pipeline behavior projection.
    PipelineBehavior,
    /// Canonical DataFrame content identity.
    DataFrame,
    /// Durable node configuration identity.
    NodeConfig,
    /// Runtime cache entry identity.
    RuntimeCacheEntry,
    /// Provider plan identity.
    ProviderPlan,
    /// Generic artifact identity.
    Artifact,
    /// Redacted execution receipt identity.
    ExecutionReceipt,
    /// Contract-validated authored or policy artifact material.
    ContractValidatedArtifact,
    /// Full test harness matrix policy export.
    FullTestHarnessMatrixPolicy,
    /// Internal connector evidence identity.
    ConnectorEvidence,
}

impl FingerprintDomain {
    /// Stable domain string included in BLAKE3 material or serialized metadata.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new identity domains must fail compilation until a stable wire label is assigned"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PipelineBehavior => "seaglass.pipeline-behavior.v1",
            Self::DataFrame => "seaglass.dataframe.v1",
            Self::NodeConfig => "seaglass.node-config.v1",
            Self::RuntimeCacheEntry => "seaglass.runtime-cache-entry.v1",
            Self::ProviderPlan => "seaglass.provider-plan.v1",
            Self::Artifact => "seaglass.artifact.v1",
            Self::ExecutionReceipt => "seaglass.execution-receipt.v1",
            Self::ContractValidatedArtifact => "seaglass.contract-validated-artifact.v1",
            Self::FullTestHarnessMatrixPolicy => "seaglass.policy.full-test-harness.v1",
            Self::ConnectorEvidence => "seaglass.connector-evidence.v1",
        }
    }

    /// Parse a caller-supplied authoritative domain.
    pub fn parse_authoritative(domain: &str) -> Result<Self, crate::FingerprintDomainError> {
        let trimmed = domain.trim();
        if trimmed.is_empty() {
            return Err(crate::FingerprintDomainError::EmptyDomain);
        }
        if !has_version_suffix(trimmed) {
            return Err(crate::FingerprintDomainError::UnversionedDomain {
                domain: trimmed.to_string(),
            });
        }
        if contains_secret_domain_marker(trimmed) {
            return Err(crate::FingerprintDomainError::SecretMaterialDomain {
                domain: trimmed.to_string(),
            });
        }
        match trimmed {
            value if value == Self::PipelineBehavior.as_str() => Ok(Self::PipelineBehavior),
            value if value == Self::DataFrame.as_str() => Ok(Self::DataFrame),
            value if value == Self::NodeConfig.as_str() => Ok(Self::NodeConfig),
            value if value == Self::RuntimeCacheEntry.as_str() => Ok(Self::RuntimeCacheEntry),
            value if value == Self::ProviderPlan.as_str() => Ok(Self::ProviderPlan),
            value if value == Self::Artifact.as_str() => Ok(Self::Artifact),
            value if value == Self::ExecutionReceipt.as_str() => Ok(Self::ExecutionReceipt),
            value if value == Self::ContractValidatedArtifact.as_str() => {
                Ok(Self::ContractValidatedArtifact)
            }
            value if value == Self::FullTestHarnessMatrixPolicy.as_str() => {
                Ok(Self::FullTestHarnessMatrixPolicy)
            }
            value if value == Self::ConnectorEvidence.as_str() => Ok(Self::ConnectorEvidence),
            other => Err(crate::FingerprintDomainError::UnknownDomain {
                domain: other.to_string(),
            }),
        }
    }
}

/// Serialized identity for a domain-separated content digest.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DomainSeparatedFingerprint {
    pub algorithm: String,
    pub domain: String,
    pub canonicalization: String,
    pub digest: String,
}

/// Alias used by newer callers that treat the fingerprint as authoritative content metadata.
pub type ContentDigest = DomainSeparatedFingerprint;

/// Explicit inputs for contract-validated artifact fingerprinting.
#[derive(Debug, Clone, Copy)]
pub struct ContractValidatedArtifactFingerprintInput<'a> {
    pub contract_identity: &'a str,
    pub domain: FingerprintDomain,
    pub canonical_bytes: &'a [u8],
}

pub(crate) fn has_version_suffix(domain: &str) -> bool {
    domain.rsplit_once(".v").is_some_and(|(_, suffix)| {
        !suffix.is_empty() && suffix.chars().all(|character| character.is_ascii_digit())
    })
}

fn contains_secret_domain_marker(domain: &str) -> bool {
    let lowered = domain.to_ascii_lowercase();
    SECRET_DOMAIN_MARKERS
        .iter()
        .any(|marker| lowered.contains(marker))
}
