/// Validate Seaglass-owned structured content digest metadata.
pub fn validate_fingerprint_metadata(
    fingerprint: &crate::DomainSeparatedFingerprint,
) -> Result<(), crate::FingerprintMetadataError> {
    debug_assert_ne!(crate::BLAKE3_256_ALGORITHM, "");
    debug_assert_eq!(
        crate::DIGEST_HEX_LEN,
        blake3::OUT_LEN.saturating_mul(crate::HEX_CHARS_PER_BYTE)
    );
    if fingerprint.algorithm != crate::BLAKE3_256_ALGORITHM {
        return Err(crate::FingerprintMetadataError::UnsupportedAlgorithm {
            algorithm: fingerprint.algorithm.clone(),
        });
    }
    crate::FingerprintDomain::parse_authoritative(&fingerprint.domain)
        .map_err(crate::FingerprintMetadataError::InvalidDomain)?;
    if !matches!(
        fingerprint.canonicalization.as_str(),
        crate::CANONICAL_BYTES_CANONICALIZATION
            | crate::DATAFRAME_TYPED_COLUMNS_CANONICALIZATION
            | crate::FRAMED_MATERIAL_CANONICALIZATION
            | crate::PRESERVES_PACKED_CANONICALIZATION
    ) {
        return Err(
            crate::FingerprintMetadataError::UnsupportedCanonicalization {
                canonicalization: fingerprint.canonicalization.clone(),
            },
        );
    }
    if fingerprint.digest.len() != crate::DIGEST_HEX_LEN {
        return Err(crate::FingerprintMetadataError::InvalidDigestLength {
            actual_hex_chars: fingerprint.digest.len(),
        });
    }
    if let Some(character) = fingerprint
        .digest
        .chars()
        .find(|character| !character.is_ascii_hexdigit())
    {
        return Err(crate::FingerprintMetadataError::InvalidDigestHex { character });
    }
    Ok(())
}

/// Validate metadata against one explicit content-identity contract.
pub fn validate_fingerprint_contract(
    fingerprint: &crate::DomainSeparatedFingerprint,
    expected_domain: crate::FingerprintDomain,
    expected_canonicalization: &str,
) -> Result<(), crate::FingerprintVerificationError> {
    validate_fingerprint_metadata(fingerprint)
        .map_err(crate::FingerprintVerificationError::InvalidMetadata)?;
    validate_expected_domain(fingerprint, expected_domain)?;
    validate_expected_canonicalization(fingerprint, expected_canonicalization)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "verification errors clone owned metadata through non-const string APIs"
    )
)]
fn validate_expected_domain(
    fingerprint: &crate::DomainSeparatedFingerprint,
    expected_domain: crate::FingerprintDomain,
) -> Result<(), crate::FingerprintVerificationError> {
    let expected = expected_domain.as_str();
    if fingerprint.domain != expected {
        return Err(crate::FingerprintVerificationError::UnexpectedDomain {
            expected: expected.to_string(),
            actual: fingerprint.domain.clone(),
        });
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "verification errors clone owned metadata through non-const string APIs"
    )
)]
fn validate_expected_canonicalization(
    fingerprint: &crate::DomainSeparatedFingerprint,
    expected: &str,
) -> Result<(), crate::FingerprintVerificationError> {
    if fingerprint.canonicalization != expected {
        return Err(
            crate::FingerprintVerificationError::UnexpectedCanonicalization {
                expected: expected.to_string(),
                actual: fingerprint.canonicalization.clone(),
            },
        );
    }
    Ok(())
}

/// Verify canonical bytes against supplied structured fingerprint metadata.
pub fn verify_canonical_bytes_fingerprint(
    expected_domain: crate::FingerprintDomain,
    canonical_bytes: &[u8],
    fingerprint: &crate::DomainSeparatedFingerprint,
) -> Result<(), crate::FingerprintVerificationError> {
    validate_fingerprint_contract(
        fingerprint,
        expected_domain,
        crate::CANONICAL_BYTES_CANONICALIZATION,
    )?;
    let expected = fingerprint_canonical_bytes(expected_domain, canonical_bytes);
    if fingerprint.digest != expected.digest {
        return Err(crate::FingerprintVerificationError::ContentMismatch);
    }
    Ok(())
}

/// Build a domain-separated BLAKE3 fingerprint from explicit canonical bytes.
pub fn fingerprint_canonical_bytes(
    domain: crate::FingerprintDomain,
    canonical_bytes: &[u8],
) -> crate::DomainSeparatedFingerprint {
    let mut writer = crate::HashMaterialWriter::with_canonicalization(
        domain,
        crate::CANONICAL_BYTES_CANONICALIZATION,
    );
    writer.field_bytes("canonical-bytes", canonical_bytes);
    writer.finish()
}

/// Serialize and fingerprint a value, returning a structured error on failure.
pub fn fingerprint_serializable_value<T: serde::Serialize>(
    domain: crate::FingerprintDomain,
    value: &T,
) -> Result<crate::DomainSeparatedFingerprint, crate::FingerprintMaterialError> {
    let bytes = serde_json::to_vec(value).map_err(|error| {
        crate::FingerprintMaterialError::Serialization {
            reason: error.to_string(),
        }
    })?;
    Ok(fingerprint_canonical_bytes(domain, &bytes))
}

/// Build a domain-separated BLAKE3 fingerprint from a checked domain string.
pub fn fingerprint_authoritative_domain_bytes(
    domain: &str,
    canonical_bytes: &[u8],
) -> Result<crate::DomainSeparatedFingerprint, crate::FingerprintDomainError> {
    let parsed = crate::FingerprintDomain::parse_authoritative(domain)?;
    Ok(fingerprint_canonical_bytes(parsed, canonical_bytes))
}

/// Build a domain-separated BLAKE3 fingerprint from explicitly labeled canonical bytes.
pub fn fingerprint_labeled_canonical_bytes(
    domain: crate::FingerprintDomain,
    canonicalization: &str,
    canonical_bytes: &[u8],
) -> Result<crate::DomainSeparatedFingerprint, crate::FingerprintMaterialError> {
    let canonicalization = canonicalization.trim();
    if canonicalization.is_empty() {
        return Err(crate::FingerprintMaterialError::EmptyCanonicalization);
    }
    if !crate::model::has_version_suffix(canonicalization) {
        return Err(
            crate::FingerprintMaterialError::UnversionedCanonicalization {
                canonicalization: canonicalization.to_string(),
            },
        );
    }

    let mut writer = crate::HashMaterialWriter::with_canonicalization(domain, canonicalization);
    writer.field_bytes("canonical-bytes", canonical_bytes);
    Ok(writer.finish())
}

/// Build stable material from contract identity and contract-validated bytes.
pub fn contract_validated_artifact_material(
    contract_identity: &str,
    canonical_bytes: &[u8],
) -> Result<Vec<u8>, crate::FingerprintMaterialError> {
    let trimmed = contract_identity.trim();
    if trimmed.is_empty() {
        return Err(crate::FingerprintMaterialError::EmptyContractIdentity);
    }

    let identity = trimmed.as_bytes();
    let mut material =
        Vec::with_capacity(crate::legacy::material_capacity(identity, canonical_bytes));
    crate::legacy::append_length_prefixed(&mut material, identity);
    crate::legacy::append_length_prefixed(&mut material, canonical_bytes);
    Ok(material)
}

/// Fingerprint a contract-validated artifact from explicit identity and bytes.
pub fn fingerprint_contract_validated_artifact(
    input: crate::ContractValidatedArtifactFingerprintInput<'_>,
) -> Result<crate::DomainSeparatedFingerprint, crate::FingerprintMaterialError> {
    let material =
        contract_validated_artifact_material(input.contract_identity, input.canonical_bytes)?;
    Ok(fingerprint_canonical_bytes(input.domain, &material))
}
