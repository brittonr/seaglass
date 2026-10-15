use super::*;

#[test]
fn keyed_redaction_is_same_key_deterministic_and_key_separated() {
    let key = RedactionKey::new([REDACTION_KEY_BYTE; blake3::KEY_LEN]);
    let other_key = RedactionKey::new([OTHER_REDACTION_KEY_BYTE; blake3::KEY_LEN]);
    let context = RedactionContext::with_key(&key, Some("test-key-v1"));
    let other_context = RedactionContext::with_key(&other_key, Some("test-key-v2"));

    let first = keyed_redaction_digest(
        RedactionDomain::ProviderReference,
        context,
        b"cred://postgres/analytics",
    )
    .expect("fixed test key should redact");
    let second = keyed_redaction_digest(
        RedactionDomain::ProviderReference,
        context,
        b"cred://postgres/analytics",
    )
    .expect("fixed test key should redact");
    let other = keyed_redaction_digest(
        RedactionDomain::ProviderReference,
        other_context,
        b"cred://postgres/analytics",
    )
    .expect("other fixed test key should redact");

    assert_eq!(first, second);
    assert_ne!(first.digest, other.digest);
    assert_eq!(first.algorithm, BLAKE3_KEYED_256_ALGORITHM);
    assert_eq!(first.domain, RedactionDomain::ProviderReference.as_str());
    assert_eq!(first.key_id.as_deref(), Some("test-key-v1"));
    assert_eq!(first.digest, EXPECTED_KEYED_REDACTION_DIGEST);
}

#[test]
fn keyed_redaction_rejects_missing_key_and_public_fingerprints_remain_unkeyed() {
    let error = keyed_redaction_digest(
        RedactionDomain::ProviderReference,
        RedactionContext::missing(),
        b"cred://postgres/analytics",
    )
    .expect_err("sensitive redaction without key should fail closed");
    let public = fingerprint_canonical_bytes(FingerprintDomain::Artifact, CANONICAL_BYTES);

    assert_eq!(error, RedactionError::MissingKey);
    assert_eq!(public.algorithm, BLAKE3_256_ALGORITHM);
}
