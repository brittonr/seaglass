use super::*;

#[test]
fn json_deserialize_rejects_oversized_payload_before_parse() {
    let result = deserialize_pipeline_with_limits(
        br#"{"version":"1"}"#,
        PipelineFormat::Json,
        PipelineDeserializeLimits {
            max_payload_bytes: 4,
            ..PipelineDeserializeLimits::default()
        },
    );

    match result {
        Err(PipelineFormatError::DataLoading(message)) => {
            assert!(message.contains("payload"));
            assert!(message.contains("limit is 4 bytes"));
        }
        other => panic!("expected payload budget error, got {other:?}"),
    }
}

#[test]
fn json_deserialize_rejects_excessive_nesting_before_parse() {
    let result = deserialize_pipeline_with_limits(
        b"[[[[]]]]",
        PipelineFormat::Json,
        PipelineDeserializeLimits {
            max_text_nesting: 2,
            ..PipelineDeserializeLimits::default()
        },
    );

    match result {
        Err(PipelineFormatError::DataLoading(message)) => {
            assert!(message.contains("nesting depth"));
            assert!(message.contains("limit is 2"));
        }
        other => panic!("expected nesting budget error, got {other:?}"),
    }
}

#[test]
fn sg_deserialize_rejects_oversized_payload_before_automerge_load() {
    let result = deserialize_pipeline_with_limits(
        &[0_u8; 8],
        PipelineFormat::SeaglassBinary,
        PipelineDeserializeLimits {
            max_payload_bytes: 4,
            ..PipelineDeserializeLimits::default()
        },
    );

    match result {
        Err(PipelineFormatError::DataLoading(message)) => {
            assert!(message.contains("payload"));
            assert!(message.contains("limit is 4 bytes"));
        }
        other => panic!("expected payload budget error, got {other:?}"),
    }
}

#[test]
fn all_extensions_csv_contains_all() {
    let csv = PipelineFormat::all_extensions_csv();
    assert!(csv.contains(".ncl"));
    assert!(csv.contains(".json"));
    assert!(csv.contains(".sg"));
}

#[test]
fn display_format() {
    let s = format!("{}", PipelineFormat::Nickel);
    assert_eq!(s, "Nickel (.ncl)");
}
