//! Service for handling platform-specific file downloads.
//!
//! Compatibility facade: delegates text download behavior to
//! `seaglass-validation-io`.

use seaglass_validation_io::file_download as owner_download;

pub use owner_download::FileDownloadError;

#[derive(Debug, Clone)]
pub enum ExcelExportResult {
    NativeExcel { filename: String },
    WebDownload { content: String, filename: String },
}

pub struct FileDownloadService;

impl FileDownloadService {
    pub fn download_file(
        content: &str,
        filename: &str,
        mime_type: &str,
    ) -> Result<(), FileDownloadError> {
        owner_download::FileDownloadService::download_file(content, filename, mime_type)
    }

    pub fn get_mime_type(format: &crate::rule_export::ExportFormat) -> &'static str {
        let owner_format = owner_export_format(format);
        owner_download::FileDownloadService::get_mime_type(&owner_format)
    }

    pub fn handle_excel_export(
        _df: &polars::prelude::DataFrame,
        filename: String,
    ) -> Result<ExcelExportResult, FileDownloadError> {
        // Architectural boundary: no Excel crate in dependencies
        #[cfg(target_arch = "wasm32")]
        {
            Ok(ExcelExportResult::WebDownload {
                content: "Excel export not yet implemented for web".to_string(),
                filename,
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Ok(ExcelExportResult::NativeExcel { filename })
        }
    }

    pub fn download_nickel_content(content: &str, filename: &str) -> Result<(), FileDownloadError> {
        owner_download::FileDownloadService::download_nickel_content(content, filename)
    }

    pub fn download_text_content(content: &str, filename: &str) -> Result<(), FileDownloadError> {
        owner_download::FileDownloadService::download_text_content(content, filename)
    }

    pub fn download_csv_content(content: &str, filename: &str) -> Result<(), FileDownloadError> {
        owner_download::FileDownloadService::download_csv_content(content, filename)
    }

    pub fn download_xml_content(content: &str, filename: &str) -> Result<(), FileDownloadError> {
        owner_download::FileDownloadService::download_xml_content(content, filename)
    }
}

fn owner_export_format(
    format: &crate::rule_export::ExportFormat,
) -> seaglass_validation_io::rule_export::ExportFormat {
    match format {
        crate::rule_export::ExportFormat::Json => {
            seaglass_validation_io::rule_export::ExportFormat::Json
        }
        crate::rule_export::ExportFormat::Yaml => {
            seaglass_validation_io::rule_export::ExportFormat::Yaml
        }
        crate::rule_export::ExportFormat::Markdown => {
            seaglass_validation_io::rule_export::ExportFormat::Markdown
        }
        crate::rule_export::ExportFormat::Nickel => {
            seaglass_validation_io::rule_export::ExportFormat::Nickel
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVALID_NATIVE_PATH: &str = "\0";

    #[test]
    fn facade_mime_type_delegates_to_owner() {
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
    fn facade_download_surfaces_owner_file_errors() {
        let error = FileDownloadService::download_text_content("content", INVALID_NATIVE_PATH)
            .expect_err("invalid native path should fail");

        assert!(matches!(error, FileDownloadError::FileSystemError(_)));
    }
}
