//! Pipeline I/O service compatibility wrapper.
//!
//! Format-aware pipeline serialization lives in `seaglass-pipeline-io`.
//! This module keeps existing `seaglass-pipeline` import paths as pure
//! re-exports only.

pub use seaglass_pipeline_io::pipeline_format::PipelineFormat;
pub use seaglass_pipeline_io::pipeline_io_service::{
    pipeline_from_bytes, pipeline_from_nickel, pipeline_from_str, pipeline_to_bytes,
    pipeline_to_nickel, pipeline_to_string, PipelineIoError,
};

#[cfg(target_arch = "wasm32")]
const TEXT_DOWNLOAD_MIME_TYPE: &str = "text/plain;charset=utf-8";

#[cfg(target_arch = "wasm32")]
pub fn trigger_browser_download(filename: &str, content: &str) -> Result<(), PipelineIoError> {
    seaglass_platform::DownloadService::download_text_with_mime(
        seaglass_platform::TextDownloadMimeRequest {
            filename,
            content,
            mime_type: TEXT_DOWNLOAD_MIME_TYPE,
        },
    )
    .map_err(|error| PipelineIoError::WebApi(error.to_string()))
}

#[cfg(target_arch = "wasm32")]
pub fn export_pipeline_to_browser(
    pipeline: &seaglass_types::pipeline::Pipeline,
    filename: &str,
) -> Result<(), PipelineIoError> {
    let nickel_content = pipeline_to_nickel(pipeline)?;
    trigger_browser_download(filename, &nickel_content)
}
