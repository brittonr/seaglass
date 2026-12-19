//! Unified download service.
//!
//! Public compatibility methods live here, but deterministic payload decisions
//! are delegated to `seaglass_platform_core::download::payload`. Native and
//! browser modules receive a completed payload plan and own only platform
//! effects such as filesystem writes or DOM downloads.

use crate::{traits::FileInfo, PlatformError};
use seaglass_platform_core::download::payload::{
    plan_download_payload, plan_serializable_json_download, DownloadPayloadContent,
    DownloadPayloadPlan, DownloadPayloadRequest,
};
pub use seaglass_platform_core::download::payload::escape_csv_formula_field;

/// Explicit text download facts.
pub struct TextDownloadRequest<'a> {
    pub filename: &'a str,
    pub content: &'a str,
}

/// Explicit text download facts with a browser MIME type.
pub struct TextDownloadMimeRequest<'a> {
    pub filename: &'a str,
    pub content: &'a str,
    pub mime_type: &'a str,
}

/// Service for handling already-named file downloads in a platform-agnostic way.
#[allow(dead_code)]
pub struct DownloadService;

#[allow(dead_code)]
impl DownloadService {
    /// Trigger a file download for an explicit caller-provided filename.
    pub fn download_file(filename: &str, content: &[u8]) -> Result<(), PlatformError> {
        Self::download_file_with_mime(filename, content, None)
    }

    /// Trigger a file download with an explicit browser MIME type when supplied.
    pub fn download_file_with_mime(
        filename: &str,
        content: &[u8],
        mime_type: Option<&str>,
    ) -> Result<(), PlatformError> {
        Self::plan_and_download(DownloadPayloadRequest {
            filename,
            content: DownloadPayloadContent::Bytes(content),
            explicit_mime_type: mime_type,
        })
    }

    /// Download text content as a file.
    pub fn download_text(request: TextDownloadRequest<'_>) -> Result<(), PlatformError> {
        Self::plan_and_download(DownloadPayloadRequest {
            filename: request.filename,
            content: DownloadPayloadContent::Text(request.content),
            explicit_mime_type: None,
        })
    }

    /// Download text content with an explicit browser MIME type when supplied.
    pub fn download_text_with_mime(
        request: TextDownloadMimeRequest<'_>,
    ) -> Result<(), PlatformError> {
        Self::plan_and_download(DownloadPayloadRequest {
            filename: request.filename,
            content: DownloadPayloadContent::Text(request.content),
            explicit_mime_type: Some(request.mime_type),
        })
    }

    /// Download JSON data as a file.
    pub fn download_json<T: serde::Serialize>(
        filename: &str,
        data: &T,
    ) -> Result<(), PlatformError> {
        let plan = plan_serializable_json_download(filename, data, None)?;
        Self::execute_download_plan(&plan)
    }

    /// Download CSV data as a file.
    pub fn download_csv(
        filename: &str,
        headers: &[String],
        rows: &[Vec<String>],
    ) -> Result<(), PlatformError> {
        Self::plan_and_download(DownloadPayloadRequest {
            filename,
            content: DownloadPayloadContent::Csv { headers, rows },
            explicit_mime_type: None,
        })
    }

    /// Get file information from a filename.
    pub fn get_file_info(filename: &str) -> FileInfo {
        FileInfo::new(filename.to_string())
    }

    fn plan_and_download(request: DownloadPayloadRequest<'_>) -> Result<(), PlatformError> {
        let plan = plan_download_payload(request)?;
        Self::execute_download_plan(&plan)
    }

    fn execute_download_plan(plan: &DownloadPayloadPlan) -> Result<(), PlatformError> {
        #[cfg(target_arch = "wasm32")]
        {
            crate::wasm::download_ops::download_payload(plan)
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            crate::native::download_ops::download_payload(plan)
        }
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn resolve_browser_cleanup(
    remove_result: Result<(), PlatformError>,
    revoke_result: Result<(), PlatformError>,
) -> Result<(), PlatformError> {
    match remove_result {
        Err(remove_error) => Err(remove_error),
        Ok(()) => revoke_result,
    }
}

#[cfg(test)]
mod tests {
    use super::{resolve_browser_cleanup, DownloadService};
    use crate::{test_support::CurrentDirGuard, PlatformError};
    use serde::Serialize;

    const CSV_FILE_NAME: &str = "download.csv";
    const PATH_SHAPED_CSV_FILE_NAME: &str = "nested/download.csv";
    const SANITIZED_PATH_SHAPED_CSV_FILE_NAME: &str = "nested_download.csv";
    const CSV_HEADER: &str = "name";
    const CSV_VALUE: &str = "seaglass";
    const CSV_EXPECTED_CONTENT: &str = "name\r\nseaglass\r\n";
    const JSON_FILE_NAME: &str = "bad.json";
    const EMPTY_FILE_NAME: &str = " ";
    const OCCUPIED_FILE_NAME: &str = "occupied.txt";
    const OCCUPIED_CONTENT: &[u8] = b"blocked";
    const REMOVE_FAILURE: &str = "remove failed";
    const REVOKE_FAILURE: &str = "revoke failed";

    #[test]
    fn download_csv_writes_expected_native_file() {
        let temp_dir = tempfile::tempdir().expect("tempdir should be created");
        let _guard = CurrentDirGuard::enter(temp_dir.path());

        DownloadService::download_csv(
            CSV_FILE_NAME,
            &[CSV_HEADER.to_string()],
            &[vec![CSV_VALUE.to_string()]],
        )
        .expect("csv download should succeed");

        let content = std::fs::read_to_string(temp_dir.path().join(CSV_FILE_NAME))
            .expect("downloaded csv should be readable");
        assert_eq!(content, CSV_EXPECTED_CONTENT);
    }

    #[test]
    fn download_csv_uses_core_sanitized_filename_for_native_file() {
        let temp_dir = tempfile::tempdir().expect("tempdir should be created");
        let _guard = CurrentDirGuard::enter(temp_dir.path());

        DownloadService::download_csv(
            PATH_SHAPED_CSV_FILE_NAME,
            &[CSV_HEADER.to_string()],
            &[vec![CSV_VALUE.to_string()]],
        )
        .expect("path-shaped csv download should succeed");

        let content =
            std::fs::read_to_string(temp_dir.path().join(SANITIZED_PATH_SHAPED_CSV_FILE_NAME))
                .expect("downloaded sanitized csv should be readable");
        assert_eq!(content, CSV_EXPECTED_CONTENT);
    }

    #[test]
    fn download_json_reports_serialization_failure() {
        let error = DownloadService::download_json(JSON_FILE_NAME, &FailingSerialize)
            .expect_err("serialization must fail before download");

        assert!(matches!(
            error,
            PlatformError::Serialization(message) if message.contains("download serialization failed")
        ));
    }

    #[test]
    fn download_file_reports_empty_filename_from_payload_core() {
        let error = DownloadService::download_file(EMPTY_FILE_NAME, OCCUPIED_CONTENT)
            .expect_err("empty filename should fail before adapter effects");

        assert_file_error_contains(error, "empty");
    }

    #[test]
    fn download_file_reports_native_write_failure() {
        let temp_dir = tempfile::tempdir().expect("tempdir should be created");
        let _guard = CurrentDirGuard::enter(temp_dir.path());
        std::fs::create_dir(temp_dir.path().join(OCCUPIED_FILE_NAME))
            .expect("occupied directory should be created");

        let error = DownloadService::download_file(OCCUPIED_FILE_NAME, OCCUPIED_CONTENT)
            .expect_err("writing over a directory should fail");

        assert!(matches!(error, PlatformError::FileIo(_)));
    }

    #[test]
    fn browser_cleanup_accepts_complete_remove_and_revoke() {
        assert!(resolve_browser_cleanup(Ok(()), Ok(())).is_ok());
    }

    #[test]
    fn browser_cleanup_reports_remove_failure_after_revoke_attempt() {
        let error = resolve_browser_cleanup(
            Err(PlatformError::WebApi(REMOVE_FAILURE.to_string())),
            Ok(()),
        )
        .expect_err("remove failure must remain explicit");

        assert!(matches!(
            error,
            PlatformError::WebApi(message) if message == REMOVE_FAILURE
        ));
    }

    #[test]
    fn browser_cleanup_reports_revoke_failure() {
        let error = resolve_browser_cleanup(
            Ok(()),
            Err(PlatformError::WebApi(REVOKE_FAILURE.to_string())),
        )
        .expect_err("revoke failure must remain explicit");

        assert!(matches!(
            error,
            PlatformError::WebApi(message) if message == REVOKE_FAILURE
        ));
    }

    fn assert_file_error_contains(error: PlatformError, needle: &str) {
        let PlatformError::FileIo(message) = error else {
            panic!("expected file error");
        };
        assert!(message.contains(needle), "message was {message:?}");
    }

    struct FailingSerialize;

    impl Serialize for FailingSerialize {
        fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
        where
            S: serde::Serializer,
        {
            Err(serde::ser::Error::custom("download serialization failed"))
        }
    }
}
