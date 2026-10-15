#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

// r[verify tigerstyle.pipeline-io-burndown.baseline]
// r[verify tigerstyle.pipeline-io-burndown.compatibility]
// r[verify tigerstyle.pipeline-io-burndown.local-replay-clean]
// r[verify tigerstyle.pipeline-io-burndown.workspace-verification]
const CREATED_AT: &str = "2026-04-25T00:00:00Z";
const LOG_LEVEL_INFO: &str = "info";
const TINY_PAYLOAD_LIMIT_BYTES: usize = 4;
const UNSUPPORTED_PIPELINE_PATH: &str = "pipeline.txt";
#[cfg(feature = "nickel-codec")]
const MISSING_IMPORT_NICKEL: &str = "import \"missing-pipeline-fragment.ncl\"";
#[cfg(feature = "nickel-codec")]
const MALFORMED_NICKEL: &str = "let =";
const INVALID_JSON: &str = "{not-json";
#[cfg(feature = "document-codec")]
const CORRUPT_AUTOMERGE_BYTES: &[u8] = b"not an automerge document";

fn sample_pipeline() -> seaglass_types::pipeline::Pipeline {
    seaglass_types::pipeline::Pipeline::from_durable_spec(&sample_pipeline_spec())
}

fn sample_pipeline_spec() -> seaglass_kernel::pipeline::PipelineSpec {
    let mut spec = seaglass_kernel::pipeline::PipelineSpec::new(CREATED_AT.to_string());
    spec.execution.log_level = LOG_LEVEL_INFO.to_string();
    spec
}

fn assert_same_durable_metadata(
    actual: &seaglass_types::pipeline::Pipeline,
    expected: &seaglass_types::pipeline::Pipeline,
) {
    assert_eq!(actual.version, expected.version);
    assert_eq!(actual.metadata, expected.metadata);
    assert_eq!(actual.io, expected.io);
    assert_eq!(actual.execution, expected.execution);
    assert_eq!(actual.validation, expected.validation);
    assert_eq!(actual.pipeline, expected.pipeline);
}

#[test]
fn json_pipeline_spec_roundtrip_preserves_metadata() -> Result<(), Box<dyn std::error::Error>> {
    let spec = sample_pipeline_spec();
    let bytes = seaglass_pipeline_io::interchange::serialize_pipeline_spec_json(&spec)?;
    let restored = seaglass_pipeline_io::interchange::deserialize_pipeline_spec_json(
        &bytes,
        seaglass_pipeline_io::interchange::PipelineDeserializeLimits::standard(),
    )?;

    assert_eq!(restored, spec);
    Ok(())
}

#[test]
fn json_pipeline_roundtrip_preserves_durable_metadata() -> Result<(), Box<dyn std::error::Error>> {
    let pipeline = sample_pipeline();
    let bytes = seaglass_pipeline_io::interchange::serialize_pipeline(
        &pipeline,
        seaglass_pipeline_io::interchange::PipelineFormat::Json,
    )?;
    let restored = seaglass_pipeline_io::interchange::deserialize_pipeline(
        &bytes,
        seaglass_pipeline_io::interchange::PipelineFormat::Json,
    )?;

    assert_same_durable_metadata(&restored, &pipeline);
    assert_eq!(restored.durable_spec(), sample_pipeline_spec());
    Ok(())
}

#[cfg(feature = "document-codec")]
#[test]
fn seaglass_binary_pipeline_roundtrip_preserves_durable_metadata(
) -> Result<(), Box<dyn std::error::Error>> {
    let pipeline = sample_pipeline();
    let bytes = seaglass_pipeline_io::interchange::serialize_pipeline(
        &pipeline,
        seaglass_pipeline_io::interchange::PipelineFormat::SeaglassBinary,
    )?;
    let restored = seaglass_pipeline_io::interchange::deserialize_pipeline(
        &bytes,
        seaglass_pipeline_io::interchange::PipelineFormat::SeaglassBinary,
    )?;

    assert_same_durable_metadata(&restored, &pipeline);
    Ok(())
}

#[cfg(feature = "nickel-codec")]
#[test]
fn nickel_pipeline_roundtrip_preserves_durable_metadata() -> Result<(), Box<dyn std::error::Error>>
{
    let pipeline = sample_pipeline();
    let bytes = seaglass_pipeline_io::interchange::serialize_pipeline(
        &pipeline,
        seaglass_pipeline_io::interchange::PipelineFormat::Nickel,
    )?;
    let restored = seaglass_pipeline_io::interchange::deserialize_pipeline(
        &bytes,
        seaglass_pipeline_io::interchange::PipelineFormat::Nickel,
    )?;

    assert_same_durable_metadata(&restored, &pipeline);
    Ok(())
}

#[cfg(feature = "nickel-codec")]
#[test]
fn malformed_nickel_returns_error() {
    let result = seaglass_pipeline_io::interchange::nickel_to_pipeline(MALFORMED_NICKEL);

    assert!(result.is_err());
}

#[cfg(feature = "document-codec")]
#[test]
fn corrupt_automerge_bytes_return_error() {
    let result = seaglass_pipeline_io::interchange::deserialize_pipeline(
        CORRUPT_AUTOMERGE_BYTES,
        seaglass_pipeline_io::interchange::PipelineFormat::SeaglassBinary,
    );

    assert!(result.is_err());
}

#[test]
fn invalid_json_returns_error() {
    let result = seaglass_pipeline_io::interchange::deserialize_pipeline_str(
        INVALID_JSON,
        seaglass_pipeline_io::interchange::PipelineFormat::Json,
    );

    assert!(result.is_err());
}

#[test]
fn invalid_json_spec_returns_error() {
    let result =
        seaglass_pipeline_io::interchange::deserialize_pipeline_spec_json_str(INVALID_JSON);

    assert!(result.is_err());
}

#[test]
fn oversized_json_spec_returns_error_before_parse() {
    let result = seaglass_pipeline_io::interchange::deserialize_pipeline_spec_json(
        br#"{"version":"1"}"#,
        seaglass_pipeline_io::interchange::PipelineDeserializeLimits {
            max_payload_bytes: TINY_PAYLOAD_LIMIT_BYTES,
            ..seaglass_pipeline_io::interchange::PipelineDeserializeLimits::standard()
        },
    );

    assert!(result.is_err());
}

#[test]
fn unsupported_pipeline_extension_returns_none() {
    let result = seaglass_pipeline_io::interchange::PipelineFormat::from_extension(
        UNSUPPORTED_PIPELINE_PATH,
    );

    assert_eq!(result, None);
}

#[cfg(feature = "nickel-codec")]
#[test]
fn missing_nickel_import_returns_error() {
    let result = seaglass_pipeline_io::interchange::nickel_to_pipeline(MISSING_IMPORT_NICKEL);

    assert!(result.is_err());
}
