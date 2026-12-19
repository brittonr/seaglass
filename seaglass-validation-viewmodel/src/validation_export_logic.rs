//! Functional core: pure conversion of validation results to exportable reports.
//!
//! No I/O or framework deps — builds report data structures from validation state.

use crate::numeric_casts::usize_to_u64;
use chrono::{DateTime, Utc};
use seaglass_platform_core::download::payload::Exported;
use seaglass_ui_model::Severity;
use seaglass_validation_core::advanced::{ValidationRuleDetails, ValidationRuleResult};
use seaglass_validation_core::validation::{
    self as core_validation, IssueToRuleOptions, ReportMetadata, ToAdvancedRules, ValidationIssue,
    ValidationReport, ValidationSummary,
};
use seaglass_validation_io::validation_export::ValidationExportService;
use seaglass_validation_io::{ExportOptions as RuleExportOptions, ValidationRuleExportService};

pub use seaglass_validation_io::ExportFormat as RuleExportFormat;
pub use seaglass_validation_io::validation_export::ExportFormat;

const DEFAULT_REPORT_PIPELINE_NAME: &str = "Column Validation";

/// Adapter-independent plan for report export.
///
/// The viewmodel owns report/request shaping; validation I/O consumes this plan
/// in the shell that serializes content and chooses a concrete file format.
#[derive(Debug, Clone)]
pub struct ValidationReportExportPlan {
    pub report: ValidationReport,
    pub filename_prefix: Option<String>,
    pub exported_at: DateTime<Utc>,
}

/// Validation failures detected before invoking validation I/O adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationExportPlanError {
    EmptyPipelineName,
    EmptyOperationContext,
}

impl std::fmt::Display for ValidationExportPlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValidationExportPlanError::EmptyPipelineName => {
                write!(f, "Pipeline name cannot be empty")
            }
            ValidationExportPlanError::EmptyOperationContext => {
                write!(f, "Operation context cannot be empty")
            }
        }
    }
}

impl std::error::Error for ValidationExportPlanError {}

/// Build a validation-report export plan without touching validation I/O adapters.
///
/// This is the selected viewmodel/I/O seam: callers provide validation facts,
/// optional labels, and an explicit timestamp; the pure core returns the report
/// payload plus filename facts for the shell.
pub fn build_validation_report_export_plan(
    validation_result: &core_validation::ValidationResult,
    pipeline_name: Option<String>,
    operation_context: Option<String>,
    timestamp: DateTime<Utc>,
) -> Result<ValidationReportExportPlan, ValidationExportPlanError> {
    let pipeline_name = validate_pipeline_name(pipeline_name)?;
    let operation_context = validate_operation_context(operation_context)?;
    let report = validation_result_to_report(
        validation_result,
        pipeline_name.clone(),
        operation_context,
        timestamp,
    );

    Ok(ValidationReportExportPlan {
        report,
        filename_prefix: pipeline_name,
        exported_at: timestamp,
    })
}

fn validate_pipeline_name(
    pipeline_name: Option<String>,
) -> Result<Option<String>, ValidationExportPlanError> {
    validate_optional_text(pipeline_name, ValidationExportPlanError::EmptyPipelineName)
}

fn validate_operation_context(
    operation_context: Option<String>,
) -> Result<Option<String>, ValidationExportPlanError> {
    validate_optional_text(
        operation_context,
        ValidationExportPlanError::EmptyOperationContext,
    )
}

fn validate_optional_text(
    value: Option<String>,
    error: ValidationExportPlanError,
) -> Result<Option<String>, ValidationExportPlanError> {
    match value {
        Some(text) if text.trim().is_empty() => Err(error),
        Some(text) => Ok(Some(text)),
        None => Ok(None),
    }
}

/// Convert a `ValidationResult` (column validation issues) to a `ValidationReport` for export.
///
/// `timestamp` is passed in so this function stays pure.
pub fn validation_result_to_report(
    result: &core_validation::ValidationResult,
    pipeline_name: Option<String>,
    operation_context: Option<String>,
    timestamp: DateTime<Utc>,
) -> ValidationReport {
    let (error_count, warning_count, info_count) = count_by_severity(&result.issues);

    let rule_results: Vec<ValidationRuleResult> = result
        .issues
        .iter()
        .enumerate()
        .map(|(idx, issue)| {
            issue_to_rule_result(
                issue,
                usize_to_u64(idx, "validation issue index"),
                timestamp,
            )
        })
        .collect();

    let metadata = ReportMetadata {
        report_id: format!("validation-export-{}", timestamp.timestamp_millis()),
        generated_at: timestamp,
        pipeline_name: pipeline_name
            .or(operation_context)
            .unwrap_or_else(|| DEFAULT_REPORT_PIPELINE_NAME.to_string()),
        total_rules_executed: result.issues.len(),
    };

    let summary = ValidationSummary {
        total_validations: result.issues.len(),
        passed_count: info_count,
        failed: error_count,
        warnings: warning_count,
    };

    ValidationReport {
        metadata,
        summary,
        rule_results,
        recommendations: Vec::new(),
    }
}

/// Single-pass severity counting.
fn count_by_severity(issues: &[ValidationIssue]) -> (usize, usize, usize) {
    let mut errors = 0_usize;
    let mut warnings = 0_usize;
    let mut infos = 0_usize;
    for issue in issues {
        match issue.severity {
            Severity::Critical | Severity::Error => errors += 1,
            Severity::Warning => warnings += 1,
            Severity::Info => infos += 1,
        }
    }
    (errors, warnings, infos)
}

/// Convert a single `ValidationIssue` to a `ValidationRuleResult`.
pub fn issue_to_rule_result(
    issue: &ValidationIssue,
    index: u64,
    timestamp: DateTime<Utc>,
) -> ValidationRuleResult {
    let rule_id = if let Some(col) = &issue.column {
        format!("column-validation-{}-{}", col, index)
    } else {
        format!("validation-issue-{}", index)
    };

    ValidationRuleResult {
        rule_id,
        passed: issue.severity == Severity::Info,
        severity: issue.severity,
        violation_count: if issue.severity == Severity::Info {
            0
        } else {
            1
        },
        executed_at: timestamp,
        duration_ms: 0,
        details: Some(ValidationRuleDetails::Custom {
            expression: issue.message.clone(),
            violations: issue.affected_columns.to_vec(),
        }),
    }
}

/// Get display icon for an export format.
pub fn export_format_icon(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Csv => "📋",
        ExportFormat::Json => "📄",
        ExportFormat::Html => "🌐",
        ExportFormat::Nickel => "⚙️",
        ExportFormat::Yaml => "📝",
        ExportFormat::Markdown => "📖",
    }
}

/// Build the export content and filename for a validation result, retaining CSV policy.
pub fn build_validation_export(
    validation_result: &core_validation::ValidationResult,
    format: ExportFormat,
    pipeline_name: Option<String>,
    operation_context: Option<String>,
    timestamp: DateTime<Utc>,
) -> Result<(Exported<String>, String), String> {
    let plan = build_validation_report_export_plan(
        validation_result,
        pipeline_name,
        operation_context,
        timestamp,
    )
    .map_err(|error| error.to_string())?;
    let service = ValidationExportService::new();

    let content = service
        .export_report(&plan.report, format)
        .map_err(|e| format!("Export error: {e}"))?;

    let filename = ValidationExportService::generate_filename_at(
        format,
        plan.filename_prefix.as_deref(),
        plan.exported_at,
    );

    Ok((content, filename))
}

/// Build the export content for validation rules.
/// Returns `(rule_count, content, filename)` or an error message.
pub fn build_rules_export(
    validation_result: &core_validation::ValidationResult,
    pipeline_name: Option<String>,
    format: RuleExportFormat,
    timestamp: DateTime<Utc>,
) -> Result<(u64, String, String), String> {
    let options = IssueToRuleOptions::new()
        .with_author("seaglass-export")
        .with_tags(vec!["exported".to_string()]);

    let rules = validation_result.to_advanced_rules_at(&options, timestamp);

    if rules.is_empty() {
        return Err("No validation issues to export as rules".to_string());
    }

    let export_options = RuleExportOptions {
        format,
        include_metadata: true,
        include_dependencies: false,
        include_collections: false,
        pretty_print: true,
        compress: false,
        description: Some(format!(
            "Validation rules exported from {}",
            pipeline_name.as_deref().unwrap_or("column validation")
        )),
        tags: vec!["exported".to_string(), "column-validation".to_string()],
        author: Some("seaglass-export".to_string()),
        source: pipeline_name.as_ref().map(|s| s.to_string()),
    };

    let service = ValidationRuleExportService::new();
    let content = service
        .export_rules_at(&rules, &export_options, timestamp)
        .map_err(|e| format!("Rule export error: {e}"))?;

    let base_name = pipeline_name
        .as_deref()
        .unwrap_or("validation")
        .replace(' ', "_")
        .to_lowercase();
    let filename = format!("{}_rules.{}", base_name, format.to_extension());

    Ok((
        usize_to_u64(rules.len(), "exported rule count"),
        content,
        filename,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIPELINE_NAME: &str = "Column Pipeline";
    const ISSUE_MESSAGE: &str = "email is invalid";
    const ISSUE_COLUMN: &str = "email";
    const FALLBACK_CONTEXT: &str = "Validation fallback";
    const JSON_EXTENSION: &str = ".json";
    const EMPTY_RULE_EXPORT_ERROR: &str = "No validation issues to export as rules";
    const EXPECTED_FAILED_COUNT: usize = 1;

    #[test]
    fn report_export_plan_prefers_pipeline_name_without_io_adapter() {
        let result = core_result_with_error();

        let plan = build_validation_report_export_plan(
            &result,
            Some(PIPELINE_NAME.to_string()),
            Some(FALLBACK_CONTEXT.to_string()),
            DateTime::UNIX_EPOCH,
        );

        let Ok(plan) = plan else {
            panic!("valid viewmodel facts should produce an export plan");
        };
        assert_eq!(plan.report.metadata.pipeline_name, PIPELINE_NAME);
        assert_eq!(plan.filename_prefix.as_deref(), Some(PIPELINE_NAME));
        assert_eq!(plan.report.summary.failed, EXPECTED_FAILED_COUNT);
    }

    #[test]
    fn report_export_plan_rejects_blank_pipeline_name_before_io_adapter() {
        let result = core_result_with_error();

        let plan = build_validation_report_export_plan(
            &result,
            Some("   ".to_string()),
            None,
            DateTime::UNIX_EPOCH,
        );

        let Err(error) = plan else {
            panic!("blank pipeline name should fail before export I/O");
        };
        assert_eq!(error, ValidationExportPlanError::EmptyPipelineName);
    }

    #[test]
    fn build_validation_export_accepts_core_validation_result() {
        let result = core_result_with_error();

        let export = build_validation_export(
            &result,
            ExportFormat::Json,
            Some(PIPELINE_NAME.to_string()),
            None,
            DateTime::UNIX_EPOCH,
        );

        let Ok((content, filename)) = export else {
            panic!("core validation result should export through validation I/O owner");
        };
        assert!(content.content.contains(ISSUE_MESSAGE));
        assert_eq!(content.csv_formula_policy, None);
        assert!(filename.ends_with(JSON_EXTENSION));
    }

    #[test]
    fn build_rules_export_rejects_empty_core_validation_result() {
        let result = core_validation::ValidationResult::new();

        let export = build_rules_export(
            &result,
            Some(PIPELINE_NAME.to_string()),
            RuleExportFormat::Json,
            DateTime::UNIX_EPOCH,
        );

        let Err(error) = export else {
            panic!("empty validation result must not produce rule export");
        };
        assert!(error.contains(EMPTY_RULE_EXPORT_ERROR));
    }

    fn core_result_with_error() -> core_validation::ValidationResult {
        core_validation::ValidationResult {
            is_valid: false,
            errors: vec![ISSUE_MESSAGE.to_string()],
            warnings: Vec::new(),
            affected_nodes: Vec::new(),
            issues: vec![core_validation::ValidationIssue {
                severity: Severity::Error,
                message: ISSUE_MESSAGE.to_string(),
                column: Some(ISSUE_COLUMN.to_string()),
                node_id: None,
                affected_columns: vec![ISSUE_COLUMN.to_string()],
                affected_transformations: Vec::new(),
            }],
        }
    }
}
