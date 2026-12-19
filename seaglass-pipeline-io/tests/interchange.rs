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
        .expect("valid sample durable spec")
}

fn sample_pipeline_spec() -> seaglass_kernel::pipeline::PipelineSpec {
    let mut spec = seaglass_kernel::pipeline::PipelineSpec::new(CREATED_AT.to_string());
    spec.execution.log_level = LOG_LEVEL_INFO.to_string();
    spec.metadata.name = "Pipeline with authored metadata".to_string();
    spec.metadata.author = "Integration test".to_string();
    spec.metadata.tags = vec!["stable".to_string()];
    spec.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
    spec.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Json;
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

#[test]
fn json_roundtrip_preserves_rejected_rows_settings() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = sample_pipeline_spec();
    spec.validation.rejected_output = Some("rejects.csv".to_string());
    spec.validation.on_failure = seaglass_kernel::pipeline::ValidationFailureMode::Split;

    let bytes = seaglass_pipeline_io::interchange::serialize_pipeline_spec_json(&spec)?;
    let restored = seaglass_pipeline_io::interchange::deserialize_pipeline_spec_json(
        &bytes,
        seaglass_pipeline_io::interchange::PipelineDeserializeLimits::standard(),
    )?;

    assert_eq!(restored.validation.rejected_output.as_deref(), Some("rejects.csv"));
    assert_eq!(
        restored.validation.on_failure,
        seaglass_kernel::pipeline::ValidationFailureMode::Split
    );
    assert_eq!(restored, spec);
    Ok(())
}

#[cfg(feature = "nickel-codec")]
#[test]
fn nickel_export_and_reimport_preserve_rejected_rows_settings(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = sample_pipeline_spec();
    spec.validation.rejected_output = Some("rejects.csv".to_string());
    spec.validation.on_failure = seaglass_kernel::pipeline::ValidationFailureMode::Split;
    let pipeline = seaglass_types::pipeline::Pipeline::from_durable_spec(&spec)?;

    let exported = seaglass_pipeline_io::interchange::serialize_pipeline(
        &pipeline,
        seaglass_pipeline_io::interchange::PipelineFormat::Nickel,
    )?;
    let restored = seaglass_pipeline_io::interchange::deserialize_pipeline(
        &exported,
        seaglass_pipeline_io::interchange::PipelineFormat::Nickel,
    )?;

    assert_eq!(restored.validation, pipeline.validation);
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

#[cfg(feature = "document-codec")]
#[test]
fn seaglass_binary_import_rejects_forged_sink_credential_reference(
) -> Result<(), Box<dyn std::error::Error>> {
    use automerge::{ReadDoc, transaction::Transactable};
    use seaglass_pipeline_io::interchange::{PipelineFormat, deserialize_pipeline};

    let secret = "postgres://user:password@host/db";
    let mut document = seaglass_document::project::ProjectDocument::try_from_pipeline(
        &sample_pipeline(),
    )?;
    let clean_bytes = document.save();
    deserialize_pipeline(&clean_bytes, PipelineFormat::SeaglassBinary)?;

    let raw = document.raw_doc_for_corruption_fixture();
    let io = raw.get(automerge::ROOT, "io")?.expect("saved document has IO").1;
    let sink = raw.put_object(&io, "sink_endpoint", automerge::ObjType::Map)?;
    raw.put(&sink, "provider", "plugin:warehouse")?;
    raw.put(&sink, "endpoint", "outgoing")?;
    let params = raw.put_object(&sink, "params", automerge::ObjType::Map)?;
    raw.put(&params, "dsn_ref", secret)?;

    let error = deserialize_pipeline(&document.save(), PipelineFormat::SeaglassBinary)
        .expect_err("credential-bearing project document must not import");
    assert!(!error.to_string().contains(secret));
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

/// Validations as authored Nickel reports them after one export and re-import.
#[cfg(feature = "nickel-codec")]
fn reimported_validations(
    indices: &[u32],
    encode: fn(
        &seaglass_types::pipeline::Pipeline,
    ) -> Result<String, seaglass_pipeline_io::interchange::PipelineFormatError>,
) -> Result<Vec<(String, u32)>, Box<dyn std::error::Error>> {
    let mut pipeline = sample_pipeline();
    let mut node =
        seaglass_types::pipeline::Node::new("checks".try_into().expect("valid node id"), "Checks");
    node.validations = indices
        .iter()
        .enumerate()
        .map(|(position, index)| {
            seaglass_types::pipeline::Validation::new(
                &format!("rule-{position}"),
                "age >= 0",
                "failed",
            )
            .with_index(*index)
        })
        .collect();
    pipeline.pipeline.push(node);

    let text = encode(&pipeline)?;
    let restored = seaglass_pipeline_io::interchange::nickel_to_pipeline(&text)?;
    let node = restored
        .pipeline
        .first()
        .ok_or("the re-imported pipeline lost its node")?;
    Ok(node
        .validations
        .iter()
        .map(|rule| (rule.name.clone(), rule.index))
        .collect())
}

#[cfg(feature = "nickel-codec")]
#[test]
fn nickel_export_leaves_default_validation_indices_unwritten()
-> Result<(), Box<dyn std::error::Error>> {
    use seaglass_pipeline_io::interchange::{pipeline_to_nickel, pipeline_to_nickel_styled};

    for encode in [pipeline_to_nickel, pipeline_to_nickel_styled] {
        let rules = reimported_validations(&[0, 0, 0], encode)?;

        assert_eq!(
            rules,
            [
                ("rule-0".to_string(), 0),
                ("rule-1".to_string(), 0),
                ("rule-2".to_string(), 0)
            ],
            "rules authored without indices come back without indices"
        );
    }
    Ok(())
}

#[cfg(feature = "nickel-codec")]
#[test]
fn nickel_export_keeps_strictly_increasing_validation_indices()
-> Result<(), Box<dyn std::error::Error>> {
    let rules = reimported_validations(
        &[3, 8],
        seaglass_pipeline_io::interchange::pipeline_to_nickel,
    )?;

    assert_eq!(
        rules,
        [("rule-0".to_string(), 3), ("rule-1".to_string(), 8)]
    );
    Ok(())
}

#[cfg(feature = "nickel-codec")]
#[test]
fn nickel_export_numbers_lists_that_are_not_strictly_increasing_without_reordering_them()
-> Result<(), Box<dyn std::error::Error>> {
    for indices in [&[5, 9, 7][..], &[0, 0, 5], &[2, 2, 2]] {
        let rules = reimported_validations(
            indices,
            seaglass_pipeline_io::interchange::pipeline_to_nickel,
        )?;

        assert_eq!(
            rules,
            [
                ("rule-0".to_string(), 0),
                ("rule-1".to_string(), 1),
                ("rule-2".to_string(), 2)
            ],
            "{indices:?}: the executor runs validations in array order, so only the indices change"
        );
    }
    Ok(())
}

#[cfg(feature = "nickel-codec")]
#[test]
fn direct_nickel_helpers_reject_inline_credentials_and_preserve_opaque_references(
) -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_kernel::pipeline::ProviderEndpointSpec;
    use seaglass_pipeline_io::interchange::{
        NickelPipelineCodec, PipelineNickelCodec, nickel_to_pipeline, nickel_to_pipeline_with_codec,
        pipeline_to_nickel,
    };

    let secret = "postgres://user:password@host/db";
    let opaque_ref = "cred://warehouse/source";
    let codec = NickelPipelineCodec;
    let mut pipeline = sample_pipeline();
    pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Provider(
        ProviderEndpointSpec::new(seaglass_kernel::pipeline::ProviderEndpointRequest {
            provider: "plugin:warehouse".to_string(), endpoint: "incoming".to_string(),
            params: std::collections::BTreeMap::from([("dsn_ref".to_string(), opaque_ref.to_string())]),
        }).expect("opaque credential reference is valid"),
    );
    let safe_nickel = pipeline_to_nickel(&pipeline)?;
    let hostile_nickel = safe_nickel.replace(opaque_ref, secret);
    assert_ne!(hostile_nickel, safe_nickel, "fixture must contain the opaque reference");
    assert_eq!(nickel_to_pipeline(&safe_nickel)?.io.input, pipeline.io.input);
    for result in [
        nickel_to_pipeline(&hostile_nickel),
        nickel_to_pipeline_with_codec(&hostile_nickel, &codec),
        codec.decode(&hostile_nickel),
    ] {
        let error = result.expect_err("direct Nickel import must reject inline credentials");
        assert!(!error.to_string().contains(secret));
    }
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
fn invalid_durable_fields_fail_for_json_spec_and_wrapper_imports(
) -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_pipeline_io::interchange::{
        deserialize_pipeline, deserialize_pipeline_spec_json, deserialize_pipeline_spec_json_str,
        deserialize_pipeline_str, PipelineDeserializeLimits, PipelineFormat, PipelineFormatError,
    };
    use seaglass_types::parsed::ParseError;

    let baseline = sample_pipeline_spec();
    for (field, invalid) in [
        ("version", "not-a-version"),
        ("io.input_format", "unknown-input"),
        ("io.output_format", "unknown-output"),
    ] {
        let mut projection = serde_json::to_value(&baseline)?;
        let target = match field {
            "version" => &mut projection["version"],
            "io.input_format" => &mut projection["io"]["input_format"],
            "io.output_format" => &mut projection["io"]["output_format"],
            _ => unreachable!(),
        };
        *target = invalid.into();
        let text = serde_json::to_string(&projection)?;
        for error in [
            deserialize_pipeline_spec_json_str(&text).unwrap_err(),
            deserialize_pipeline_spec_json(text.as_bytes(), PipelineDeserializeLimits::standard())
                .unwrap_err(),
            deserialize_pipeline_str(&text, PipelineFormat::Json).unwrap_err(),
            deserialize_pipeline(text.as_bytes(), PipelineFormat::Json).unwrap_err(),
        ] {
            if field == "version" {
                assert!(matches!(&error, PipelineFormatError::InvalidDurableField(ParseError::InvalidFormat { field: "version", .. })), "{error}");
            } else {
                assert!(matches!(&error, PipelineFormatError::DataLoading(message) if message.contains("invalid file format")), "{error}");
            }
        }
    }
    Ok(())
}

#[test]
fn invalid_durable_fields_fail_for_preserves_imports(
) -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_pipeline_io::interchange::{
        deserialize_pipeline, deserialize_pipeline_spec_preserves,
        PipelineDeserializeLimits, PipelineFormat, PipelineFormatError,
    };

    let mut projection = serde_json::to_value(sample_pipeline_spec())?;
    projection["io"]["output_format"] = "not-a-format".into();
    let artifact = seaglass_preserves::encode_json_preserves(
        &projection,
        seaglass_preserves::PreservesProfile {
            schema_version: "seaglass.pipeline-spec.v2",
            kind: "pipeline-spec",
        },
        seaglass_preserves::PreservesLimits::standard(),
    )?;
    let limits = PipelineDeserializeLimits::standard();
    for (bytes, syntax, format) in [
        (artifact.text_projection.as_bytes(), seaglass_preserves::PreservesSyntax::Text, PipelineFormat::PreservesText),
        (artifact.packed_bytes.as_slice(), seaglass_preserves::PreservesSyntax::Packed, PipelineFormat::PreservesBinary),
    ] {
        for error in [
            deserialize_pipeline_spec_preserves(bytes, syntax, limits).unwrap_err(),
            deserialize_pipeline(bytes, format).unwrap_err(),
        ] {
            assert!(matches!(&error, PipelineFormatError::DataLoading(message) if message.contains("invalid file format")), "{error}");
        }
    }
    Ok(())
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
