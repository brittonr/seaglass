//! Validation report export service.
//!
//! Functional core plus thin file/download shell: report and rule serialization is
//! deterministic and all timestamps are supplied by callers.

use chrono::{DateTime, Utc};
use seaglass_platform::download::escape_csv_formula_field;
use seaglass_platform_core::download::payload::{CsvFormulaPolicy, Exported};
use seaglass_validation_core::advanced::AdvancedValidationRule;
use seaglass_validation_core::validation::ValidationReport;

const DEFAULT_RULE_EXPORT_PREFIX: &str = "validation_rules";
const MIME_CSV: &str = "text/csv";
const MIME_HTML: &str = "text/html";
const MIME_JSON: &str = "application/json";
const MIME_MARKDOWN: &str = "text/markdown";
const MIME_NICKEL: &str = "application/x-nickel";
const MIME_YAML: &str = "application/yaml";
const REPORT_CSV_HEADER: [&str; 6] = [
    "Pipeline",
    "Generated",
    "Total",
    "Passed",
    "Failed",
    "Warnings",
];
const CSV_TIMESTAMP_FORMAT: &str = "%Y-%m-%d %H:%M:%S";
const HTML_TIMESTAMP_FORMAT: &str = "%Y-%m-%d %H:%M:%S UTC";

#[derive(thiserror::Error, Debug)]
pub enum ValidationExportError {
    #[error("Export failed: {0}")]
    Export(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Format not supported: {0}")]
    UnsupportedFormat(String),

    #[error("File operation error: {0}")]
    FileOperation(String),

    #[error("Download error: {0}")]
    Download(#[from] crate::file_download::FileDownloadError),
}

/// Export format options for validation reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Nickel,
    Json,
    Yaml,
    Markdown,
    Html,
    Csv,
}

impl std::fmt::Display for ExportFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            ExportFormat::Nickel => "Nickel",
            ExportFormat::Json => "JSON",
            ExportFormat::Yaml => "YAML",
            ExportFormat::Markdown => "Markdown",
            ExportFormat::Html => "HTML",
            ExportFormat::Csv => "CSV",
        };
        write!(f, "{name}")
    }
}

impl ExportFormat {
    pub fn from_extension(ext: &str) -> Result<Self, ValidationExportError> {
        match ext.to_lowercase().as_str() {
            "ncl" => Ok(ExportFormat::Nickel),
            "json" => Ok(ExportFormat::Json),
            "yaml" | "yml" => Ok(ExportFormat::Yaml),
            "md" | "markdown" => Ok(ExportFormat::Markdown),
            "html" | "htm" => Ok(ExportFormat::Html),
            "csv" => Ok(ExportFormat::Csv),
            _ => Err(ValidationExportError::UnsupportedFormat(format!(
                "Unsupported file extension: {ext}"
            ))),
        }
    }

    pub fn file_extension(&self) -> &'static str {
        match self {
            ExportFormat::Nickel => "ncl",
            ExportFormat::Json => "json",
            ExportFormat::Yaml => "yaml",
            ExportFormat::Markdown => "md",
            ExportFormat::Html => "html",
            ExportFormat::Csv => "csv",
        }
    }

    /// Functional core: return the browser/native download MIME type for this format.
    pub fn mime_type(&self) -> &'static str {
        match self {
            ExportFormat::Nickel => MIME_NICKEL,
            ExportFormat::Json => MIME_JSON,
            ExportFormat::Yaml => MIME_YAML,
            ExportFormat::Markdown => MIME_MARKDOWN,
            ExportFormat::Html => MIME_HTML,
            ExportFormat::Csv => MIME_CSV,
        }
    }
}

/// Service for exporting validation rules and reports.
pub struct ValidationExportService;

impl ValidationExportService {
    pub fn new() -> Self {
        Self
    }

    /// Functional core: list report export formats in UI presentation order.
    pub fn available_formats() -> Vec<ExportFormat> {
        vec![
            ExportFormat::Nickel,
            ExportFormat::Json,
            ExportFormat::Yaml,
            ExportFormat::Markdown,
            ExportFormat::Html,
            ExportFormat::Csv,
        ]
    }

    /// Export validation rules with the validation-report export format enum.
    pub fn export_validation(
        &self,
        rules: &[AdvancedValidationRule],
        format: ExportFormat,
    ) -> Result<String, ValidationExportError> {
        self.export_rules(rules, format)
    }

    /// Functional core: generate a deterministic export filename.
    pub fn generate_filename_at(
        format: ExportFormat,
        prefix: Option<&str>,
        exported_at: DateTime<Utc>,
    ) -> String {
        let prefix = prefix.unwrap_or(DEFAULT_RULE_EXPORT_PREFIX);
        let timestamp = filename_timestamp(&exported_at);
        format!("{}_{}.{}", prefix, timestamp, format.file_extension())
    }

    /// Save validation export to file for non-web environments.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_validation_export(
        &self,
        content: &str,
        filepath: &std::path::Path,
    ) -> Result<(), ValidationExportError> {
        std::fs::write(filepath, content)
            .map_err(|error| ValidationExportError::FileOperation(error.to_string()))
    }

    /// Imperative shell: download already-rendered validation export content.
    pub fn download_validation_export(
        &self,
        content: &str,
        filename: &str,
        format: ExportFormat,
    ) -> Result<(), ValidationExportError> {
        crate::file_download::FileDownloadService::download_file(
            content,
            filename,
            format.mime_type(),
        )
        .map_err(ValidationExportError::from)
    }

    /// Export validation rules to a string format.
    pub fn export_rules(
        &self,
        rules: &[AdvancedValidationRule],
        format: ExportFormat,
    ) -> Result<String, ValidationExportError> {
        match format {
            ExportFormat::Json => self.export_rules_json(rules),
            ExportFormat::Nickel => self.export_rules_nickel(rules),
            ExportFormat::Yaml => self.export_rules_yaml(rules),
            ExportFormat::Markdown => Ok(export_rules_markdown(rules)),
            ExportFormat::Html | ExportFormat::Csv => {
                Err(ValidationExportError::UnsupportedFormat(format!(
                    "Format {format:?} not supported for rules export"
                )))
            }
        }
    }

    /// Export validation report to a string format.
    pub fn export_report(
        &self,
        report: &ValidationReport,
        format: ExportFormat,
    ) -> Result<Exported<String>, ValidationExportError> {
        match format {
            ExportFormat::Json => Ok(Exported::other(self.export_report_json(report)?)),
            ExportFormat::Html => Ok(Exported::other(export_report_html(report))),
            ExportFormat::Markdown => Ok(Exported::other(export_report_markdown(report))),
            ExportFormat::Csv => Ok(Exported::csv(
                export_report_csv(report)?,
                CsvFormulaPolicy::Escape,
            )),
            ExportFormat::Nickel | ExportFormat::Yaml => {
                Err(ValidationExportError::UnsupportedFormat(format!(
                    "Format {format:?} not supported for report export"
                )))
            }
        }
    }

    fn export_rules_json(
        &self,
        rules: &[AdvancedValidationRule],
    ) -> Result<String, ValidationExportError> {
        serde_json::to_string_pretty(rules)
            .map_err(|error| ValidationExportError::Serialization(error.to_string()))
    }

    fn export_rules_nickel(
        &self,
        rules: &[AdvancedValidationRule],
    ) -> Result<String, ValidationExportError> {
        seaglass_nickel_eval::to_nickel(&rules)
            .map_err(|error| ValidationExportError::Serialization(error.to_string()))
    }

    fn export_rules_yaml(
        &self,
        rules: &[AdvancedValidationRule],
    ) -> Result<String, ValidationExportError> {
        serde_yaml::to_string(rules)
            .map_err(|error| ValidationExportError::Serialization(error.to_string()))
    }

    fn export_report_json(
        &self,
        report: &ValidationReport,
    ) -> Result<String, ValidationExportError> {
        serde_json::to_string_pretty(report)
            .map_err(|error| ValidationExportError::Serialization(error.to_string()))
    }
}

impl Default for ValidationExportService {
    fn default() -> Self {
        Self::new()
    }
}

fn filename_timestamp(exported_at: &DateTime<Utc>) -> String {
    exported_at.format("%Y%m%d_%H%M%S").to_string()
}

fn export_rules_markdown(rules: &[AdvancedValidationRule]) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Validation Rules\n\n");

    for rule in rules {
        markdown.push_str(&format!("## {}\n\n", rule.name));
        markdown.push_str(&format!("**ID:** {}\n", rule.id));
        markdown.push_str(&format!("**Type:** {:?}\n", rule.rule_type));
        markdown.push_str(&format!("**Severity:** {:?}\n", rule.severity));
        markdown.push_str(&format!("**Enabled:** {}\n\n", rule.enabled));
        markdown.push_str(&format!("**Description:** {}\n\n", rule.description));
        if let Some(expression) = &rule.custom_expression {
            markdown.push_str(&format!("**Expression:** `{expression:?}`\n\n"));
        }
        markdown.push_str("---\n\n");
    }

    markdown
}

fn export_report_html(report: &ValidationReport) -> String {
    let mut html = String::new();
    html.push_str("<!DOCTYPE html>\n<html>\n<head>\n");
    html.push_str(&format!(
        "<title>Validation Report: {}</title>\n",
        report.metadata.pipeline_name
    ));
    html.push_str("<style>\n");
    html.push_str("body { font-family: Arial, sans-serif; margin: 20px; }\n");
    html.push_str(".summary { background-color: #f5f5f5; padding: 15px; border-radius: 5px; }\n");
    html.push_str(".passed { color: green; }\n");
    html.push_str(".failed { color: red; }\n");
    html.push_str(".warning { color: orange; }\n");
    html.push_str("</style>\n</head>\n<body>\n");

    html.push_str(&format!(
        "<h1>Validation Report: {}</h1>\n",
        report.metadata.pipeline_name
    ));
    html.push_str(&format!(
        "<p><strong>Generated:</strong> {}</p>\n",
        report.metadata.generated_at.format(HTML_TIMESTAMP_FORMAT)
    ));

    html.push_str("<div class=\"summary\">\n<h2>Summary</h2>\n");
    html.push_str(&format!(
        "<p><strong>Total Validations:</strong> {}</p>\n",
        report.summary.total_validations
    ));
    html.push_str(&format!(
        "<p class=\"passed\"><strong>Passed:</strong> {}</p>\n",
        report.summary.passed_count
    ));
    html.push_str(&format!(
        "<p class=\"failed\"><strong>Failed:</strong> {}</p>\n",
        report.summary.failed
    ));
    html.push_str(&format!(
        "<p class=\"warning\"><strong>Warnings:</strong> {}</p>\n",
        report.summary.warnings
    ));
    html.push_str("</div>\n");

    if !report.recommendations.is_empty() {
        html.push_str("<h2>Recommendations</h2>\n<ul>\n");
        for recommendation in &report.recommendations {
            html.push_str(&format!(
                "<li><strong>{}:</strong> {}</li>\n",
                recommendation.category, recommendation.description
            ));
        }
        html.push_str("</ul>\n");
    }

    html.push_str("</body>\n</html>");
    html
}

fn export_report_markdown(report: &ValidationReport) -> String {
    let mut markdown = String::new();

    markdown.push_str(&format!(
        "# Validation Report: {}\n\n",
        report.metadata.pipeline_name
    ));
    markdown.push_str(&format!(
        "**Generated:** {}\n",
        report.metadata.generated_at.format(HTML_TIMESTAMP_FORMAT)
    ));
    markdown.push_str(&format!("**Report ID:** {}\n\n", report.metadata.report_id));

    markdown.push_str("## Summary\n\n");
    markdown.push_str(&format!(
        "- **Total Validations:** {}\n",
        report.summary.total_validations
    ));
    markdown.push_str(&format!("- **Passed:** {}\n", report.summary.passed_count));
    markdown.push_str(&format!("- **Failed:** {}\n", report.summary.failed));
    markdown.push_str(&format!("- **Warnings:** {}\n\n", report.summary.warnings));

    markdown
}

fn export_report_csv(report: &ValidationReport) -> Result<String, ValidationExportError> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    writer
        .write_record(REPORT_CSV_HEADER)
        .map_err(|error| ValidationExportError::Serialization(error.to_string()))?;
    writer
        .serialize((
            escape_csv_formula_field(&report.metadata.pipeline_name),
            report
                .metadata
                .generated_at
                .format(CSV_TIMESTAMP_FORMAT)
                .to_string(),
            report.summary.total_validations,
            report.summary.passed_count,
            report.summary.failed,
            report.summary.warnings,
        ))
        .map_err(|error| ValidationExportError::Serialization(error.to_string()))?;
    let bytes = writer
        .into_inner()
        .map_err(|error| ValidationExportError::Serialization(error.to_string()))?;
    String::from_utf8(bytes)
        .map_err(|error| ValidationExportError::Serialization(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_validation_core::advanced::ValidationRuleResult;
    use seaglass_validation_core::validation::{
        ReportMetadata, ValidationReport, ValidationSummary,
    };

    const EXPORTED_CONTENT: &str = "exported validation content";
    const EXPORTED_FILENAME: &str = "seaglass-validation-export-report.txt";
    const INVALID_NATIVE_PATH: &str = "\0";
    const REPORT_ID: &str = "report-1";
    const PIPELINE_NAME: &str = "Owner Pipeline";
    const UNSUPPORTED_REPORT_EXPORT: &str = "not supported for report export";

    #[test]
    fn report_json_export_includes_summary() {
        let service = ValidationExportService::new();
        let report = sample_report();

        let exported = service.export_report(&report, ExportFormat::Json);

        let Ok(content) = exported else {
            panic!("JSON report export should succeed");
        };
        assert_eq!(content.csv_formula_policy, None);
        assert!(content.content.contains(PIPELINE_NAME));
        assert!(content.content.contains(REPORT_ID));
    }

    #[test]
    fn validation_summary_csv_escapes_formula_name_and_preserves_numeric_counts() {
        let service = ValidationExportService::new();
        let mut report = sample_report();
        report.metadata.pipeline_name = "\r=HYPERLINK(\"x,y\")".into();

        let exported = service
            .export_report(&report, ExportFormat::Csv)
            .expect("CSV report should export");
        assert_eq!(exported.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
        let record = csv::Reader::from_reader(exported.content.as_bytes())
            .records()
            .next()
            .expect("one summary row")
            .expect("CSV report should decode");
        assert_eq!(record.get(0), Some("'\r=HYPERLINK(\"x,y\")"));
        assert_eq!(record.get(2), Some("1"));
        assert_eq!(record.get(3), Some("0"));
        assert_eq!(record.get(4), Some("1"));
        assert_eq!(record.get(5), Some("0"));
        assert_eq!(report.metadata.pipeline_name, "\r=HYPERLINK(\"x,y\")");

        report.metadata.pipeline_name = PIPELINE_NAME.into();
        let benign = service
            .export_report(&report, ExportFormat::Csv)
            .expect("benign report should export");
        let benign_record = csv::Reader::from_reader(benign.content.as_bytes())
            .records()
            .next()
            .expect("one benign row")
            .expect("benign CSV should decode");
        assert_eq!(benign_record.get(0), Some(PIPELINE_NAME));
    }

    #[test]
    fn validation_export_mime_types_cover_all_report_formats() {
        assert_eq!(ExportFormat::Nickel.mime_type(), MIME_NICKEL);
        assert_eq!(ExportFormat::Json.mime_type(), MIME_JSON);
        assert_eq!(ExportFormat::Yaml.mime_type(), MIME_YAML);
        assert_eq!(ExportFormat::Markdown.mime_type(), MIME_MARKDOWN);
        assert_eq!(ExportFormat::Html.mime_type(), MIME_HTML);
        assert_eq!(ExportFormat::Csv.mime_type(), MIME_CSV);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn download_validation_export_writes_native_file() {
        let service = ValidationExportService::new();
        let path = std::env::temp_dir().join(EXPORTED_FILENAME);
        remove_file_if_present(&path);
        let filename = path.to_string_lossy().into_owned();

        let result =
            service.download_validation_export(EXPORTED_CONTENT, &filename, ExportFormat::Json);

        assert!(result.is_ok());
        let content = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(content, EXPORTED_CONTENT);
        remove_file_if_present(&path);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn download_validation_export_reports_native_file_errors() {
        let service = ValidationExportService::new();

        let error = service
            .download_validation_export(EXPORTED_CONTENT, INVALID_NATIVE_PATH, ExportFormat::Json)
            .expect_err("invalid native path should fail");

        assert!(matches!(
            error,
            ValidationExportError::Download(
                crate::file_download::FileDownloadError::FileSystemError(_)
            )
        ));
    }

    #[test]
    fn browser_download_error_remains_structured() {
        let error = ValidationExportError::from(
            crate::file_download::FileDownloadError::BrowserApiUnavailable,
        );

        assert!(matches!(
            error,
            ValidationExportError::Download(
                crate::file_download::FileDownloadError::BrowserApiUnavailable
            )
        ));
    }

    #[test]
    fn report_yaml_export_is_rejected() {
        let service = ValidationExportService::new();
        let report = sample_report();

        let exported = service.export_report(&report, ExportFormat::Yaml);

        let Err(error) = exported else {
            panic!("YAML report export must fail closed");
        };
        assert!(error.to_string().contains(UNSUPPORTED_REPORT_EXPORT));
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn remove_file_if_present(path: &std::path::Path) {
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("failed to remove {}: {error}", path.display()),
        }
    }

    fn sample_report() -> ValidationReport {
        ValidationReport {
            metadata: ReportMetadata {
                report_id: REPORT_ID.to_string(),
                generated_at: DateTime::UNIX_EPOCH,
                pipeline_name: PIPELINE_NAME.to_string(),
                total_rules_executed: 1,
            },
            summary: ValidationSummary {
                total_validations: 1,
                passed_count: 0,
                failed: 1,
                warnings: 0,
            },
            rule_results: Vec::<ValidationRuleResult>::new(),
            recommendations: Vec::new(),
        }
    }
}
