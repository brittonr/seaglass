use super::*;

#[test]
fn framed_material_distinguishes_split_strings_and_option_markers() {
    let mut left = HashMaterialWriter::new(FingerprintDomain::NodeConfig);
    left.field_str("first", "ab").field_str("second", "c");

    let mut right = HashMaterialWriter::new(FingerprintDomain::NodeConfig);
    right.field_str("first", "a").field_str("second", "bc");

    let mut none = HashMaterialWriter::new(FingerprintDomain::NodeConfig);
    none.field_option_str("maybe", None);

    let mut empty = HashMaterialWriter::new(FingerprintDomain::NodeConfig);
    empty.field_option_str("maybe", Some(""));

    assert_ne!(left.finish().digest, right.finish().digest);
    assert_ne!(none.finish().digest, empty.finish().digest);
}

#[test]
fn framed_material_canonicalizes_map_order_and_keeps_sequence_order() {
    let mut first_map = HashMaterialWriter::new(FingerprintDomain::ProviderPlan);
    first_map.field_map_str("params", &[("b", "two"), ("a", "one")]);

    let mut second_map = HashMaterialWriter::new(FingerprintDomain::ProviderPlan);
    second_map.field_map_str("params", &[("a", "one"), ("b", "two")]);

    let mut sequence = HashMaterialWriter::new(FingerprintDomain::ProviderPlan);
    sequence.field_sequence_str("params", &["two", "one"]);

    let first_map_digest = first_map.finish().digest;
    let second_map_digest = second_map.finish().digest;
    let sequence_digest = sequence.finish().digest;

    assert_eq!(first_map_digest, second_map_digest);
    assert_ne!(second_map_digest, sequence_digest);
}

#[test]
fn dataframe_typed_columns_label_is_reported_and_accepted() {
    let mut writer = HashMaterialWriter::with_canonicalization(
        FingerprintDomain::DataFrame,
        DATAFRAME_TYPED_COLUMNS_CANONICALIZATION,
    );
    writer.field_bytes("dataframe.column.digest", &[0; blake3::OUT_LEN]);
    let fingerprint = writer.finish();

    assert_eq!(
        fingerprint.canonicalization,
        DATAFRAME_TYPED_COLUMNS_CANONICALIZATION
    );
    assert_eq!(
        validate_fingerprint_contract(
            &fingerprint,
            FingerprintDomain::DataFrame,
            DATAFRAME_TYPED_COLUMNS_CANONICALIZATION,
        ),
        Ok(())
    );
}

#[test]
fn legacy_u64_hint_derives_from_digest_prefix_and_rejects_bad_hex() {
    let fingerprint = fingerprint_canonical_bytes(FingerprintDomain::Artifact, CANONICAL_BYTES);
    let hint = legacy_u64_from_digest(&fingerprint).expect("full digest should derive hint");
    let direct = legacy_u64_from_digest_hex(&fingerprint.digest)
        .expect("full digest hex should derive hint");

    assert_eq!(hint, direct);
    assert!(matches!(
        legacy_u64_from_digest_hex("abcd"),
        Err(LegacyDigestError::DigestTooShort { .. })
    ));
    assert!(matches!(
        legacy_u64_from_digest_hex("zzzzzzzzzzzzzzzz"),
        Err(LegacyDigestError::InvalidHex { character }) if character == 'z'
    ));
}
