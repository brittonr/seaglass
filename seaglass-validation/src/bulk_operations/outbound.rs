//! Service for handling rule export operations
//!
//! Imperative shell: rule export orchestration with format conversion and file download.

#[derive(thiserror::Error, Debug)]
pub enum ExportError {
    #[error("Export failed: {0}")]
    ExportFailed(String),
    #[error("Download failed: {0}")]
    DownloadFailed(#[from] super::FileDownloadError),
}

/// Functional core: get the file extension string for an export format.
fn format_extension(format: &crate::rule_export::ExportFormat) -> &'static str {
    match format {
        crate::rule_export::ExportFormat::Json => "json",
        crate::rule_export::ExportFormat::Yaml => "yaml",
        crate::rule_export::ExportFormat::Markdown => "md",
        crate::rule_export::ExportFormat::Nickel => "ncl",
    }
}

/// Functional core: generate an export filename from an explicit timestamp string.
/// Pure — no clock access.
pub fn generate_export_filename(
    timestamp: &str,
    format: &crate::rule_export::ExportFormat,
) -> String {
    format!(
        "validation_rules_{}.{}",
        timestamp,
        format_extension(format),
    )
}

#[derive(Clone)]
pub struct ExportHandler {
    export_service: std::sync::Arc<crate::rule_export::ValidationRuleExportService>,
}

impl Default for ExportHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl ExportHandler {
    pub fn new() -> Self {
        Self {
            export_service: std::sync::Arc::new(
                crate::rule_export::ValidationRuleExportService::new(),
            ),
        }
    }

    pub fn export_rules_at(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        format: crate::rule_export::ExportFormat,
        with_metadata: bool,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), ExportError> {
        let options = crate::rule_export::ExportOptions {
            format,
            include_metadata: with_metadata,
            include_dependencies: true,
            include_collections: true,
            pretty_print: true,
            compress: false,
            description: None,
            tags: vec![],
            author: None,
            source: None,
        };

        let content = self
            .export_service
            .export_rules_at(rules, &options, exported_at)
            .map_err(|e| ExportError::ExportFailed(e.to_string()))?;

        let filename_label = crate::time::filename_timestamp(&exported_at);
        let filename = generate_export_filename(&filename_label, &format);

        let mime_type = super::FileDownloadService::get_mime_type(&format);
        super::FileDownloadService::download_file(&content, &filename, mime_type)?;

        Ok(())
    }

    pub fn export_collection_at(
        &self,
        collection_name: &str,
        rules: &[crate::advanced::AdvancedValidationRule],
        format: crate::rule_export::ExportFormat,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), ExportError> {
        let options = crate::rule_export::ExportOptions {
            format,
            include_metadata: true,
            include_dependencies: true,
            include_collections: true,
            pretty_print: true,
            compress: false,
            description: Some(format!("Collection: {collection_name}")),
            tags: vec![collection_name.to_string()],
            author: None,
            source: None,
        };

        let content = self
            .export_service
            .export_rules_at(rules, &options, exported_at)
            .map_err(|e| ExportError::ExportFailed(e.to_string()))?;

        let safe_name = collection_name
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
            .collect::<String>();

        let filename = format!("{}_rules.{}", safe_name, format_extension(&format));

        let mime_type = super::FileDownloadService::get_mime_type(&format);
        super::FileDownloadService::download_file(&content, &filename, mime_type)?;

        Ok(())
    }
}
