use super::*;

#[test]
fn json_pipeline_spec_deserialize_rejects_malformed_payload() {
    let error = deserialize_pipeline_spec_json_str(INVALID_JSON_TEXT)
        .expect_err("malformed JSON should fail closed");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains(JSON_DESERIALIZATION_FAILURE))
    );
}

#[test]
fn json_pipeline_spec_deserialize_rejects_invalid_utf8() {
    let error =
        deserialize_pipeline_spec_json(INVALID_UTF8_BYTES, PipelineDeserializeLimits::default())
            .expect_err("invalid UTF-8 should fail closed");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains("not valid UTF-8"))
    );
}

#[test]
fn preserves_pipeline_spec_roundtrips_text_and_binary() {
    let spec = sample_pipeline_spec();
    let encoded =
        serialize_pipeline_spec_preserves(&spec).expect("PipelineSpec should encode as Preserves");
    let text = deserialize_pipeline_spec_preserves(
        encoded.text_projection.as_bytes(),
        seaglass_preserves::PreservesSyntax::Text,
        PipelineDeserializeLimits::default(),
    )
    .expect("Preserves text should decode");
    let binary = deserialize_pipeline_spec_preserves(
        &encoded.packed_bytes,
        seaglass_preserves::PreservesSyntax::Packed,
        PipelineDeserializeLimits::default(),
    )
    .expect("Preserves binary should decode");

    assert_eq!(text, spec);
    assert_eq!(binary, spec);
}

#[test]
fn preserves_pipeline_decode_rejects_malformed_missing_and_wrong_version_payloads() {
    let malformed = deserialize_pipeline_spec_preserves(
        b"<seaglass-preserves-envelope-v1",
        seaglass_preserves::PreservesSyntax::Text,
        PipelineDeserializeLimits::default(),
    );
    let missing_fields = seaglass_preserves::encode_preserves(
        &serde_json::json!({"version": "1"}),
        preserves_pipeline_profile(),
        seaglass_preserves::PreservesLimits::standard(),
    )
    .expect("negative fixture should encode");
    let missing = deserialize_pipeline_spec_preserves(
        &missing_fields.packed_bytes,
        seaglass_preserves::PreservesSyntax::Packed,
        PipelineDeserializeLimits::default(),
    );
    let wrong_version = seaglass_preserves::encode_preserves(
        &sample_pipeline_spec(),
        seaglass_preserves::PreservesProfile {
            schema_version: UNSUPPORTED_PRESERVES_SCHEMA_VERSION,
            kind: PRESERVES_PIPELINE_KIND,
        },
        seaglass_preserves::PreservesLimits::standard(),
    )
    .expect("wrong-version fixture should encode");
    let version = deserialize_pipeline_spec_preserves(
        &wrong_version.packed_bytes,
        seaglass_preserves::PreservesSyntax::Packed,
        PipelineDeserializeLimits::default(),
    );

    assert!(matches!(
        malformed,
        Err(PipelineFormatError::DataLoading(_))
    ));
    assert!(matches!(missing, Err(PipelineFormatError::DataLoading(_))));
    assert!(
        matches!(version, Err(PipelineFormatError::DataLoading(message)) if message.contains("schema version"))
    );
}

#[test]
fn preserves_pipeline_decode_rejects_oversized_payload_before_parse() {
    let encoded = serialize_pipeline_spec_preserves(&sample_pipeline_spec())
        .expect("PipelineSpec should encode as Preserves");
    let error = deserialize_pipeline_spec_preserves(
        &encoded.packed_bytes,
        seaglass_preserves::PreservesSyntax::Packed,
        PipelineDeserializeLimits {
            max_payload_bytes: TINY_PAYLOAD_LIMIT_BYTES,
            ..PipelineDeserializeLimits::default()
        },
    )
    .expect_err("oversized Preserves input should fail");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains("payload"))
    );
}

#[test]
fn json_pipeline_spec_deserialize_rejects_oversized_payload_before_parse() {
    let result = deserialize_pipeline_spec_json(
        br#"{"version":"1"}"#,
        PipelineDeserializeLimits {
            max_payload_bytes: TINY_PAYLOAD_LIMIT_BYTES,
            ..PipelineDeserializeLimits::default()
        },
    );
    let expected_limit = format!("limit is {TINY_PAYLOAD_LIMIT_BYTES} bytes");

    match result {
        Err(PipelineFormatError::DataLoading(message)) => {
            assert!(message.contains("payload"));
            assert!(message.contains(&expected_limit));
        }
        other => panic!("expected payload budget error, got {other:?}"),
    }
}
