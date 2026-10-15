use super::*;

#[test]
fn fingerprint_is_deterministic_for_same_domain_and_bytes() {
    let first = fingerprint_canonical_bytes(
        FingerprintDomain::FullTestHarnessMatrixPolicy,
        CANONICAL_BYTES,
    );
    let second = fingerprint_canonical_bytes(
        FingerprintDomain::FullTestHarnessMatrixPolicy,
        CANONICAL_BYTES,
    );

    assert_eq!(first, second);
    assert_eq!(first.algorithm, BLAKE3_256_ALGORITHM);
    assert_eq!(first.canonicalization, CANONICAL_BYTES_CANONICALIZATION);
    assert_eq!(
        first.domain,
        FingerprintDomain::FullTestHarnessMatrixPolicy.as_str()
    );
    assert_eq!(first.digest.len(), DIGEST_HEX_LEN);
}

#[test]
fn labeled_canonical_bytes_are_deterministic_and_fail_closed_without_versioning() {
    let first = fingerprint_labeled_canonical_bytes(
        FingerprintDomain::ExecutionReceipt,
        PRESERVES_PACKED_CANONICALIZATION,
        CANONICAL_BYTES,
    )
    .expect("versioned canonicalization should be accepted");
    let second = fingerprint_labeled_canonical_bytes(
        FingerprintDomain::ExecutionReceipt,
        PRESERVES_PACKED_CANONICALIZATION,
        CANONICAL_BYTES,
    )
    .expect("same labeled material should be accepted");

    assert_eq!(first, second);
    assert_eq!(first.algorithm, BLAKE3_256_ALGORITHM);
    assert_eq!(first.domain, FingerprintDomain::ExecutionReceipt.as_str());
    assert_eq!(first.canonicalization, PRESERVES_PACKED_CANONICALIZATION);
    assert_eq!(
        fingerprint_labeled_canonical_bytes(
            FingerprintDomain::ExecutionReceipt,
            "",
            CANONICAL_BYTES,
        ),
        Err(FingerprintMaterialError::EmptyCanonicalization)
    );
    assert_eq!(
        fingerprint_labeled_canonical_bytes(
            FingerprintDomain::ExecutionReceipt,
            "preserves-packed",
            CANONICAL_BYTES,
        ),
        Err(FingerprintMaterialError::UnversionedCanonicalization {
            canonicalization: "preserves-packed".to_string(),
        })
    );
}

#[test]
fn fingerprint_is_domain_separated_for_same_bytes() {
    let policy = fingerprint_canonical_bytes(
        FingerprintDomain::FullTestHarnessMatrixPolicy,
        CANONICAL_BYTES,
    );
    let artifact = fingerprint_canonical_bytes(
        FingerprintDomain::ContractValidatedArtifact,
        CANONICAL_BYTES,
    );

    assert_ne!(policy.digest, artifact.digest);
}

#[test]
fn serialized_identity_names_algorithm_domain_canonicalization_and_digest(
) -> Result<(), serde_json::Error> {
    let fingerprint = fingerprint_canonical_bytes(
        FingerprintDomain::ContractValidatedArtifact,
        CANONICAL_BYTES,
    );
    let value = serde_json::to_value(&fingerprint)?;

    assert_eq!(value["algorithm"], BLAKE3_256_ALGORITHM);
    assert_eq!(
        value["domain"],
        FingerprintDomain::ContractValidatedArtifact.as_str()
    );
    assert_eq!(value["canonicalization"], CANONICAL_BYTES_CANONICALIZATION);
    assert_eq!(value["digest"].as_str().map(str::len), Some(DIGEST_HEX_LEN));
    Ok(())
}

#[test]
fn structured_metadata_accepts_supported_values_and_rejects_malformed_values() {
    let valid = fingerprint_canonical_bytes(FingerprintDomain::Artifact, CANONICAL_BYTES);
    assert_eq!(validate_fingerprint_metadata(&valid), Ok(()));

    let mut unsupported_algorithm = valid.clone();
    unsupported_algorithm.algorithm = "sha256".to_string();
    assert!(matches!(
        validate_fingerprint_metadata(&unsupported_algorithm),
        Err(FingerprintMetadataError::UnsupportedAlgorithm { .. })
    ));

    let mut malformed_digest = valid;
    malformed_digest.digest = "not-a-full-width-digest".to_string();
    assert!(matches!(
        validate_fingerprint_metadata(&malformed_digest),
        Err(FingerprintMetadataError::InvalidDigestLength { .. })
    ));
}

#[test]
fn fingerprint_contract_verification_accepts_exact_content_and_rejects_drift() {
    let valid = fingerprint_canonical_bytes(FingerprintDomain::ConnectorEvidence, CANONICAL_BYTES);
    assert_eq!(
        verify_canonical_bytes_fingerprint(
            FingerprintDomain::ConnectorEvidence,
            CANONICAL_BYTES,
            &valid,
        ),
        Ok(())
    );

    let wrong_domain = fingerprint_canonical_bytes(FingerprintDomain::Artifact, CANONICAL_BYTES);
    assert!(matches!(
        validate_fingerprint_contract(
            &wrong_domain,
            FingerprintDomain::ConnectorEvidence,
            CANONICAL_BYTES_CANONICALIZATION,
        ),
        Err(FingerprintVerificationError::UnexpectedDomain { .. })
    ));

    let wrong_canonicalization = fingerprint_labeled_canonical_bytes(
        FingerprintDomain::ConnectorEvidence,
        PRESERVES_PACKED_CANONICALIZATION,
        CANONICAL_BYTES,
    )
    .expect("versioned canonicalization should be accepted");
    assert!(matches!(
        validate_fingerprint_contract(
            &wrong_canonicalization,
            FingerprintDomain::ConnectorEvidence,
            CANONICAL_BYTES_CANONICALIZATION,
        ),
        Err(FingerprintVerificationError::UnexpectedCanonicalization { .. })
    ));

    assert_eq!(
        verify_canonical_bytes_fingerprint(
            FingerprintDomain::ConnectorEvidence,
            b"stale connector evidence",
            &valid,
        ),
        Err(FingerprintVerificationError::ContentMismatch)
    );
}
