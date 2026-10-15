use super::*;

#[cfg(feature = "document-codec")]
#[test]
fn sg_roundtrip() {
    let pipeline = seaglass_types::pipeline::Pipeline::default();
    let bytes = serialize_pipeline(&pipeline, PipelineFormat::SeaglassBinary).expect("serialize");
    let restored =
        deserialize_pipeline(&bytes, PipelineFormat::SeaglassBinary).expect("deserialize");
    assert_eq!(pipeline.pipeline.len(), restored.pipeline.len());
}

#[test]
fn sg_serialize_uses_document_codec_boundary() {
    let pipeline = seaglass_types::pipeline::Pipeline::default();
    let codec = FakeDocumentCodec::ok();

    let bytes =
        serialize_pipeline_with_document_codec(&pipeline, PipelineFormat::SeaglassBinary, &codec)
            .expect("fake codec should encode");

    assert_eq!(bytes, FAKE_CODEC_BYTES);
}

#[test]
fn sg_deserialize_uses_document_codec_boundary() {
    let codec = FakeDocumentCodec::ok();

    let restored = deserialize_pipeline_with_limits_and_document_codec(
        FAKE_CODEC_BYTES,
        PipelineFormat::SeaglassBinary,
        PipelineDeserializeLimits::default(),
        &codec,
    )
    .expect("fake codec should decode");

    assert_eq!(
        restored.pipeline.len(),
        seaglass_types::pipeline::Pipeline::default().pipeline.len()
    );
}

#[test]
fn sg_deserialize_reports_document_codec_failure() {
    let codec = FakeDocumentCodec::failing();

    let error = deserialize_pipeline_with_limits_and_document_codec(
        FAKE_CODEC_BYTES,
        PipelineFormat::SeaglassBinary,
        PipelineDeserializeLimits::default(),
        &codec,
    )
    .expect_err("failing codec should reject bytes");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains(FAKE_CODEC_FAILURE))
    );
}

#[cfg(feature = "document-codec")]
#[test]
fn sg_deserialize_rejects_corrupt_document_bytes() {
    let error = deserialize_pipeline(CORRUPT_DOCUMENT_BYTES, PipelineFormat::SeaglassBinary)
        .expect_err("corrupt binary document should fail");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains("Automerge"))
    );
}

#[test]
fn nickel_serialize_uses_codec_boundary() {
    let pipeline = seaglass_types::pipeline::Pipeline::default();
    let document_codec = FakeDocumentCodec::ok();
    let nickel_codec = FakeNickelCodec::ok();

    let bytes = serialize_pipeline_with_codecs(
        &pipeline,
        PipelineFormat::Nickel,
        PipelineCodecSet::new(&document_codec, &nickel_codec),
    )
    .expect("fake Nickel codec should encode");

    assert_eq!(bytes, FAKE_NICKEL_TEXT.as_bytes());
}

#[test]
fn nickel_deserialize_uses_codec_boundary() {
    let document_codec = FakeDocumentCodec::ok();
    let nickel_codec = FakeNickelCodec::ok();

    let restored = deserialize_pipeline_with_limits_and_codecs(
        FAKE_NICKEL_TEXT.as_bytes(),
        PipelineFormat::Nickel,
        PipelineDeserializeLimits::default(),
        PipelineCodecSet::new(&document_codec, &nickel_codec),
    )
    .expect("fake Nickel codec should decode");

    assert_eq!(
        restored.pipeline.len(),
        seaglass_types::pipeline::Pipeline::default().pipeline.len()
    );
}

#[test]
fn nickel_deserialize_reports_codec_failure() {
    let document_codec = FakeDocumentCodec::ok();
    let nickel_codec = FakeNickelCodec::failing();

    let error = deserialize_pipeline_with_limits_and_codecs(
        FAKE_NICKEL_TEXT.as_bytes(),
        PipelineFormat::Nickel,
        PipelineDeserializeLimits::default(),
        PipelineCodecSet::new(&document_codec, &nickel_codec),
    )
    .expect_err("failing Nickel codec should reject text");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains(FAKE_NICKEL_FAILURE))
    );
}

#[test]
fn nickel_serialize_reports_missing_codec() {
    let pipeline = seaglass_types::pipeline::Pipeline::default();
    let document_codec = FakeDocumentCodec::ok();

    let error = serialize_pipeline_with_codecs(
        &pipeline,
        PipelineFormat::Nickel,
        PipelineCodecSet::without_nickel_codec(&document_codec),
    )
    .expect_err("missing Nickel codec should fail closed");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains(MISSING_NICKEL_CODEC_ERROR))
    );
}

#[cfg(not(feature = "nickel-codec"))]
#[test]
fn default_nickel_serialize_reports_uninstalled_adapter() {
    let pipeline = seaglass_types::pipeline::Pipeline::default();

    let error = serialize_pipeline(&pipeline, PipelineFormat::Nickel)
        .expect_err("default Nickel adapter should be absent");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains(MISSING_NICKEL_CODEC_ERROR))
    );
}

#[cfg(not(feature = "nickel-codec"))]
#[test]
fn default_nickel_deserialize_reports_uninstalled_adapter() {
    let error = deserialize_pipeline(FAKE_NICKEL_TEXT.as_bytes(), PipelineFormat::Nickel)
        .expect_err("default Nickel adapter should be absent");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains(MISSING_NICKEL_CODEC_ERROR))
    );
}

#[cfg(not(feature = "nickel-codec"))]
#[test]
fn default_pipeline_to_nickel_reports_uninstalled_adapter() {
    let pipeline = seaglass_types::pipeline::Pipeline::default();

    let error = pipeline_to_nickel(&pipeline).expect_err("default Nickel adapter should be absent");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains(MISSING_NICKEL_CODEC_ERROR))
    );
}

#[test]
fn sg_deserialize_reports_missing_document_codec() {
    let nickel_codec = FakeNickelCodec::ok();

    let error = deserialize_pipeline_with_limits_and_codecs(
        FAKE_CODEC_BYTES,
        PipelineFormat::SeaglassBinary,
        PipelineDeserializeLimits::default(),
        PipelineCodecSet::without_document_codec(&nickel_codec),
    )
    .expect_err("missing document codec should fail closed");

    assert!(
        matches!(error, PipelineFormatError::DataLoading(message) if message.contains("document codec"))
    );
}

struct FakeDocumentCodec {
    should_fail: bool,
}

impl FakeDocumentCodec {
    fn ok() -> Self {
        Self { should_fail: false }
    }

    fn failing() -> Self {
        Self { should_fail: true }
    }
}

struct FakeNickelCodec {
    should_fail: bool,
}

impl FakeNickelCodec {
    fn ok() -> Self {
        Self { should_fail: false }
    }

    fn failing() -> Self {
        Self { should_fail: true }
    }
}

impl PipelineNickelCodec for FakeNickelCodec {
    fn encode(
        &self,
        _pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<String, PipelineFormatError> {
        if self.should_fail {
            return Err(PipelineFormatError::DataLoading(
                FAKE_NICKEL_FAILURE.to_string(),
            ));
        }
        Ok(FAKE_NICKEL_TEXT.to_string())
    }

    fn encode_styled(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<String, PipelineFormatError> {
        self.encode(pipeline)
    }

    fn decode(
        &self,
        _text: &str,
    ) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
        if self.should_fail {
            return Err(PipelineFormatError::DataLoading(
                FAKE_NICKEL_FAILURE.to_string(),
            ));
        }
        Ok(seaglass_types::pipeline::Pipeline::default())
    }
}

impl PipelineDocumentCodec for FakeDocumentCodec {
    fn encode(
        &self,
        _pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<Vec<u8>, PipelineFormatError> {
        if self.should_fail {
            return Err(PipelineFormatError::DataLoading(
                FAKE_CODEC_FAILURE.to_string(),
            ));
        }
        Ok(FAKE_CODEC_BYTES.to_vec())
    }

    fn decode(
        &self,
        _bytes: &[u8],
        _limits: PipelineDocumentCodecLimits,
    ) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
        if self.should_fail {
            return Err(PipelineFormatError::DataLoading(
                FAKE_CODEC_FAILURE.to_string(),
            ));
        }
        Ok(seaglass_types::pipeline::Pipeline::default())
    }
}
