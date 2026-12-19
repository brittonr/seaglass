//! Pipeline I/O service wrappers over durable interchange.
//!
//! This crate owns format-aware pipeline text and byte conversion. Browser
//! downloads and platform-specific file pickers remain in shell crates.

/// Errors that can occur during pipeline I/O operations.
#[derive(thiserror::Error, Debug)]
pub enum PipelineIoError {
    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Deserialization error: {0}")]
    Deserialization(String),

    #[error("Web API error: {0}")]
    WebApi(String),

    #[error("File I/O error: {0}")]
    FileIO(String),

    #[error("Common error: {0}")]
    Common(#[from] seaglass_types::common_errors::CommonError),
}

impl From<PipelineIoError> for seaglass_types::common_errors::CommonError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new pipeline I/O errors must fail compilation until their stable common-error mapping is defined"
        )
    )]
    fn from(error: PipelineIoError) -> Self {
        match error {
            PipelineIoError::Serialization(message) => {
                Self::Serialization(format!("Serialization: {message}"))
            }
            PipelineIoError::Deserialization(message) => {
                Self::Serialization(format!("Deserialization: {message}"))
            }
            PipelineIoError::WebApi(message) => {
                Self::Service(seaglass_types::common_errors::ServiceError::Unavailable(
                    format!("Web API error: {message}"),
                ))
            }
            PipelineIoError::FileIO(message) => Self::File(format!("Read error: {message}")),
            PipelineIoError::Common(common_error) => common_error,
        }
    }
}

/// Serialize a pipeline to a string in the given text format.
///
/// Only valid for text-based formats (Nickel, JSON).
pub fn pipeline_to_string(
    pipeline: &seaglass_types::pipeline::Pipeline,
    format: crate::interchange::PipelineFormat,
) -> Result<String, PipelineIoError> {
    debug_assert!(
        !format.is_binary(),
        "pipeline_to_string called with binary format"
    );
    let bytes = crate::interchange::serialize_pipeline(pipeline, format)
        .map_err(|error| PipelineIoError::Serialization(error.to_string()))?;
    String::from_utf8(bytes).map_err(|error| {
        PipelineIoError::Serialization(format!("Output was not valid UTF-8: {error}"))
    })
}

/// Serialize a pipeline to bytes in the given format.
///
/// Works for all formats including binary (SeaglassBinary).
pub fn pipeline_to_bytes(
    pipeline: &seaglass_types::pipeline::Pipeline,
    format: crate::interchange::PipelineFormat,
) -> Result<Vec<u8>, PipelineIoError> {
    crate::interchange::serialize_pipeline(pipeline, format)
        .map_err(|error| PipelineIoError::Serialization(error.to_string()))
}

/// Deserialize a pipeline from a text string.
///
/// Only valid for text-based formats. For binary, use `pipeline_from_bytes`.
pub fn pipeline_from_str(
    text: &str,
    format: crate::interchange::PipelineFormat,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineIoError> {
    crate::interchange::deserialize_pipeline_str(text, format)
        .map_err(|error| PipelineIoError::Deserialization(error.to_string()))
}

/// Deserialize a pipeline from bytes, for any format.
pub fn pipeline_from_bytes(
    bytes: &[u8],
    format: crate::interchange::PipelineFormat,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineIoError> {
    crate::interchange::deserialize_pipeline(bytes, format)
        .map_err(|error| PipelineIoError::Deserialization(error.to_string()))
}

/// Export a pipeline to Nickel format.
pub fn pipeline_to_nickel(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Result<String, PipelineIoError> {
    pipeline_to_string(pipeline, crate::interchange::PipelineFormat::Nickel)
}

/// Import a pipeline from Nickel format.
pub fn pipeline_from_nickel(
    nickel_source: &str,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineIoError> {
    pipeline_from_str(nickel_source, crate::interchange::PipelineFormat::Nickel)
}

/// File-loading failures retain their source and phase for runtime callers.
#[cfg(feature = "nickel-codec")]
#[derive(Debug, thiserror::Error)]
pub enum PipelineFileLoadError {
    #[error("pipeline path '{path}' is not valid UTF-8")]
    NonUtf8Path { path: std::path::PathBuf },
    #[error("unsupported pipeline file extension for '{path}'. Expected .ncl, .json, .sg, .pr, or .prb")]
    UnsupportedFormat { path: std::path::PathBuf },
    #[error("failed to read pipeline file '{path}': {source}")]
    Read {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to load pipeline file '{path}': {reason}")]
    Load {
        path: std::path::PathBuf,
        reason: String,
    },
}

/// Load an authored pipeline without execution validation or I/O overrides.
///
/// Nickel import directories apply only to `.ncl`; serialized formats are
/// decoded through the same durable interchange codec as in-memory callers.
#[cfg(feature = "nickel-codec")]
pub fn load_pipeline_file(
    path: &std::path::Path,
    import_paths: &[std::path::PathBuf],
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFileLoadError> {
    use crate::interchange::PipelineFormat;

    let path_text = path.to_str().ok_or_else(|| PipelineFileLoadError::NonUtf8Path {
        path: path.to_path_buf(),
    })?;
    let format = PipelineFormat::from_extension(path_text).ok_or_else(|| {
        PipelineFileLoadError::UnsupportedFormat {
            path: path.to_path_buf(),
        }
    })?;

    if format == PipelineFormat::Nickel {
        let source = std::fs::read_to_string(path).map_err(|source| PipelineFileLoadError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        let source = source.strip_prefix('\u{feff}').unwrap_or(&source);
        let mut pipeline: seaglass_types::pipeline::Pipeline =
            seaglass_config_nickel::evaluate_pipeline_strict_source_at_path(
                source,
                path,
                import_paths,
            )
            .map_err(|error| PipelineFileLoadError::Load {
                path: path.to_path_buf(),
                reason: error.to_string(),
            })?;
        pipeline.force_rebuild_index();
        return Ok(pipeline);
    }

    let bytes = std::fs::read(path).map_err(|source| PipelineFileLoadError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    crate::interchange::deserialize_pipeline(&bytes, format).map_err(|error| {
        // `PipelineFormatError` names its own failure class (`Data loading failed: ...` or
        // `Invalid durable pipeline field: ...`), so prefixing it again printed
        // "Data loading failed: Data loading failed: ...".
        PipelineFileLoadError::Load {
            path: path.to_path_buf(),
            reason: error.to_string(),
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineDownloadRequest<'a> {
    pub filename: &'a str,
    pub content: &'a str,
}

pub trait PipelineDownloadAdapter {
    fn download_text(&self, request: PipelineDownloadRequest<'_>) -> Result<(), PipelineIoError>;
}

pub fn export_pipeline_with_download_adapter<A: PipelineDownloadAdapter>(
    pipeline: &seaglass_types::pipeline::Pipeline,
    filename: &str,
    adapter: &A,
) -> Result<(), PipelineIoError> {
    let nickel_content = pipeline_to_nickel(pipeline)?;
    adapter.download_text(PipelineDownloadRequest {
        filename,
        content: &nickel_content,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVALID_JSON: &str = "{this is not valid JSON";
    const INVALID_UTF8_BYTES: &[u8] = &[0xff, 0xfe, 0xfd];
    const DOWNLOAD_FILENAME: &str = "pipeline.ncl";
    #[cfg(feature = "nickel-codec")]
    const DOWNLOAD_FAILURE: &str = "download denied";

    #[test]
    fn json_string_roundtrip_preserves_pipeline() -> Result<(), String> {
        let pipeline = seaglass_types::pipeline::Pipeline::new();

        let serialized = pipeline_to_string(&pipeline, crate::interchange::PipelineFormat::Json)
            .map_err(|error| error.to_string())?;
        let deserialized = pipeline_from_str(&serialized, crate::interchange::PipelineFormat::Json)
            .map_err(|error| error.to_string())?;

        assert_eq!(deserialized.pipeline.len(), pipeline.pipeline.len());
        assert_eq!(deserialized.file_loaded, pipeline.file_loaded);
        Ok(())
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn file_loader_preserves_raw_pipeline_settings_without_execution_validation() {
        let dir = tempfile::tempdir().expect("temporary pipeline directory");
        let path = dir.path().join("pipeline.json");
        let mut pipeline = seaglass_types::pipeline::Pipeline::new();
        pipeline.io.input = seaglass_types::pipeline::InputEndpoint::Files(vec![
            "input-not-on-disk.csv".to_string(),
        ]);
        pipeline.io.output =
            seaglass_types::pipeline::OutputEndpoint::File("output-not-created.csv".to_string());
        let bytes = crate::interchange::serialize_pipeline(
            &pipeline,
            crate::interchange::PipelineFormat::Json,
        )
        .expect("serialize pipeline");
        std::fs::write(&path, bytes).expect("write pipeline fixture");

        let loaded = load_pipeline_file(&path, &[]).expect("load without runtime validation");

        assert_eq!(loaded.io.input, pipeline.io.input);
        assert_eq!(loaded.io.output, pipeline.io.output);
        assert!(!dir.path().join("output-not-created.csv").exists());
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn authored_nickel_imports_reject_unmodeled_fields_across_text_bytes_and_files() {
        let bad = r#"{ version = "0.1.0", pipeline = [
            { id = "node-a", name = "A", legacy_field = "silently lost before" }
        ] }"#;
        let format = crate::interchange::PipelineFormat::Nickel;
        let text_error = pipeline_from_str(bad, format)
            .expect_err("text import must reject unknown node fields");
        let bytes_error = pipeline_from_bytes(bad.as_bytes(), format)
            .expect_err("byte import must reject unknown node fields");
        let temp = tempfile::tempdir().expect("isolated pipeline file");
        let path = temp.path().join("authored.ncl");
        std::fs::write(&path, bad).expect("write authored source");
        let file_error = load_pipeline_file(&path, &[])
            .expect_err("file import must reject unknown node fields");
        for error in [
            text_error.to_string(),
            bytes_error.to_string(),
            file_error.to_string(),
        ] {
            assert!(error.contains("legacy_field"), "{error}");
        }
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn authored_nickel_imports_preserve_metadata_and_parquet_options() {
        let valid = r#"{
          version = "0.1.0",
          metadata = { name = "Authored", version = "9.8.7" },
          io = { output_format = "parquet", parquet_options = { compression = "uncompressed" } },
          pipeline = [{ id = "node-a", name = "A" }],
        }"#;
        let pipeline = pipeline_from_nickel(valid).expect("valid authored Nickel should project");
        assert_eq!(pipeline.metadata.name, "Authored");
        assert_eq!(pipeline.metadata.version, "9.8.7");
        assert_eq!(
            pipeline
                .io
                .parquet_options
                .expect("authored parquet options")
                .compression,
            seaglass_types::pipeline::config::ParquetCompression::Uncompressed
        );
        for bad in [
            r#"{ version = "0.1.0", io = { parquet_options = { compression = "gzip" } }, pipeline = [] }"#,
            r#"{ version = "0.1.0", io = { parquet_options = { magic = 1 } }, pipeline = [] }"#,
        ] {
            let error =
                pipeline_from_nickel(bad).expect_err("unsupported Parquet option must fail");
            assert!(error.to_string().contains("parquet_options"), "{error}");
        }
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn nickel_exports_roundtrip_absent_optionals_and_default_metadata() {
        use crate::interchange::PipelineNickelCodec;

        let empty = seaglass_types::pipeline::Pipeline::new();
        let source = pipeline_to_nickel(&empty).expect("serialize default pipeline to Nickel");
        let restored = pipeline_from_nickel(&source)
            .expect("default pipeline should satisfy authored contract");
        assert_eq!(restored.metadata, empty.metadata);

        let authored = pipeline_from_nickel(
            r#"{
          version = "0.1.0",
          metadata = { name = "Roundtrip", version = "9.8.7" },
          io = { output_format = "parquet", parquet_options = { compression = "snappy" } },
          pipeline = [{ id = "node-a", name = "A" }],
        }"#,
        )
        .expect("valid authored pipeline");
        let codec = crate::configuration::NickelPipelineCodec;
        for encoded in [
            codec.encode(&authored).expect("encode plain Nickel"),
            codec
                .encode_styled(&authored)
                .expect("encode styled Nickel"),
        ] {
            let decoded = pipeline_from_nickel(&encoded)
                .unwrap_or_else(|error| panic!("Nickel export must reimport: {error}\n{encoded}"));
            assert_eq!(decoded.durable_spec(), authored.durable_spec());
        }
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn nickel_exports_escape_raw_control_characters() {
        use crate::interchange::PipelineNickelCodec;

        let mut pipeline = pipeline_from_nickel(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A" }] }"#,
        )
        .expect("valid minimal pipeline");
        pipeline.pipeline[0].name = "N\u{0}\u{7}\u{1b}\t\r\nX".to_string();
        let codec = crate::configuration::NickelPipelineCodec;

        for encoded in [
            codec.encode(&pipeline).expect("encode plain Nickel"),
            codec
                .encode_styled(&pipeline)
                .expect("encode styled Nickel"),
        ] {
            let raw_controls: Vec<u32> = encoded
                .chars()
                .filter(|character| character.is_control() && *character != '\n')
                .map(u32::from)
                .collect();
            assert!(
                raw_controls.is_empty(),
                "raw controls {raw_controls:?} reached the export: {encoded:?}"
            );
            let restored = pipeline_from_nickel(&encoded)
                .unwrap_or_else(|error| panic!("control-escaped Nickel must reload: {error}"));
            assert_eq!(restored.pipeline[0].name, pipeline.pipeline[0].name);
        }
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn nickel_exports_canonical_input_sources_and_enforces_unmatched_graph() {
        use crate::interchange::PipelineNickelCodec;
        use seaglass_types::pipeline::InputSource;

        let mut pipeline = pipeline_from_nickel(
            r#"{
          version = "0.1.0",
          pipeline = [
            { id = "node-root", name = "Root", transformations = [
              { "type" = "ConditionalSplit", column = "*", description = "Split adults",
                index = 0, params = { where_clause = "age >= 18" } }
            ] },
            { id = "node-file", name = "File", input_source = "file" },
            { id = "node-child", name = "Child", input_source = "node-root" },
            { id = "node-unmatched", name = "Unmatched", input_source = "node-root:unmatched" },
            { id = "node-join-original", name = "Join Original", input_source = "node-child",
              join_source = "original", transformations = [
                { "type" = "Join", column = "*", description = "Cross join", index = 0,
                  params = { join_type = "cross" } }
              ] },
            { id = "node-join-file", name = "Join File", input_source = "node-child",
              join_source = "file", transformations = [
                { "type" = "Join", column = "*", description = "Cross join", index = 0,
                  params = { join_type = "cross" } }
              ] },
            { id = "node-join-node", name = "Join Node", input_source = "node-child",
              join_source = "node-file", transformations = [
                { "type" = "Join", column = "*", description = "Cross join", index = 0,
                  params = { join_type = "cross" } }
              ] },
            { id = "node-join-unmatched", name = "Join Unmatched", input_source = "node-file",
              join_source = "node-root:unmatched", transformations = [
                { "type" = "Join", column = "*", description = "Cross join", index = 0,
                  params = { join_type = "cross" } }
              ] },
          ],
        }"#,
        )
        .expect("authored dependency and split sources should load");
        assert_eq!(pipeline.pipeline[0].input_source, InputSource::Original);
        assert_eq!(pipeline.pipeline[1].input_source, InputSource::File);
        assert_eq!(
            pipeline.pipeline[2].input_source,
            InputSource::Node("node-root".try_into().expect("valid fixture ID"))
        );
        assert_eq!(
            pipeline.pipeline[3].input_source,
            InputSource::NodeUnmatched("node-root".try_into().expect("valid fixture ID"))
        );
        assert_eq!(
            pipeline.pipeline[4].join_source,
            Some(InputSource::Original)
        );
        assert_eq!(pipeline.pipeline[5].join_source, Some(InputSource::File));
        assert_eq!(
            pipeline.pipeline[6].join_source,
            Some(InputSource::Node(
                "node-file".try_into().expect("valid fixture ID")
            ))
        );
        assert_eq!(
            pipeline.pipeline[7].join_source,
            Some(InputSource::NodeUnmatched(
                "node-root".try_into().expect("valid fixture ID")
            ))
        );

        let codec = crate::configuration::NickelPipelineCodec;
        for encoded in [
            codec
                .encode(&pipeline)
                .expect("encode plain source references"),
            codec
                .encode_styled(&pipeline)
                .expect("encode styled source references"),
        ] {
            let restored = pipeline_from_nickel(&encoded).unwrap_or_else(|error| {
                panic!("canonical sources must reimport: {error}\n{encoded}")
            });
            assert_eq!(restored.durable_spec(), pipeline.durable_spec());
        }
        let encoded = codec
            .encode_styled(&pipeline)
            .expect("encode browser export");
        let bytes_restored = pipeline_from_bytes(
            encoded.as_bytes(),
            crate::interchange::PipelineFormat::Nickel,
        )
        .expect("browser byte import must preserve authored references");
        assert_eq!(bytes_restored.durable_spec(), pipeline.durable_spec());
        let temp = tempfile::tempdir().expect("isolated authored file");
        let file = temp.path().join("with-sources.ncl");
        std::fs::write(&file, &encoded).expect("write exported pipeline");
        let file_restored =
            load_pipeline_file(&file, &[]).expect("authored file import must preserve references");
        assert_eq!(file_restored.durable_spec(), pipeline.durable_spec());

        pipeline.pipeline[0].transformations.clear();
        let invalid = codec
            .encode(&pipeline)
            .expect("export authored-invalid typed graph");
        let error = pipeline_from_nickel(&invalid)
            .expect_err("unmatched dependency without split must fail strict import");
        assert!(error.to_string().contains("ConditionalSplit"), "{error}");
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn nickel_typed_sources_roundtrip_reserved_ids_and_reject_unknown_tags() {
        use crate::interchange::PipelineNickelCodec;
        use seaglass_types::pipeline::InputSource;

        let authored = r#"{
          version = "0.1.0",
          pipeline = [
            { id = "original", name = "Reserved original", transformations = [
                { "type" = "ConditionalSplit", column = "*", description = "Split",
                  index = 0, params = { where_clause = "age >= 18" } }
            ] },
            { id = "file", name = "Reserved file", input_source = { Node = "original" } },
            { id = "join", name = "Join", input_source = { NodeUnmatched = "original" },
              join_source = { Node = "file" }, transformations = [
                { "type" = "Join", column = "*", description = "Cross join", index = 0,
                  params = { join_type = "cross" } }
            ] },
          ],
        }"#;
        let pipeline =
            pipeline_from_nickel(authored).expect("tagged reserved references are unambiguous");
        assert_eq!(
            pipeline.pipeline[1].input_source,
            InputSource::Node("original".try_into().expect("valid fixture ID"))
        );
        assert_eq!(
            pipeline.pipeline[2].input_source,
            InputSource::NodeUnmatched("original".try_into().expect("valid fixture ID"))
        );
        assert_eq!(
            pipeline.pipeline[2].join_source,
            Some(InputSource::Node(
                "file".try_into().expect("valid fixture ID")
            ))
        );
        let codec = crate::configuration::NickelPipelineCodec;
        for encoded in [
            codec.encode(&pipeline).unwrap(),
            codec.encode_styled(&pipeline).unwrap(),
        ] {
            let restored = pipeline_from_nickel(&encoded).unwrap_or_else(|error| {
                panic!("tagged Nickel export should reload: {error}\n{encoded}")
            });
            assert_eq!(restored.durable_spec(), pipeline.durable_spec());
        }
        for bad in [
            authored.replace("Node = \"original\"", "Unknown = \"original\""),
            authored.replace("Node = \"original\"", "Node = \"\""),
            authored.replace(
                "Node = \"original\"",
                "Node = \"original\", File = \"file\"",
            ),
        ] {
            assert!(
                pipeline_from_nickel(&bad).is_err(),
                "invalid tagged input must fail: {bad}"
            );
        }
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn nickel_exports_empty_optional_row_operation_columns_without_accepting_authored_empties() {
        let mut pipeline = pipeline_from_nickel(
            r#"{
          version = "0.1.0",
          pipeline = [
            { id = "node-source", name = "Source" },
            { id = "node-join", name = "Join", input_source = "node-source",
              join_source = "file", transformations = [
                { "type" = "Join", column = "*", description = "Cross join",
                  index = 0, params = { join_type = "cross" } }
              ], validations = [
                { name = "check", error_message = "row failed", index = 0 }
              ] },
          ],
        }"#,
        )
        .expect("authored Join and validation should load");
        pipeline.pipeline[1].transformations[0].column.clear();
        pipeline.pipeline[1].validations[0].column = Some(String::new());
        let encoded = pipeline_to_nickel(&pipeline).expect("export row operation without column");
        let restored = pipeline_from_nickel(&encoded).unwrap_or_else(|error| {
            panic!("row operation export must reimport: {error}\n{encoded}")
        });
        assert_eq!(restored.pipeline[1].transformations[0].column, "");
        assert_eq!(restored.pipeline[1].validations[0].column, None);
        assert_eq!(
            restored.pipeline[1].join_source,
            pipeline.pipeline[1].join_source
        );

        let authored_empty = r#"{
          version = "0.1.0",
          pipeline = [{ id = "node-source", name = "Source", transformations = [
            { "type" = "Join", column = "", description = "invalid",
              index = 0, params = { join_type = "cross" } }
          ] }],
        }"#;
        let error = pipeline_from_nickel(authored_empty)
            .expect_err("an explicitly empty authored column must still fail strict validation");
        assert!(error.to_string().contains("column"), "{error}");
    }

    #[test]
    fn json_string_deserialize_reports_malformed_input() {
        let error = pipeline_from_str(INVALID_JSON, crate::interchange::PipelineFormat::Json)
            .expect_err("invalid JSON should fail deserialization");

        assert!(matches!(error, PipelineIoError::Deserialization(_)));
    }

    #[test]
    fn json_bytes_deserialize_reports_invalid_utf8() {
        let error =
            pipeline_from_bytes(INVALID_UTF8_BYTES, crate::interchange::PipelineFormat::Json)
                .expect_err("invalid UTF-8 should fail deserialization");

        assert!(matches!(error, PipelineIoError::Deserialization(_)));
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn export_pipeline_with_download_adapter_sends_serialized_content() -> Result<(), String> {
        let pipeline = seaglass_types::pipeline::Pipeline::new();
        let adapter = RecordingDownloadAdapter::default();

        export_pipeline_with_download_adapter(&pipeline, DOWNLOAD_FILENAME, &adapter)
            .map_err(|error| error.to_string())?;

        let request = adapter
            .last_request
            .borrow()
            .clone()
            .ok_or_else(|| "download adapter was not called".to_string())?;
        assert_eq!(request.filename, DOWNLOAD_FILENAME);
        assert!(!request.content.is_empty());
        Ok(())
    }

    #[cfg(feature = "nickel-codec")]
    #[test]
    fn export_pipeline_with_download_adapter_surfaces_adapter_failure() {
        let pipeline = seaglass_types::pipeline::Pipeline::new();
        let adapter = FailingDownloadAdapter;

        let error = export_pipeline_with_download_adapter(&pipeline, DOWNLOAD_FILENAME, &adapter)
            .expect_err("failing adapter should fail export");

        assert!(
            matches!(error, PipelineIoError::WebApi(message) if message.contains(DOWNLOAD_FAILURE))
        );
    }

    #[cfg(not(feature = "nickel-codec"))]
    #[test]
    fn export_pipeline_with_download_adapter_reports_missing_nickel_before_adapter() {
        let pipeline = seaglass_types::pipeline::Pipeline::new();
        let adapter = RecordingDownloadAdapter::default();

        let error = export_pipeline_with_download_adapter(&pipeline, DOWNLOAD_FILENAME, &adapter)
            .expect_err("missing Nickel adapter should fail export before download");

        assert!(
            matches!(error, PipelineIoError::Serialization(message) if message.contains("Nickel codec"))
        );
        assert!(adapter.last_request.borrow().is_none());
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct RecordedDownload {
        filename: String,
        content: String,
    }

    #[derive(Default)]
    struct RecordingDownloadAdapter {
        last_request: std::cell::RefCell<Option<RecordedDownload>>,
    }

    impl PipelineDownloadAdapter for RecordingDownloadAdapter {
        fn download_text(
            &self,
            request: PipelineDownloadRequest<'_>,
        ) -> Result<(), PipelineIoError> {
            self.last_request.replace(Some(RecordedDownload {
                filename: request.filename.to_string(),
                content: request.content.to_string(),
            }));
            Ok(())
        }
    }

    #[cfg(feature = "nickel-codec")]
    struct FailingDownloadAdapter;

    #[cfg(feature = "nickel-codec")]
    impl PipelineDownloadAdapter for FailingDownloadAdapter {
        fn download_text(
            &self,
            _request: PipelineDownloadRequest<'_>,
        ) -> Result<(), PipelineIoError> {
            Err(PipelineIoError::WebApi(DOWNLOAD_FAILURE.to_string()))
        }
    }
}
