use super::*;

#[test]
fn reviewed_core_matches_wrapper_and_records_approved_digest_migration() {
    let migrated = fingerprint_canonical_bytes(
        FingerprintDomain::FullTestHarnessMatrixPolicy,
        CANONICAL_BYTES,
    );
    let mut reviewed = content_identity_core::IdentityHasher::new(
        content_identity_core::Domain::new(FingerprintDomain::FullTestHarnessMatrixPolicy.as_str())
            .expect("fixed Seaglass domain is valid for the reviewed core"),
    );
    reviewed
        .update_tagged_str(b"canonicalization", CANONICAL_BYTES_CANONICALIZATION)
        .expect("fixed canonicalization length fits u64")
        .update_tagged_str(b"field-kind", "bytes")
        .expect("fixed field kind length fits u64")
        .update_tagged_str(b"field-name", "canonical-bytes")
        .expect("fixed field name length fits u64")
        .update_tagged_bytes(b"field-value", CANONICAL_BYTES)
        .expect("fixed fixture length fits u64");

    let mut legacy = blake3::Hasher::new();
    legacy.update(
        FingerprintDomain::FullTestHarnessMatrixPolicy
            .as_str()
            .as_bytes(),
    );
    legacy.update(LEGACY_DOMAIN_SEPARATOR);
    legacy.update(CANONICAL_BYTES);
    let legacy_digest = legacy.finalize().to_hex().to_string();
    let reviewed_digest = reviewed.finish().to_hex();

    assert_eq!(legacy_digest, EXPECTED_LEGACY_POLICY_DIGEST);
    assert_eq!(reviewed_digest, EXPECTED_SHARED_POLICY_DIGEST);
    assert_eq!(migrated.digest, reviewed_digest);
    assert_ne!(migrated.digest, legacy_digest);
}

#[test]
fn reviewed_core_rejects_security_domains_and_duplicate_map_keys() {
    assert!(matches!(
        content_identity_core::Domain::new("seaglass.password-kdf.v1"),
        Err(content_identity_core::IdentityError::SecuritySensitiveDomain { .. })
    ));

    let mut reviewed = content_identity_core::IdentityHasher::new(
        content_identity_core::Domain::new(FingerprintDomain::ProviderPlan.as_str())
            .expect("fixed Seaglass domain is valid for the reviewed core"),
    );
    assert!(matches!(
        reviewed.update_sorted_map(b"params", &[("key", "one"), ("key", "two")]),
        Err(content_identity_core::IdentityError::DuplicateMapKey { .. })
    ));
}

#[test]
fn checked_domain_rejects_empty_unknown_secret_and_unversioned_domains() {
    assert_eq!(
        fingerprint_authoritative_domain_bytes("", CANONICAL_BYTES),
        Err(FingerprintDomainError::EmptyDomain)
    );
    assert!(matches!(
        fingerprint_authoritative_domain_bytes("seaglass.unknown.v1", CANONICAL_BYTES),
        Err(FingerprintDomainError::UnknownDomain { domain }) if domain == "seaglass.unknown.v1"
    ));
    assert!(matches!(
        fingerprint_authoritative_domain_bytes("seaglass.password-kdf.v1", CANONICAL_BYTES),
        Err(FingerprintDomainError::SecretMaterialDomain { domain }) if domain == "seaglass.password-kdf.v1"
    ));
    assert!(matches!(
        fingerprint_authoritative_domain_bytes("seaglass.pipeline-behavior", CANONICAL_BYTES),
        Err(FingerprintDomainError::UnversionedDomain { domain }) if domain == "seaglass.pipeline-behavior"
    ));
}

#[test]
fn contract_validated_artifact_material_includes_contract_identity(
) -> Result<(), FingerprintMaterialError> {
    let first =
        fingerprint_contract_validated_artifact(ContractValidatedArtifactFingerprintInput {
            contract_identity: CONTRACT_IDENTITY,
            domain: FingerprintDomain::FullTestHarnessMatrixPolicy,
            canonical_bytes: CANONICAL_BYTES,
        })?;
    let second =
        fingerprint_contract_validated_artifact(ContractValidatedArtifactFingerprintInput {
            contract_identity: "docs/other.ncl#OtherContract",
            domain: FingerprintDomain::FullTestHarnessMatrixPolicy,
            canonical_bytes: CANONICAL_BYTES,
        })?;

    assert_ne!(first.digest, second.digest);
    Ok(())
}

#[test]
fn contract_validated_artifact_rejects_empty_contract_identity() {
    let result =
        fingerprint_contract_validated_artifact(ContractValidatedArtifactFingerprintInput {
            contract_identity: " ",
            domain: FingerprintDomain::FullTestHarnessMatrixPolicy,
            canonical_bytes: CANONICAL_BYTES,
        });

    assert_eq!(result, Err(FingerprintMaterialError::EmptyContractIdentity));
}
