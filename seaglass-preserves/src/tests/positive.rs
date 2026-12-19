use super::*;

#[test]
fn public_limit_error_fields_remain_source_compatible() {
    let errors = [
        PreservesError::InputLimit {
            actual: ERROR_ACTUAL_COUNT,
            limit: ERROR_LIMIT_COUNT,
        },
        PreservesError::OutputLimit {
            actual: ERROR_ACTUAL_COUNT,
            limit: ERROR_LIMIT_COUNT,
        },
        PreservesError::DepthLimit {
            actual: ERROR_ACTUAL_COUNT,
            limit: ERROR_LIMIT_COUNT,
        },
        PreservesError::CollectionLimit {
            actual: ERROR_ACTUAL_COUNT,
            limit: ERROR_LIMIT_COUNT,
        },
        PreservesError::AtomLimit {
            actual: ERROR_ACTUAL_COUNT,
            limit: ERROR_LIMIT_COUNT,
        },
        PreservesError::ValueLimit {
            actual: ERROR_ACTUAL_COUNT,
            limit: ERROR_LIMIT_COUNT,
        },
    ];

    for error in errors {
        match error {
            PreservesError::InputLimit {
                actual: actual_count,
                limit: maximum_count,
            }
            | PreservesError::OutputLimit {
                actual: actual_count,
                limit: maximum_count,
            }
            | PreservesError::DepthLimit {
                actual: actual_count,
                limit: maximum_count,
            }
            | PreservesError::CollectionLimit {
                actual: actual_count,
                limit: maximum_count,
            }
            | PreservesError::AtomLimit {
                actual: actual_count,
                limit: maximum_count,
            }
            | PreservesError::ValueLimit {
                actual: actual_count,
                limit: maximum_count,
            } => {
                assert_eq!(actual_count, ERROR_ACTUAL_COUNT);
                assert_eq!(maximum_count, ERROR_LIMIT_COUNT);
            }
            other => assert!(false, "unexpected Preserves error: {other:?}"),
        }
    }
}

// r[verify seaglass.kamacite_preserves.compatibility]
#[test]
fn legacy_packed_and_text_vectors_remain_identical() {
    let encoded = encode_preserves(&expected(), profile(), PreservesLimits::default())
        .expect("typed payload should encode");

    assert_eq!(packed_hex(&encoded.packed_bytes), LEGACY_PACKED_HEX);
    assert_eq!(encoded.text_projection, LEGACY_TEXT);
    assert_eq!(encoded.canonical_codec, crate::PRESERVES_CANONICAL_CODEC);
}

// r[verify seaglass.kamacite_preserves.compatibility]
#[test]
fn text_and_packed_roundtrip_share_canonical_bytes() {
    let encoded = encode_preserves(&expected(), profile(), PreservesLimits::default())
        .expect("typed payload should encode");
    let from_text: TestRecord = decode_preserves(
        encoded.text_projection.as_bytes(),
        PreservesSyntax::Text,
        profile(),
        PreservesLimits::default(),
    )
    .expect("text payload should decode");
    let from_packed: TestRecord = decode_preserves(
        &encoded.packed_bytes,
        PreservesSyntax::Packed,
        profile(),
        PreservesLimits::default(),
    )
    .expect("packed payload should decode");
    let canonical = canonicalize_preserves::<TestRecord>(
        encoded.text_projection.as_bytes(),
        PreservesSyntax::Text,
        profile(),
        PreservesLimits::default(),
    )
    .expect("text payload should canonicalize");

    assert_eq!(from_text, expected());
    assert_eq!(from_packed, expected());
    assert_eq!(canonical.packed_bytes, encoded.packed_bytes);
    assert_eq!(canonical.canonical_codec, crate::PRESERVES_CANONICAL_CODEC);
}

#[test]
fn structured_json_projection_roundtrips_text_and_packed_without_losing_values() {
    let expected = serde_json::json!({
        "name": "example",
        "empty": null,
        "nested": {"enabled": true, "values": [-2, 0.5, 18446744073709551615_u64]},
        "items": [false, "ok", null]
    });
    let encoded = crate::encode_json_preserves(&expected, profile(), PreservesLimits::default())
        .expect("structured JSON should encode");

    for (input, syntax) in [
        (encoded.text_projection.as_bytes(), PreservesSyntax::Text),
        (encoded.packed_bytes.as_slice(), PreservesSyntax::Packed),
    ] {
        let decoded = crate::decode_json_preserves(
            input,
            syntax,
            profile(),
            PreservesLimits::default(),
        )
        .expect("JSON Preserves payload should decode");
        assert_eq!(decoded, expected);
        let canonical =
            crate::encode_json_preserves(&decoded, profile(), PreservesLimits::default())
                .expect("decoded JSON should retain its canonical representation");
        assert_eq!(canonical.packed_bytes, encoded.packed_bytes);
    }
}

#[test]
fn text_projection_escapes_raw_control_characters() {
    let value = serde_json::json!({"name": "N\u{0}\u{7}\u{1b}X"});
    let encoded = crate::encode_json_preserves(&value, profile(), PreservesLimits::default())
        .expect("control-bearing JSON should encode");

    assert!(
        !encoded
            .text_projection
            .chars()
            .any(|character| character.is_control() && character != '\n'),
        "a raw control character reached the text projection: {:?}",
        encoded.text_projection
    );
    assert!(
        encoded.text_projection.contains("\\u0000"),
        "{}",
        encoded.text_projection
    );

    let decoded = crate::decode_json_preserves(
        encoded.text_projection.as_bytes(),
        PreservesSyntax::Text,
        profile(),
        PreservesLimits::default(),
    )
    .expect("escaped text projection should decode");
    assert_eq!(decoded, value);
    let canonical = crate::encode_json_preserves(&decoded, profile(), PreservesLimits::default())
        .expect("decoded value should retain its canonical representation");
    assert_eq!(canonical.packed_bytes, encoded.packed_bytes);
}

#[test]
fn json_numeric_atoms_are_independent_of_serde_json_features() {
    let json = serde_json::json!({"count": 42});
    let typed = std::collections::BTreeMap::from([("count", 42_i64)]);
    let json_encoded =
        crate::encode_json_preserves(&json, profile(), PreservesLimits::default())
            .expect("JSON numeric projection should encode");
    let typed_encoded = encode_preserves(&typed, profile(), PreservesLimits::default())
        .expect("typed numeric map should encode");

    assert_eq!(json_encoded.packed_bytes, typed_encoded.packed_bytes);
}
