//! Text file download service owned by validation I/O.

#[cfg(any(test, target_arch = "wasm32"))]
use seaglass_platform::PlatformError;
#[cfg(target_arch = "wasm32")]
use seaglass_platform::{DownloadService, TextDownloadMimeRequest};

#[cfg(any(test, target_arch = "wasm32"))]
const PLATFORM_BLOB_FAILURE: &str = "Failed to create blob";
#[cfg(any(test, target_arch = "wasm32"))]
const PLATFORM_OBJECT_URL_FAILURE: &str = "Failed to create object URL";
#[cfg(any(test, target_arch = "wasm32"))]
const PLATFORM_REVOKE_URL_FAILURE: &str = "Failed to revoke object URL";

#[derive(thiserror::Error, Debug)]
pub enum FileDownloadError {
    #[error("Failed to create blob: {0}")]
    BlobCreation(String),
    #[error("Browser API not available")]
    BrowserApiUnavailable,
    #[error("File system error: {0}")]
    FileSystemError(String),
}

pub struct FileDownloadService;

impl FileDownloadService {
    #[cfg(target_arch = "wasm32")]
    pub fn download_file(
        content: &str,
        filename: &str,
        mime_type: &str,
    ) -> Result<(), FileDownloadError> {
        DownloadService::download_text_with_mime(TextDownloadMimeRequest {
            filename,
            content,
            mime_type,
        })
        .map_err(map_platform_download_error)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn download_file(
        content: &str,
        filename: &str,
        _mime_type: &str,
    ) -> Result<(), FileDownloadError> {
        std::fs::write(filename, content)
            .map_err(|error| FileDownloadError::FileSystemError(error.to_string()))?;

        Ok(())
    }

    pub fn get_mime_type(format: &crate::rule_export::ExportFormat) -> &'static str {
        match format {
            crate::rule_export::ExportFormat::Json => "application/json",
            crate::rule_export::ExportFormat::Yaml => "application/x-yaml",
            crate::rule_export::ExportFormat::Markdown => "text/markdown",
            crate::rule_export::ExportFormat::Nickel => "text/plain",
        }
    }

    pub fn download_nickel_content(content: &str, filename: &str) -> Result<(), FileDownloadError> {
        Self::download_file(content, filename, "text/plain")
    }

    pub fn download_text_content(content: &str, filename: &str) -> Result<(), FileDownloadError> {
        Self::download_file(content, filename, "text/plain")
    }

    pub fn download_csv_content(content: &str, filename: &str) -> Result<(), FileDownloadError> {
        Self::download_file(content, filename, "text/csv")
    }

    pub fn download_xml_content(content: &str, filename: &str) -> Result<(), FileDownloadError> {
        Self::download_file(content, filename, "application/xml")
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn map_platform_download_error(error: PlatformError) -> FileDownloadError {
    match error {
        PlatformError::WebApi(message) if is_blob_or_object_url_failure(&message) => {
            FileDownloadError::BlobCreation(message)
        }
        PlatformError::WebApi(_) => FileDownloadError::BrowserApiUnavailable,
        PlatformError::FileIo(message)
        | PlatformError::NotFound(message)
        | PlatformError::PermissionDenied(message) => FileDownloadError::FileSystemError(message),
        other => FileDownloadError::FileSystemError(other.to_string()),
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn is_blob_or_object_url_failure(message: &str) -> bool {
    message.contains(PLATFORM_BLOB_FAILURE)
        || message.contains(PLATFORM_OBJECT_URL_FAILURE)
        || message.contains(PLATFORM_REVOKE_URL_FAILURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVALID_NATIVE_PATH: &str = "\0";
    const PLATFORM_BLOB_ERROR: &str = "Failed to create blob";
    const PLATFORM_WINDOW_ERROR: &str = "No window object";
    const PLATFORM_DISK_ERROR: &str = "disk full";

    #[test]
    fn mime_type_matches_export_format() {
        assert_eq!(
            FileDownloadService::get_mime_type(&crate::rule_export::ExportFormat::Json),
            "application/json"
        );
        assert_eq!(
            FileDownloadService::get_mime_type(&crate::rule_export::ExportFormat::Nickel),
            "text/plain"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_download_reports_file_system_errors() {
        let error = FileDownloadService::download_text_content("content", INVALID_NATIVE_PATH)
            .expect_err("invalid native path should fail");

        assert!(matches!(error, FileDownloadError::FileSystemError(_)));
    }

    #[test]
    fn platform_blob_error_maps_to_blob_creation() {
        let error =
            map_platform_download_error(PlatformError::WebApi(PLATFORM_BLOB_ERROR.to_string()));

        assert!(matches!(
            error,
            FileDownloadError::BlobCreation(message) if message == PLATFORM_BLOB_ERROR
        ));
    }

    #[test]
    fn platform_missing_window_maps_to_browser_unavailable() {
        let error =
            map_platform_download_error(PlatformError::WebApi(PLATFORM_WINDOW_ERROR.to_string()));

        assert!(matches!(error, FileDownloadError::BrowserApiUnavailable));
    }

    #[test]
    fn platform_native_error_maps_to_file_system_error() {
        let error =
            map_platform_download_error(PlatformError::FileIo(PLATFORM_DISK_ERROR.to_string()));

        assert!(matches!(
            error,
            FileDownloadError::FileSystemError(message) if message == PLATFORM_DISK_ERROR
        ));
    }
}
