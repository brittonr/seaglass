//! Validation export service
//!
//! Imperative shell: orchestrates validation result export with format conversion.

#[path = "export/types.rs"]
mod types;

pub use types::*;

/// Service for exporting validation rules and reports
pub struct ValidationExportService {
    // Future: export configuration, templates
}

impl ValidationExportService {
    pub fn new() -> Self {
        Self {}
    }

    /// Get available export formats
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

    /// Export validation with specified format
    pub fn export_validation(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        format: ExportFormat,
    ) -> Result<String, ValidationExportError> {
        self.export_rules(rules, format)
    }

    /// Generate filename for export from explicit shell-owned metadata.
    pub fn generate_filename_at(
        format: ExportFormat,
        prefix: Option<&str>,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> String {
        let prefix = prefix.unwrap_or("validation_rules");
        let ts = crate::time::filename_timestamp(&exported_at);
        format!("{}_{}.{}", prefix, ts, format.file_extension())
    }

    /// Save validation export to file (for non-web environments)
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_validation_export(
        &self,
        content: &str,
        filepath: &std::path::Path,
    ) -> Result<(), ValidationExportError> {
        std::fs::write(filepath, content)
            .map_err(|e| ValidationExportError::FileOperation(e.to_string()))
    }

    /// Export validation rules to specified format
    pub fn export_rules(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        format: ExportFormat,
    ) -> Result<String, ValidationExportError> {
        match format {
            ExportFormat::Json => self.export_rules_json(rules),
            ExportFormat::Nickel => self.export_rules_nickel(rules),
            ExportFormat::Yaml => self.export_rules_yaml(rules),
            ExportFormat::Markdown => self.export_rules_markdown(rules),
            ExportFormat::Html | ExportFormat::Csv => {
                Err(ValidationExportError::UnsupportedFormat(format!(
                    "Format {format:?} not supported for rules export"
                )))
            }
        }
    }

    /// Export validation report to specified format
    pub fn export_report(
        &self,
        report: &super::ValidationReport,
        format: ExportFormat,
    ) -> Result<String, ValidationExportError> {
        match format {
            ExportFormat::Json => self.export_report_json(report),
            ExportFormat::Html => self.export_report_html(report),
            ExportFormat::Markdown => self.export_report_markdown(report),
            ExportFormat::Csv => self.export_report_csv(report),
            ExportFormat::Nickel | ExportFormat::Yaml => {
                Err(ValidationExportError::UnsupportedFormat(format!(
                    "Format {format:?} not supported for report export"
                )))
            }
        }
    }

    // Rule export implementations
    fn export_rules_json(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
    ) -> Result<String, ValidationExportError> {
        serde_json::to_string_pretty(rules)
            .map_err(|e| ValidationExportError::Serialization(e.to_string()))
    }

    fn export_rules_nickel(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
    ) -> Result<String, ValidationExportError> {
        seaglass_nickel_eval::to_nickel(&rules)
            .map_err(|e| ValidationExportError::Serialization(e.to_string()))
    }

    fn export_rules_yaml(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
    ) -> Result<String, ValidationExportError> {
        serde_yaml::to_string(rules)
            .map_err(|e| ValidationExportError::Serialization(e.to_string()))
    }

    fn export_rules_markdown(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
    ) -> Result<String, ValidationExportError> {
        let mut markdown = String::new();
        markdown.push_str("# Validation Rules\n\n");

        for rule in rules {
            markdown.push_str(&format!("## {}\n\n", rule.name));
            markdown.push_str(&format!("**ID:** {}\n", rule.id));
            markdown.push_str(&format!("**Type:** {:?}\n", rule.rule_type));
            markdown.push_str(&format!("**Severity:** {:?}\n", rule.severity));
            markdown.push_str(&format!("**Enabled:** {}\n\n", rule.enabled));
            markdown.push_str(&format!("**Description:** {}\n\n", rule.description));
            if let Some(expr) = &rule.custom_expression {
                markdown.push_str(&format!("**Expression:** `{expr:?}`\n\n"));
            }
            markdown.push_str("---\n\n");
        }

        Ok(markdown)
    }

    // Report export implementations
    fn export_report_json(
        &self,
        report: &super::ValidationReport,
    ) -> Result<String, ValidationExportError> {
        serde_json::to_string_pretty(report)
            .map_err(|e| ValidationExportError::Serialization(e.to_string()))
    }

    fn export_report_html(
        &self,
        report: &super::ValidationReport,
    ) -> Result<String, ValidationExportError> {
        let mut html = String::new();
        html.push_str("<!DOCTYPE html>\n<html>\n<head>\n");
        html.push_str(&format!(
            "<title>Validation Report: {}</title>\n",
            report.metadata.pipeline_name
        ));
        html.push_str("<style>\n");
        html.push_str("body { font-family: Arial, sans-serif; margin: 20px; }\n");
        html.push_str(
            ".summary { background-color: #f5f5f5; padding: 15px; border-radius: 5px; }\n",
        );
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
            report.metadata.generated_at.format("%Y-%m-%d %H:%M:%S UTC")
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
            for rec in &report.recommendations {
                html.push_str(&format!(
                    "<li><strong>{}:</strong> {}</li>\n",
                    rec.category, rec.description
                ));
            }
            html.push_str("</ul>\n");
        }

        html.push_str("</body>\n</html>");
        Ok(html)
    }

    fn export_report_markdown(
        &self,
        report: &super::ValidationReport,
    ) -> Result<String, ValidationExportError> {
        // Reuse the markdown generation from the reports service
        let mut markdown = String::new();

        markdown.push_str(&format!(
            "# Validation Report: {}\n\n",
            report.metadata.pipeline_name
        ));
        markdown.push_str(&format!(
            "**Generated:** {}\n",
            report.metadata.generated_at.format("%Y-%m-%d %H:%M:%S UTC")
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

        Ok(markdown)
    }

    fn export_report_csv(
        &self,
        report: &super::ValidationReport,
    ) -> Result<String, ValidationExportError> {
        let mut csv = String::new();
        csv.push_str("Pipeline,Generated,Total,Passed,Failed,Warnings\n");
        csv.push_str(&format!(
            "{},{},{},{},{},{}\n",
            report.metadata.pipeline_name,
            report.metadata.generated_at.format("%Y-%m-%d %H:%M:%S"),
            report.summary.total_validations,
            report.summary.passed_count,
            report.summary.failed,
            report.summary.warnings
        ));

        Ok(csv)
    }
}

impl Default for ValidationExportService {
    fn default() -> Self {
        Self::new()
    }
}
