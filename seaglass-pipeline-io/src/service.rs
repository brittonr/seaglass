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
        let loaded = if import_paths.is_empty() {
            seaglass_config_nickel::evaluate_pipeline_file(path)
        } else {
            seaglass_config_nickel::evaluate_pipeline_file_with_paths(path, import_paths)
        };
        let mut pipeline: seaglass_types::pipeline::Pipeline =
            loaded.map_err(|error| PipelineFileLoadError::Load {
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
        PipelineFileLoadError::Load {
            path: path.to_path_buf(),
            reason: format!("Data loading failed: {error}"),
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
        pipeline.io.input_files = vec!["input-not-on-disk.csv".to_string()];
        pipeline.io.output_file = Some("output-not-created.csv".to_string());
        let bytes = crate::interchange::serialize_pipeline(
            &pipeline,
            crate::interchange::PipelineFormat::Json,
        )
        .expect("serialize pipeline");
        std::fs::write(&path, bytes).expect("write pipeline fixture");

        let loaded = load_pipeline_file(&path, &[]).expect("load without runtime validation");

        assert_eq!(loaded.io.input_files, pipeline.io.input_files);
        assert_eq!(loaded.io.output_file, pipeline.io.output_file);
        assert!(!dir.path().join("output-not-created.csv").exists());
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
