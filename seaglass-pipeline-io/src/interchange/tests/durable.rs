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
    let mut spec = sample_pipeline_spec();
    spec.metadata.name = "roundtrip metadata".to_string();
    spec.metadata.tags = vec!["durable".to_string()];
    spec.io.input = seaglass_kernel::pipeline::InputEndpoint::Provider(
        seaglass_kernel::pipeline::ProviderEndpointSpec::new(seaglass_kernel::pipeline::ProviderEndpointRequest { provider: "local".to_string(), endpoint: "source".to_string(), params: Default::default() }).unwrap(),
    );
    spec.io.json_row_pointer = Some("/rows".to_string());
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
fn public_durable_codecs_reject_inline_endpoint_credentials_on_import() {

    let uri_secret = "postgres://user:password@host/db";
    for (endpoint_name, params, secret) in [
        ("source", std::collections::BTreeMap::from([("dsn".to_string(), uri_secret.to_string())]), uri_secret),
        ("database", std::collections::BTreeMap::from([("dsn_ref".to_string(), uri_secret.to_string())]), uri_secret),
        ("database", std::collections::BTreeMap::from([("dsn_ref".to_string(), "violet-anvil".to_string())]), "violet-anvil"),
        (uri_secret, std::collections::BTreeMap::new(), uri_secret),
    ] {
        let spec = sample_pipeline_spec();
        let mut projection = serde_json::to_value(&spec).unwrap();
        projection["io"].as_object_mut().unwrap().remove("input_files");
        projection["io"]["source_endpoint"] = serde_json::json!({
            "provider": "plugin:warehouse", "endpoint": endpoint_name, "params": params,
        });
        let json = serde_json::to_vec(&projection).unwrap();
        let preserves = seaglass_preserves::encode_json_preserves(
            &projection,
            preserves_pipeline_profile(),
            seaglass_preserves::PreservesLimits::standard(),
        ).unwrap();
        for error in [
            deserialize_pipeline_spec_json(&json, PipelineDeserializeLimits::default())
                .expect_err("JSON import must reject"),
            deserialize_pipeline_spec_preserves(
                &preserves.packed_bytes,
                seaglass_preserves::PreservesSyntax::Packed,
                PipelineDeserializeLimits::default(),
            ).expect_err("Preserves binary import must reject"),
            deserialize_pipeline_spec_preserves(
                preserves.text_projection.as_bytes(),
                seaglass_preserves::PreservesSyntax::Text,
                PipelineDeserializeLimits::default(),
            ).expect_err("Preserves text import must reject"),
        ] {
            assert!(error.to_string().contains("credential"));
            assert!(!error.to_string().contains(secret));
        }
        for (format, bytes) in [
            (PipelineFormat::Json, json.as_slice()),
            (PipelineFormat::PreservesText, preserves.text_projection.as_bytes()),
            (PipelineFormat::PreservesBinary, preserves.packed_bytes.as_slice()),
        ] {
            let error = deserialize_pipeline(bytes, format).expect_err("public import must reject credential");
            assert!(error.to_string().contains("credential"));
            assert!(!error.to_string().contains(secret));
        }
    }
}

#[test]
fn public_json_codec_rejects_encoded_and_header_style_keys_with_redacted_error() {
    let secret = "violet-anvil";
    for (key, value) in [
        ("X-API-Key", secret),
        ("dsn_ref", "https://host/path?pa%73sword=violet-anvil"),
    ] {
        let spec = sample_pipeline_spec();
        let mut projection = serde_json::to_value(&spec).unwrap();
        projection["io"].as_object_mut().unwrap().remove("input_files");
        projection["io"]["source_endpoint"] = serde_json::json!({
            "provider": "plugin:warehouse", "endpoint": "incoming",
            "params": std::collections::BTreeMap::from([(key.to_string(), value.to_string())]),
        });
        let bytes = serde_json::to_vec(&projection).expect("construct untrusted JSON payload");

        {
            let error = deserialize_pipeline_spec_json(&bytes, PipelineDeserializeLimits::default())
                .expect_err("JSON import must reject credential");
            assert!(error.to_string().contains("credential"), "{error}");
            assert!(!error.to_string().contains(secret), "{error}");
        }
    }
}

#[test]
fn public_durable_codecs_roundtrip_opaque_endpoint_references() {
    let mut spec = sample_pipeline_spec();
    spec.io.input = seaglass_kernel::pipeline::InputEndpoint::Provider(
        seaglass_kernel::pipeline::ProviderEndpointSpec::new(seaglass_kernel::pipeline::ProviderEndpointRequest { provider: "plugin:warehouse".to_string(), endpoint: "incoming".to_string(), params: std::collections::BTreeMap::from([
            ("dsn_ref".to_string(), "cred://postgres/source".to_string()),
            ("partition".to_string(), "today".to_string()),
        ]) }).unwrap(),
    );
    let pipeline = seaglass_types::pipeline::Pipeline::from_durable_spec(&spec).unwrap();
    for format in [PipelineFormat::Json, PipelineFormat::PreservesText, PipelineFormat::PreservesBinary, PipelineFormat::SeaglassBinary] {
        let encoded = serialize_pipeline(&pipeline, format).unwrap();
        let decoded = deserialize_pipeline(&encoded, format).unwrap();
        assert_eq!(decoded.io.input, pipeline.io.input);
    }
}

#[test]
fn preserves_pipeline_decode_rejects_malformed_missing_and_wrong_version_payloads() {
    let malformed = deserialize_pipeline_spec_preserves(
        b"<seaglass-preserves-envelope-v1",
        seaglass_preserves::PreservesSyntax::Text,
        PipelineDeserializeLimits::default(),
    );
    let missing_fields = seaglass_preserves::encode_preserves(
        &serde_json::json!({"io": {"source_endpoint": {"provider": "local"}}}),
        preserves_pipeline_profile(),
        seaglass_preserves::PreservesLimits::standard(),
    )
    .expect("missing endpoint fixture should encode");
    let missing = deserialize_pipeline_spec_preserves(
        &missing_fields.packed_bytes,
        seaglass_preserves::PreservesSyntax::Packed,
        PipelineDeserializeLimits::default(),
    );
    // A legacy positional record is not a JSON dictionary, so the schema error
    // must be reported before attempting to project this payload.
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
        Err(PipelineFormatError::DataLoading(message))
            if message.contains("Preserves pipeline codec failed")
    ));
    assert!(matches!(
        missing,
        Err(PipelineFormatError::DataLoading(message))
            if message.contains(JSON_DESERIALIZATION_FAILURE)
                && message.contains("missing field `endpoint`")
    ));
    assert!(
        matches!(version, Err(PipelineFormatError::DataLoading(message))
            if message.contains("schema version")
                && message.contains(UNSUPPORTED_PRESERVES_SCHEMA_VERSION)
                && message.contains(PRESERVES_PIPELINE_SCHEMA_VERSION))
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

#[test]
fn ignored_json_keys_name_misspelled_fields_by_path() {
    let text = r#"{
        "version": "0.1.0",
        "pipline": [],
        "pipeline": [{
            "id": "n1", "name": "N", "input_source": "original",
            "transformation": [],
            "transformations": [{"type": "Trim", "column": "name", "description": "d",
                                 "order": 0, "enable": false}]
        }]
    }"#;

    let ignored = ignored_pipeline_json_keys(text).expect("the document parses");

    assert_eq!(
        ignored,
        [
            "pipline",
            "pipeline.0.transformation",
            "pipeline.0.transformations.0.enable"
        ]
    );
}

#[test]
fn ignored_json_keys_are_empty_for_a_serialized_pipeline() {
    let bytes = serialize_pipeline_spec_json(&sample_pipeline_spec()).expect("spec serializes");
    let text = std::str::from_utf8(&bytes).expect("serialized JSON is UTF-8");

    assert_eq!(ignored_pipeline_json_keys(text).expect("the document parses"), Vec::<String>::new());
}

#[test]
fn ignored_json_keys_report_malformed_json_as_an_error() {
    assert!(ignored_pipeline_json_keys(INVALID_JSON_TEXT).is_err());
    assert!(ignored_pipeline_json_keys(r#"{"version": "0.1.0"} trailing"#).is_err());
}

#[test]
fn a_transformation_without_order_names_the_json_field() {
    // A hand-written JSON pipeline that used the Nickel field `index` failed with only
    // "missing field `order`".
    let text = r#"{
        "version": "0.1.0",
        "pipeline": [{
            "id": "n1", "name": "N", "input_source": "original",
            "transformations": [{"type": "Trim", "column": "name", "description": "d",
                                 "index": 0}]
        }]
    }"#;

    let error = deserialize_pipeline_spec_json_str(text).expect_err("order is required");

    let message = error.to_string();
    assert!(message.contains("missing field `order`"), "{message}");
    assert!(
        message.contains("JSON pipelines order each transformation and validation with `order` (the Nickel field is `index`)"),
        "{message}"
    );
}

#[test]
fn json_pipeline_spec_errors_name_the_object_they_are_in() {
    let text = r#"{ "version": "0.1.0", "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
      "pipeline": [ { "id": "n1", "name": "N", "input_source": "original",
        "transformations": [ { "type": "UpperCase", "params": {}, "enabled": true, "order": 0 } ] } ] }"#;
    let error = deserialize_pipeline_spec_json_str(text).expect_err("a transformation without `column` fails");
    let PipelineFormatError::DataLoading(message) = error else { panic!("expected a data loading error") };
    assert!(message.contains("missing field `column`"), "{message}");
    assert!(message.ends_with("(in `pipeline[0].transformations[0]`)"), "{message}");
}
