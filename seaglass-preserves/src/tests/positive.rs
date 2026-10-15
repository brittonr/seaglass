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
