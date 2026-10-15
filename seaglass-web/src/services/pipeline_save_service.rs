//! Imperative shell: pipeline file export and download.
//!
//! Uses `PipelineFormat` from the pipeline I/O owner as the single
//! source of truth for format handling. No local format enum — if a new
//! format is added to `PipelineFormat`, it's available here automatically.

use super::browser_platform::{
    download_bytes_with, BinaryDownloadSink, BrowserDownloadSink, DownloadError,
};
use seaglass_pipeline_io::pipeline_format::{
    serialize_pipeline as shared_serialize, PipelineFormat,
};
use seaglass_types::pipeline::Pipeline;
use thiserror::Error;

pub use seaglass_pipeline_io::pipeline_format::PipelineFormat as SaveFormat;

/// Errors from pipeline save operations.
#[derive(Error, Debug)]
pub enum SaveError {
    #[error("Serialization failed: {0}")]
    Serialization(String),

    #[error("Download failed: {0}")]
    Download(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PipelineDownload {
    filename: String,
    bytes: Vec<u8>,
}

/// Generate a timestamped filename for pipeline export.
///
/// Functional core: pure computation, no I/O.
fn generate_filename_at(format: PipelineFormat, filename_timestamp: &str) -> String {
    format!("pipeline_{}.{}", filename_timestamp, format.extension())
}

/// Prepare a pipeline download payload without performing platform I/O.
///
/// Functional core: deterministic for the supplied pipeline, format, and timestamp.
fn prepare_pipeline_download(
    pipeline: &Pipeline,
    format: PipelineFormat,
    filename_timestamp: &str,
) -> Result<PipelineDownload, SaveError> {
    let bytes =
        shared_serialize(pipeline, format).map_err(|e| SaveError::Serialization(e.to_string()))?;
    let filename = generate_filename_at(format, filename_timestamp);

    Ok(PipelineDownload { filename, bytes })
}

fn save_pipeline_with_sink(
    pipeline: &Pipeline,
    format: PipelineFormat,
    sink: &impl BinaryDownloadSink,
    filename_timestamp: &str,
) -> Result<PipelineDownload, SaveError> {
    let download = prepare_pipeline_download(pipeline, format, filename_timestamp)?;
    download_bytes_with(sink, &download.bytes, &download.filename).map_err(map_download_error)?;
    Ok(download)
}

fn map_download_error(error: DownloadError) -> SaveError {
    SaveError::Download(error.to_string())
}

/// Save a pipeline by serializing it and triggering a browser download.
///
/// Imperative shell: captures the timestamp and dispatches platform download I/O.
pub fn save_pipeline(pipeline: &Pipeline, format: PipelineFormat) -> Result<(), SaveError> {
    let filename_timestamp = crate::time::local_filename_timestamp();
    let download =
        save_pipeline_with_sink(pipeline, format, &BrowserDownloadSink, &filename_timestamp)?;

    tracing::info!(
        "Pipeline saved as {} ({} bytes)",
        download.filename,
        download.bytes.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const FIXED_FILENAME_TIMESTAMP: &str = "2026-06-23_120000";
    const EXPECTED_JSON_FILENAME: &str = "pipeline_2026-06-23_120000.json";
    const DOWNLOAD_ERROR_MESSAGE: &str = "download failed";

    #[test]
    fn save_format_extension() {
        assert_eq!(PipelineFormat::SeaglassBinary.extension(), "sg");
        assert_eq!(PipelineFormat::Nickel.extension(), "ncl");
        assert_eq!(PipelineFormat::Json.extension(), "json");
    }

    #[test]
    fn generate_filename_contains_extension() {
        let name = generate_filename_at(PipelineFormat::Json, FIXED_FILENAME_TIMESTAMP);
        assert_eq!(name, EXPECTED_JSON_FILENAME);
    }

    #[test]
    fn prepare_pipeline_download_uses_requested_format_and_timestamp() {
        use seaglass_pipeline_io::pipeline_format::deserialize_pipeline;
        let pipeline = Pipeline::default();

        let download =
            prepare_pipeline_download(&pipeline, PipelineFormat::Json, FIXED_FILENAME_TIMESTAMP)
                .expect("download payload should prepare");
        let _restored = deserialize_pipeline(&download.bytes, PipelineFormat::Json)
            .expect("serialized pipeline should roundtrip");

        assert_eq!(download.filename, EXPECTED_JSON_FILENAME);
    }

    #[test]
    fn save_pipeline_with_sink_downloads_binary_payload() {
        let sink = RecordingBinaryDownloadSink::default();

        let download = save_pipeline_with_sink(
            &Pipeline::default(),
            PipelineFormat::Json,
            &sink,
            FIXED_FILENAME_TIMESTAMP,
        )
        .expect("pipeline download should succeed");

        let expected_download = Some((download.filename.clone(), download.bytes.clone()));

        assert_eq!(download.filename, EXPECTED_JSON_FILENAME);
        assert_eq!(sink.last_download.borrow().clone(), expected_download);
    }

    #[test]
    fn save_pipeline_with_sink_surfaces_download_failures() {
        let sink = FailingBinaryDownloadSink;

        let error = save_pipeline_with_sink(
            &Pipeline::default(),
            PipelineFormat::Json,
            &sink,
            FIXED_FILENAME_TIMESTAMP,
        )
        .expect_err("failing sink should fail");

        assert!(matches!(
            error,
            SaveError::Download(message) if message.contains(DOWNLOAD_ERROR_MESSAGE)
        ));
    }

    #[test]
    fn serialize_json_roundtrips() {
        use seaglass_pipeline_io::pipeline_format::deserialize_pipeline;
        let pipeline = Pipeline::default();
        let bytes = shared_serialize(&pipeline, PipelineFormat::Json).unwrap();
        let _restored = deserialize_pipeline(&bytes, PipelineFormat::Json).unwrap();
    }

    #[test]
    fn deserialize_json_rejects_malformed_owner_payload() {
        let error = seaglass_pipeline_io::pipeline_format::deserialize_pipeline(
            b"not json",
            PipelineFormat::Json,
        )
        .expect_err("malformed JSON should fail through owner codec");

        assert!(error.to_string().contains("JSON deserialization failed"));
    }

    // Re-export alias works
    #[test]
    fn save_format_alias() {
        let _: SaveFormat = PipelineFormat::Nickel;
    }

    #[derive(Default)]
    struct RecordingBinaryDownloadSink {
        last_download: RefCell<Option<(String, Vec<u8>)>>,
    }

    impl BinaryDownloadSink for RecordingBinaryDownloadSink {
        fn download_bytes(&self, content: &[u8], filename: &str) -> Result<(), DownloadError> {
            self.last_download
                .borrow_mut()
                .replace((filename.to_string(), content.to_vec()));
            Ok(())
        }
    }

    struct FailingBinaryDownloadSink;

    impl BinaryDownloadSink for FailingBinaryDownloadSink {
        fn download_bytes(&self, _content: &[u8], _filename: &str) -> Result<(), DownloadError> {
            Err(DownloadError::FileSystemError(
                DOWNLOAD_ERROR_MESSAGE.to_string(),
            ))
        }
    }
}
