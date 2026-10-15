/// Key material for BLAKE3 keyed redaction digests.
#[derive(Clone)]
pub struct RedactionKey {
    bytes: [u8; blake3::KEY_LEN],
}

impl RedactionKey {
    /// Construct a key from caller-owned bytes.
    pub const fn new(bytes: [u8; blake3::KEY_LEN]) -> Self {
        Self { bytes }
    }

    fn as_bytes(&self) -> &[u8; blake3::KEY_LEN] {
        &self.bytes
    }
}

impl std::fmt::Debug for RedactionKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RedactionKey([REDACTED])")
    }
}

/// Explicit redaction context supplied by a shell or host boundary.
#[derive(Debug, Clone, Copy)]
pub struct RedactionContext<'a> {
    pub key: Option<&'a RedactionKey>,
    pub key_id: Option<&'a str>,
}

impl<'a> RedactionContext<'a> {
    /// Context for surfaces that intentionally cannot correlate without a key.
    pub const fn missing() -> Self {
        Self {
            key: None,
            key_id: None,
        }
    }

    /// Context for deterministic keyed redaction.
    pub const fn with_key(key: &'a RedactionKey, key_id: Option<&'a str>) -> Self {
        Self {
            key: Some(key),
            key_id,
        }
    }
}

/// Known keyed redaction digest domains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RedactionDomain {
    /// Sensitive provider, endpoint, credential, or connection reference.
    ProviderReference,
}

impl RedactionDomain {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new redaction domains must fail compilation until a stable digest label is assigned"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ProviderReference => "seaglass.redaction-reference.v1",
        }
    }
}

/// Serialized keyed redaction digest. The raw key is never included.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KeyedRedactionDigest {
    pub algorithm: String,
    pub domain: String,
    pub key_id: Option<String>,
    pub digest: String,
}

/// Build a keyed redaction digest for sensitive references.
pub fn keyed_redaction_digest(
    domain: RedactionDomain,
    context: RedactionContext<'_>,
    reference: &[u8],
) -> Result<KeyedRedactionDigest, crate::RedactionError> {
    let key = context.key.ok_or(crate::RedactionError::MissingKey)?;
    let mut material = Vec::new();
    crate::legacy::append_length_prefixed(&mut material, domain.as_str().as_bytes());
    crate::legacy::append_length_prefixed(&mut material, reference);
    let digest = blake3::keyed_hash(key.as_bytes(), &material);
    Ok(KeyedRedactionDigest {
        algorithm: crate::BLAKE3_KEYED_256_ALGORITHM.to_string(),
        domain: domain.as_str().to_string(),
        key_id: context.key_id.map(str::to_string),
        digest: digest.to_hex().to_string(),
    })
}
