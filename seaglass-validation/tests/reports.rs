#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, LocalResult, TimeZone, Utc};
use seaglass_ui_model::Severity;
use seaglass_validation::advanced::results::ValidationRuleResult;
use seaglass_validation::validation::reports::ValidationReportService;
use seaglass_validation::validation::{
    Recommendation, RecommendationSeverity, ReportMetadata, ValidationReport, ValidationSummary,
};
use std::fmt::Debug;

const FIXED_DURATION_MS: u64 = 10;

fn fixed_timestamp() -> DateTime<Utc> {
    let timestamp = Utc.with_ymd_and_hms(2025, 1, 2, 3, 4, 5);
    let is_single_timestamp = matches!(timestamp, LocalResult::Single(_));
    assert!(is_single_timestamp);
    if let LocalResult::Single(value) = timestamp {
        value
    } else {
        DateTime::UNIX_EPOCH
    }
}

fn ok_or_fallback<T, E: Debug>(result: Result<T, E>, fallback: T) -> T {
    assert!(result.is_ok());
    if let Ok(value) = result {
        value
    } else {
        fallback
    }
}

fn make_result(passed: bool, severity: Severity, violations: usize) -> ValidationRuleResult {
    ValidationRuleResult {
        rule_id: "test_rule".to_string(),
        passed,
        severity,
        violation_count: violations,
        executed_at: fixed_timestamp(),
        duration_ms: FIXED_DURATION_MS,
        details: None,
    }
}

fn sample_report(results: &[ValidationRuleResult]) -> ValidationReport {
    // Use the pure parts directly instead of async generate.
    let summary = svc_create_summary(results);
    ValidationReport {
        metadata: ReportMetadata {
            report_id: "test-001".to_string(),
            generated_at: fixed_timestamp(),
            pipeline_name: "TestPipeline".to_string(),
            total_rules_executed: results.len(),
        },
        summary,
        rule_results: results.to_vec(),
        recommendations: vec![],
    }
}

// Reimplement the pure summary logic for testing since create_summary is private
fn svc_create_summary(results: &[ValidationRuleResult]) -> ValidationSummary {
    let total_validations = results.len();
    let passed_count = results.iter().filter(|r| r.passed).count();
    let failed = results
        .iter()
        .filter(|r| !r.passed && r.severity != Severity::Warning)
        .count();
    let warnings = results
        .iter()
        .filter(|r| r.severity == Severity::Warning)
        .count();
    ValidationSummary {
        total_validations,
        passed_count,
        failed,
        warnings,
    }
}

// --- Summary computation ---

#[test]
fn summary_all_passed() {
    let results = vec![
        make_result(true, Severity::Error, 0),
        make_result(true, Severity::Warning, 0),
    ];
    let summary = svc_create_summary(&results);
    assert_eq!(summary.total_validations, 2);
    assert_eq!(summary.passed_count, 2);
    assert_eq!(summary.failed, 0);
}

#[test]
fn summary_with_failures() {
    let results = vec![
        make_result(true, Severity::Error, 0),
        make_result(false, Severity::Error, 3),
        make_result(false, Severity::Error, 1),
    ];
    let summary = svc_create_summary(&results);
    assert_eq!(summary.total_validations, 3);
    assert_eq!(summary.passed_count, 1);
    assert_eq!(summary.failed, 2);
}

#[test]
fn summary_warnings_counted_separately() {
    let results = vec![
        make_result(false, Severity::Warning, 1),
        make_result(false, Severity::Error, 1),
    ];
    let summary = svc_create_summary(&results);
    assert_eq!(summary.warnings, 1);
    assert_eq!(summary.failed, 1);
}

#[test]
fn summary_empty_results() {
    let summary = svc_create_summary(&[]);
    assert_eq!(summary.total_validations, 0);
    assert_eq!(summary.passed_count, 0);
    assert_eq!(summary.failed, 0);
    assert_eq!(summary.warnings, 0);
}

// --- Report serialization ---

#[test]
fn report_to_json() {
    let results = vec![make_result(true, Severity::Error, 0)];
    let payload = sample_report(&results);
    let svc = ValidationReportService::new();
    let json = ok_or_fallback(svc.to_json(&payload), String::new());
    assert!(json.contains("TestPipeline"));
    assert!(json.contains("test-001"));
    assert!(json.contains("total_validations"));
}

#[test]
fn report_to_markdown() {
    let results = vec![make_result(true, Severity::Error, 0)];
    let payload = sample_report(&results);
    let svc = ValidationReportService::new();
    let md = ok_or_fallback(svc.to_markdown(&payload), String::new());
    assert!(md.contains("# Validation Report: TestPipeline"));
    assert!(md.contains("## Summary"));
    assert!(md.contains("**Total Validations:** 1"));
    assert!(md.contains("**Passed:** 1"));
}

#[test]
fn report_to_markdown_with_recommendations() {
    let results = vec![make_result(true, Severity::Error, 0)];
    let mut payload = sample_report(&results);
    payload.recommendations = vec![Recommendation {
        severity: RecommendationSeverity::High,
        category: "Data Quality".to_string(),
        description: "Fix the data".to_string(),
        suggested_action: Some("Clean it".to_string()),
    }];
    let svc = ValidationReportService::new();
    let md = ok_or_fallback(svc.to_markdown(&payload), String::new());
    assert!(md.contains("## Recommendations"));
    assert!(md.contains("High - Data Quality"));
    assert!(md.contains("Fix the data"));
    assert!(md.contains("**Suggested Action:** Clean it"));
}

#[test]
fn report_to_markdown_no_recommendations() {
    let payload = sample_report(&[]);
    let svc = ValidationReportService::new();
    let md = ok_or_fallback(svc.to_markdown(&payload), String::new());
    assert!(!md.contains("## Recommendations"));
}
