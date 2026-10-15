//! Validation report generation service
//!
//! Functional core: pure validation report construction from results.

const BASE_REPORT_MARKDOWN_CAPACITY_BYTES: usize = 500;
const RECOMMENDATION_MARKDOWN_CAPACITY_BYTES: usize = 200;

#[derive(thiserror::Error, Debug)]
pub enum ValidationReportError {
    #[error("Report generation error: {0}")]
    Generation(String),

    #[error("Export error: {0}")]
    Export(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Template error: {0}")]
    Template(String),
}

/// Service for generating validation reports
#[derive(Debug)]
pub struct ValidationReportService {
    // Future: configuration for report templates, formatting options
}

impl ValidationReportService {
    pub fn new() -> Self {
        Self {}
    }

    fn write_markdown_line(markdown: &mut impl std::fmt::Write, args: std::fmt::Arguments<'_>) {
        let _infallible = std::fmt::Write::write_fmt(markdown, args);
    }

    /// Generate a comprehensive validation report with explicit shell-owned metadata.
    pub async fn generate_comprehensive_report_at(
        &self,
        pipeline: &crate::validation::PipelineValidationFacts,
        results: &[crate::advanced::results::ValidationRuleResult],
        generated_at: chrono::DateTime<chrono::Utc>,
        report_id: &str,
    ) -> Result<crate::validation::ValidationReport, ValidationReportError> {
        let metadata = self.create_metadata(pipeline, results, generated_at, report_id)?;
        let summary = self.create_summary(results);
        let recommendations = self.generate_recommendations(results)?;

        Ok(crate::validation::ValidationReport {
            metadata,
            summary,
            rule_results: results.to_vec(),
            recommendations,
        })
    }

    /// Generate a summary report with explicit shell-owned metadata.
    pub async fn generate_summary_report_at(
        &self,
        pipeline: &crate::validation::PipelineValidationFacts,
        results: &[crate::advanced::results::ValidationRuleResult],
        generated_at: chrono::DateTime<chrono::Utc>,
        report_id: &str,
    ) -> Result<crate::validation::ValidationReport, ValidationReportError> {
        let metadata = self.create_metadata(pipeline, results, generated_at, report_id)?;
        let summary = self.create_summary(results);

        Ok(crate::validation::ValidationReport {
            metadata,
            summary,
            rule_results: vec![], // Summary doesn't include detailed results
            recommendations: vec![],
        })
    }

    /// Functional core: create report metadata from pre-computed values
    fn create_metadata(
        &self,
        pipeline: &crate::validation::PipelineValidationFacts,
        results: &[crate::advanced::results::ValidationRuleResult],
        generated_at: chrono::DateTime<chrono::Utc>,
        report_id: &str,
    ) -> Result<crate::validation::ReportMetadata, ValidationReportError> {
        Ok(crate::validation::ReportMetadata {
            report_id: report_id.to_string(),
            generated_at,
            pipeline_name: pipeline.report_name.clone(),
            total_rules_executed: results.len(),
        })
    }

    /// Create validation summary statistics
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "summary aggregation uses iterator adapters that are not available as const APIs"
        )
    )]
    fn create_summary(
        &self,
        results: &[crate::advanced::results::ValidationRuleResult],
    ) -> crate::validation::ValidationSummary {
        let total_validations = results.len();
        let passed_count = results.iter().filter(|r| r.passed).count();
        let failed = results
            .iter()
            .filter(|r| !r.passed && r.severity != seaglass_kernel::validation::Severity::Warning)
            .count();
        let warnings = results
            .iter()
            .filter(|r| r.severity == seaglass_kernel::validation::Severity::Warning)
            .count();

        crate::validation::ValidationSummary {
            total_validations,
            passed_count,
            failed,
            warnings,
        }
    }

    /// Generate recommendations based on validation results
    fn generate_recommendations(
        &self,
        results: &[crate::advanced::results::ValidationRuleResult],
    ) -> Result<Vec<crate::validation::Recommendation>, ValidationReportError> {
        let mut recommendations = Vec::with_capacity(2);

        // Analyze patterns in failed validations
        let failed_results: Vec<_> = results.iter().filter(|r| !r.passed).collect();

        if failed_results.len() > results.len() / 2 {
            recommendations.push(crate::validation::Recommendation {
                severity: crate::validation::RecommendationSeverity::High,
                category: "Data Quality".to_string(),
                description: "More than 50% of validations failed. Consider reviewing data sources and transformation logic.".to_string(),
                suggested_action: Some("Review input data quality and pipeline transformations".to_string()),
            });
        }

        // Check for specific patterns
        for result in &failed_results {
            // Simplified check - would need to examine details field for actual error messages
            if result.violation_count > 0 {
                recommendations.push(crate::validation::Recommendation {
                    severity: crate::validation::RecommendationSeverity::Medium,
                    category: "Data Completeness".to_string(),
                    description: "Null or missing values detected in critical fields.".to_string(),
                    suggested_action: Some(
                        "Add data cleaning transformations to handle missing values".to_string(),
                    ),
                });
                break; // Don't duplicate this recommendation
            }
        }

        Ok(recommendations)
    }

    /// Convert report to JSON
    pub fn to_json(
        &self,
        report: &crate::validation::ValidationReport,
    ) -> Result<String, ValidationReportError> {
        serde_json::to_string_pretty(report).map_err(ValidationReportError::Serialization)
    }

    /// Convert report to markdown
    /// Tiger Style: Use write! macro to avoid intermediate string allocations.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new recommendation severities must fail compilation until their stable report label is defined"
        )
    )]
    pub fn to_markdown(
        &self,
        report: &crate::validation::ValidationReport,
    ) -> Result<String, ValidationReportError> {
        // Tiger Style: Estimate capacity to avoid reallocations.
        // Base report plus per-recommendation slack, measured in bytes.
        let recommendation_capacity_bytes = report
            .recommendations
            .len()
            .saturating_mul(RECOMMENDATION_MARKDOWN_CAPACITY_BYTES);
        let estimated_capacity_bytes =
            BASE_REPORT_MARKDOWN_CAPACITY_BYTES.saturating_add(recommendation_capacity_bytes);
        let mut markdown = String::with_capacity(estimated_capacity_bytes);

        Self::write_markdown_line(
            &mut markdown,
            format_args!("# Validation Report: {}\n\n", report.metadata.pipeline_name),
        );
        Self::write_markdown_line(
            &mut markdown,
            format_args!(
                "**Generated:** {}\n",
                report.metadata.generated_at.format("%Y-%m-%d %H:%M:%S UTC")
            ),
        );
        Self::write_markdown_line(
            &mut markdown,
            format_args!("**Report ID:** {}\n\n", report.metadata.report_id),
        );

        Self::write_markdown_line(&mut markdown, format_args!("## Summary\n\n"));
        Self::write_markdown_line(
            &mut markdown,
            format_args!(
                "- **Total Validations:** {}\n",
                report.summary.total_validations
            ),
        );
        Self::write_markdown_line(
            &mut markdown,
            format_args!("- **Passed:** {}\n", report.summary.passed_count),
        );
        Self::write_markdown_line(
            &mut markdown,
            format_args!("- **Failed:** {}\n", report.summary.failed),
        );
        Self::write_markdown_line(
            &mut markdown,
            format_args!("- **Warnings:** {}\n\n", report.summary.warnings),
        );

        if !report.recommendations.is_empty() {
            Self::write_markdown_line(&mut markdown, format_args!("## Recommendations\n\n"));
            for rec in &report.recommendations {
                let severity_indicator = match rec.severity {
                    crate::validation::RecommendationSeverity::Critical => "Critical",
                    crate::validation::RecommendationSeverity::High => "High",
                    crate::validation::RecommendationSeverity::Medium => "Medium",
                    crate::validation::RecommendationSeverity::Low => "Low",
                };
                Self::write_markdown_line(
                    &mut markdown,
                    format_args!("### {} - {}\n", severity_indicator, rec.category),
                );
                Self::write_markdown_line(&mut markdown, format_args!("{}\n\n", rec.description));
                if let Some(action) = &rec.suggested_action {
                    Self::write_markdown_line(
                        &mut markdown,
                        format_args!("**Suggested Action:** {action}\n\n"),
                    );
                }
            }
        }

        Ok(markdown)
    }
}

impl Default for ValidationReportService {
    fn default() -> Self {
        Self::new()
    }
}
