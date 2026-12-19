use super::*;

#[test]
fn from_extension_ncl() {
    assert_eq!(
        PipelineFormat::from_extension("pipeline.ncl"),
        Some(PipelineFormat::Nickel)
    );
}

#[test]
fn from_extension_json() {
    assert_eq!(
        PipelineFormat::from_extension("pipeline.json"),
        Some(PipelineFormat::Json)
    );
}

#[test]
fn from_extension_sg() {
    assert_eq!(
        PipelineFormat::from_extension("pipeline.sg"),
        Some(PipelineFormat::SeaglassBinary)
    );
}

#[test]
fn preserves_extensions_and_media_types_are_explicit() {
    assert_eq!(
        PipelineFormat::from_extension("pipeline.pr"),
        Some(PipelineFormat::PreservesText)
    );
    assert_eq!(
        PipelineFormat::from_extension("pipeline.prb"),
        Some(PipelineFormat::PreservesBinary)
    );
    assert_eq!(
        PipelineFormat::PreservesText.media_type(),
        seaglass_preserves::PRESERVES_TEXT_MEDIA_TYPE
    );
    assert_eq!(
        PipelineFormat::PreservesBinary.media_type(),
        seaglass_preserves::PRESERVES_PACKED_MEDIA_TYPE
    );
}

#[test]
fn from_extension_case_insensitive() {
    assert_eq!(
        PipelineFormat::from_extension("pipeline.NCL"),
        Some(PipelineFormat::Nickel)
    );
    assert_eq!(
        PipelineFormat::from_extension("pipeline.Json"),
        Some(PipelineFormat::Json)
    );
}

#[test]
fn from_extension_unknown() {
    assert_eq!(PipelineFormat::from_extension("pipeline.toml"), None);
    assert_eq!(PipelineFormat::from_extension("pipeline.xml"), None);
}

#[test]
fn from_extension_does_not_infer_a_format_from_extensionless_names() {
    for path in [
        "json",
        "./json",
        "/tmp/json",
        "catalog.json/schema",
        ".json",
        "catalog/.json",
        "pipeline.",
    ] {
        assert_eq!(PipelineFormat::from_extension(path), None, "{path}");
    }
    assert_eq!(
        PipelineFormat::from_extension("catalog.json/.pipeline.JSON"),
        Some(PipelineFormat::Json)
    );
}

#[test]
fn extension_fact_detector_accepts_supported_codec_extension() {
    let detection = detect_pipeline_format_from_extension_request(PipelineFormatExtensionRequest {
        extension: "NCL",
    })
    .expect("Nickel extension should be supported");

    assert_eq!(detection.format, PipelineFormat::Nickel);
    assert_eq!(detection.normalized_extension, "ncl");
}

#[test]
fn extension_fact_detector_rejects_path_like_extension() {
    let error = detect_pipeline_format_from_extension_request(PipelineFormatExtensionRequest {
        extension: "fixtures/ncl",
    })
    .expect_err("extension facts must not be paths");

    assert_eq!(
        error,
        PipelineFormatDetectionError::InvalidExtension("fixtures/ncl".to_string())
    );
}

#[test]
fn extension_fact_detector_rejects_unsupported_extension() {
    let error = detect_pipeline_format_from_extension_request(PipelineFormatExtensionRequest {
        extension: "toml",
    })
    .expect_err("TOML is not a durable pipeline codec");

    assert_eq!(
        error,
        PipelineFormatDetectionError::UnsupportedExtension("toml".to_string())
    );
}

#[test]
fn format_dispatch_owner_detects_json_extension() {
    assert_eq!(
        crate::format_dispatch::PipelineFormat::from_extension("pipeline.json"),
        Some(crate::format_dispatch::PipelineFormat::Json)
    );
}

#[test]
fn format_dispatch_owner_rejects_unknown_extension() {
    assert_eq!(
        crate::format_dispatch::PipelineFormat::from_extension("pipeline.toml"),
        None
    );
}

#[test]
fn from_name_roundtrip() {
    for fmt in ALL_FORMATS {
        let name = fmt.extension();
        assert_eq!(PipelineFormat::from_name(name), Some(*fmt));
    }
}

#[test]
fn from_name_ignores_surrounding_whitespace() {
    assert_eq!(
        PipelineFormat::from_name(" JSON "),
        Some(PipelineFormat::Json)
    );
    assert_eq!(
        PipelineFormat::from_name("\tNCL\n"),
        Some(PipelineFormat::Nickel)
    );
}

#[test]
fn from_name_long_forms() {
    assert_eq!(
        PipelineFormat::from_name("nickel"),
        Some(PipelineFormat::Nickel)
    );
    assert_eq!(
        PipelineFormat::from_name("seaglass-binary"),
        Some(PipelineFormat::SeaglassBinary)
    );
}

#[test]
fn is_binary_classification() {
    assert!(!PipelineFormat::Nickel.is_binary());
    assert!(!PipelineFormat::Json.is_binary());
    assert!(PipelineFormat::SeaglassBinary.is_binary());
}

#[test]
fn json_roundtrip() {
    let pipeline = seaglass_types::pipeline::Pipeline::default();
    let bytes = serialize_pipeline(&pipeline, PipelineFormat::Json).expect("serialize");
    let restored = deserialize_pipeline(&bytes, PipelineFormat::Json).expect("deserialize");
    assert_eq!(pipeline.version, restored.version);
    assert_eq!(pipeline.pipeline.len(), restored.pipeline.len());
}

#[test]
fn json_pipeline_spec_roundtrip_preserves_durable_contract() {
    let spec = sample_pipeline_spec();

    let bytes = serialize_pipeline_spec_json(&spec).expect("spec JSON should serialize");
    let restored = deserialize_pipeline_spec_json(&bytes, PipelineDeserializeLimits::default())
        .expect("spec JSON should deserialize");

    assert_eq!(restored, spec);
}

#[test]
fn json_pipeline_compatibility_wrapper_uses_durable_spec_contract() {
    let spec = sample_pipeline_spec();
    let mut pipeline = seaglass_types::pipeline::Pipeline::from_durable_spec(&spec)
        .expect("valid durable spec should convert");
    pipeline.file_loaded = true;
    pipeline.selected_node_id = Some(SELECTED_NODE_ID.to_string());

    let bytes = serialize_pipeline(&pipeline, PipelineFormat::Json).expect("serialize");
    let restored_spec =
        deserialize_pipeline_spec_json(&bytes, PipelineDeserializeLimits::default())
            .expect("compatibility JSON should decode as durable spec");
    let restored_pipeline = deserialize_pipeline(&bytes, PipelineFormat::Json)
        .expect("compatibility JSON should decode as mutable pipeline");

    assert_eq!(restored_spec, spec);
    assert_eq!(restored_pipeline.durable_spec(), spec);
    assert!(!restored_pipeline.file_loaded);
    assert!(restored_pipeline.selected_node_id.is_none());
}
