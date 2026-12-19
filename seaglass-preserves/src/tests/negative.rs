use super::*;

#[test]
fn wrong_schema_and_kind_fail_closed() {
    let encoded = encode_preserves(&expected(), profile(), PreservesLimits::default())
        .expect("typed payload should encode");
    let wrong_schema = decode_preserves::<TestRecord>(
        &encoded.packed_bytes,
        PreservesSyntax::Packed,
        PreservesProfile {
            schema_version: OTHER_SCHEMA_VERSION,
            kind: TEST_KIND,
        },
        PreservesLimits::default(),
    );
    let wrong_kind = decode_preserves::<TestRecord>(
        &encoded.packed_bytes,
        PreservesSyntax::Packed,
        PreservesProfile {
            schema_version: TEST_SCHEMA_VERSION,
            kind: OTHER_KIND,
        },
        PreservesLimits::default(),
    );

    assert!(matches!(
        wrong_schema,
        Err(PreservesError::UnsupportedSchemaVersion { .. })
    ));
    assert!(matches!(
        wrong_kind,
        Err(PreservesError::UnsupportedKind { .. })
    ));
}

#[test]
fn json_projection_rejects_non_json_records_after_profile_check() {
    let encoded = encode_preserves(&expected(), profile(), PreservesLimits::default())
        .expect("record fixture should encode");
    let wrong_version = crate::decode_json_preserves(
        &encoded.packed_bytes,
        PreservesSyntax::Packed,
        PreservesProfile {
            schema_version: OTHER_SCHEMA_VERSION,
            kind: TEST_KIND,
        },
        PreservesLimits::default(),
    );
    let unsupported_payload = crate::decode_json_preserves(
        &encoded.packed_bytes,
        PreservesSyntax::Packed,
        profile(),
        PreservesLimits::default(),
    );

    assert!(matches!(
        wrong_version,
        Err(PreservesError::UnsupportedSchemaVersion { .. })
    ));
    assert!(matches!(
        unsupported_payload,
        Err(PreservesError::TypedDecode(_))
    ));
}

#[test]
fn json_projection_rejects_invalid_tagged_number() {
    let input = br#"<seaglass-preserves-envelope-v1 "seaglass.test.v1" "test-record" {"n": <'$serde_json::private::Number' "NaN">}>"#;
    let error = crate::decode_json_preserves(
        input,
        PreservesSyntax::Text,
        profile(),
        PreservesLimits::default(),
    );

    assert!(matches!(error, Err(PreservesError::TypedDecode(_))));
}

#[test]
fn json_projection_rejects_out_of_range_tagged_integer() {
    let input = br#"<seaglass-preserves-envelope-v1 "seaglass.test.v1" "test-record" {"n": <'$serde_json::private::Number' "18446744073709551616">}>"#;
    let error = crate::decode_json_preserves(
        input,
        PreservesSyntax::Text,
        profile(),
        PreservesLimits::default(),
    );

    assert!(matches!(error, Err(PreservesError::TypedDecode(_))));
}

#[test]
fn malformed_trailing_and_json_fallback_inputs_are_rejected() {
    let malformed = decode_preserves::<TestRecord>(
        b"<seaglass-preserves-envelope-v1",
        PreservesSyntax::Text,
        profile(),
        PreservesLimits::default(),
    );
    let trailing = decode_preserves::<TestRecord>(
        b"<seaglass-preserves-envelope-v1 \"seaglass.test.v1\" \"test-record\" <TestRecord \"alpha\" [1 2]>> extra",
        PreservesSyntax::Text,
        profile(),
        PreservesLimits::default(),
    );
    let json = decode_preserves::<TestRecord>(
        br#"{"schema_version":"seaglass.test.v1"}"#,
        PreservesSyntax::Text,
        profile(),
        PreservesLimits::default(),
    );

    assert!(matches!(malformed, Err(PreservesError::Malformed(_))));
    assert!(matches!(trailing, Err(PreservesError::Malformed(_))));
    assert!(matches!(json, Err(PreservesError::UnsupportedRoot { .. })));
}

#[test]
fn explicit_input_depth_and_collection_limits_are_enforced() {
    let encoded = encode_preserves(&expected(), profile(), PreservesLimits::default())
        .expect("typed payload should encode");
    let input = decode_preserves::<TestRecord>(
        encoded.text_projection.as_bytes(),
        PreservesSyntax::Text,
        profile(),
        PreservesLimits {
            max_input_bytes: SMALL_INPUT_LIMIT,
            ..PreservesLimits::default()
        },
    );
    let depth = decode_preserves::<TestRecord>(
        encoded.text_projection.as_bytes(),
        PreservesSyntax::Text,
        profile(),
        PreservesLimits {
            max_depth: SHALLOW_DEPTH_LIMIT,
            ..PreservesLimits::default()
        },
    );
    let collection = decode_preserves::<TestRecord>(
        encoded.text_projection.as_bytes(),
        PreservesSyntax::Text,
        profile(),
        PreservesLimits {
            max_collection_items: SMALL_COLLECTION_LIMIT,
            ..PreservesLimits::default()
        },
    );

    assert!(matches!(input, Err(PreservesError::InputLimit { .. })));
    assert!(matches!(depth, Err(PreservesError::DepthLimit { .. })));
    assert!(matches!(
        collection,
        Err(PreservesError::CollectionLimit { .. })
    ));
}

#[test]
fn empty_profiles_and_zero_limits_are_rejected() {
    let encoded = encode_preserves(&expected(), profile(), PreservesLimits::default())
        .expect("typed payload should encode");
    let empty_profile = PreservesProfile {
        schema_version: "",
        kind: TEST_KIND,
    };
    let zero_limits = PreservesLimits {
        max_values: 0,
        ..PreservesLimits::default()
    };

    let encode_empty = encode_preserves(&expected(), empty_profile, PreservesLimits::default());
    let decode_empty = decode_preserves::<TestRecord>(
        &encoded.packed_bytes,
        PreservesSyntax::Packed,
        empty_profile,
        PreservesLimits::default(),
    );
    let canonicalize_zero = canonicalize_preserves::<TestRecord>(
        &encoded.packed_bytes,
        PreservesSyntax::Packed,
        profile(),
        zero_limits,
    );

    assert_eq!(
        encode_empty.err(),
        Some(PreservesError::InvalidProfile("schema_version"))
    );
    assert_eq!(
        decode_empty.err(),
        Some(PreservesError::InvalidProfile("schema_version"))
    );
    assert_eq!(
        canonicalize_zero.err(),
        Some(PreservesError::InvalidPolicy("max_values"))
    );
}

// r[verify seaglass.kamacite_preserves.compatibility]
#[test]
fn noncanonical_packed_input_fails_closed() {
    let encoded = encode_preserves(&expected(), profile(), PreservesLimits::default())
        .expect("typed payload should encode");
    let noncanonical = noncanonical_packed(encoded.packed_bytes);

    let result = decode_preserves::<TestRecord>(
        &noncanonical,
        PreservesSyntax::Packed,
        profile(),
        PreservesLimits::default(),
    );

    assert_eq!(result.err(), Some(PreservesError::NonCanonicalPacked));
}
