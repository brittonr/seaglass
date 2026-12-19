use super::*;

const FAILURE_ERROR_COUNT: usize = 3;
const FAILURE_WARNING_COUNT: usize = 2;

fn fixture_error() -> Error {
    Error::ExecutionFailure {
        stage: crate::cli::errors::FailedStage::Execution,
        reason: "validation failed".to_string(),
    }
}

#[test]
fn failure_report_preserves_available_validation_counts() {
    let report = failure(
        &fixture_error(),
        serde_json::json!({ "available": true }),
        Some(FailureValidationCounts {
            errors: FAILURE_ERROR_COUNT,
            warnings: FAILURE_WARNING_COUNT,
            details_truncated: true,
        }),
        FailureProviderReceipts::default(),
    );

    assert_eq!(report["validation_errors"], FAILURE_ERROR_COUNT);
    assert_eq!(report["validation_warnings"], FAILURE_WARNING_COUNT);
    assert_eq!(report["validation_details_truncated"], true);
    assert!(report["validation_errors_omitted"].is_null());
    assert!(report["validation_warnings_omitted"].is_null());
    assert!(report.get("provider_sources").is_none());
    assert!(report.get("provider_transforms").is_none());
    assert!(report.get("provider_sinks").is_none());
    assert_eq!(report["status"], "error");
}

#[test]
fn failure_report_keeps_counts_null_without_a_receipt() {
    let report = failure(
        &fixture_error(),
        serde_json::json!({ "available": false }),
        None,
        FailureProviderReceipts::default(),
    );

    assert!(report["validation_errors"].is_null());
    assert!(report["validation_warnings"].is_null());
    assert!(report["validation_details_truncated"].is_null());
    assert!(report["validation_errors_omitted"].is_null());
    assert!(report["validation_warnings_omitted"].is_null());
    assert!(report.get("provider_sources").is_none());
    assert!(report.get("provider_transforms").is_none());
    assert!(report.get("provider_sinks").is_none());
}

#[test]
fn failure_report_surfaces_non_empty_provider_sinks() {
    let source = seaglass_runtime::executor_compat::ProviderSourceReceipt {
        provider: "mock-source".to_string(),
        operation: "read_rows".to_string(),
        status: "succeeded".to_string(),
        endpoint_ref: Some("redacted:MockSource:rows".to_string()),
        output_data_hash: Some("b".repeat(64)),
        diagnostics: vec![],
        provenance_edges: vec![],
        batches_processed: None,
        handoff_transport: None,
        projected_columns_count: None,
    };
    let transform = seaglass_runtime::executor_compat::ProviderTransformReceipt {
        provider: "mock-transform".to_string(),
        operation: "validate_rows".to_string(),
        status: "succeeded".to_string(),
        endpoint_ref: Some("redacted:MockTransform:validate".to_string()),
        output_data_hash: Some("c".repeat(64)),
        diagnostics: vec![],
        provenance_edges: vec![],
        batches_processed: None,
        handoff_transport: None,
        projected_columns_count: None,
    };
    let sink = seaglass_runtime::executor_compat::ProviderSinkReceipt {
        provider: "mock-validator".to_string(),
        operation: "dry_run".to_string(),
        status: "failed".to_string(),
        endpoint_ref: Some("redacted:MockValidator:verdict".to_string()),
        output_data_hash: Some("a".repeat(64)),
        idempotency_key: None,
        transaction_ref: None,
        diagnostics: vec![
            seaglass_runtime::executor_compat::ProviderDiagnosticReceipt {
                severity: "error".to_string(),
                code: "rule_failed".to_string(),
                message: "row 1 failed".to_string(),
                path: Some("rows[1].code".to_string()),
                row_index: Some(1),
                column: Some("code".to_string()),
                rule_id: Some("RULE-01".to_string()),
                fix_hint: Some("use valid code".to_string()),
            },
        ],
        provenance_edges: vec![],
        batches_processed: None,
        handoff_transport: None,
        projected_columns_count: None,
    };
    let report = failure(
        &fixture_error(),
        serde_json::json!({ "available": true }),
        None,
        FailureProviderReceipts {
            sources: std::slice::from_ref(&source),
            transforms: std::slice::from_ref(&transform),
            sinks: std::slice::from_ref(&sink),
        },
    );

    assert_eq!(report["provider_sources"][0]["provider"], "mock-source");
    assert_eq!(report["provider_sources"][0]["status"], "succeeded");
    assert_eq!(
        report["provider_transforms"][0]["provider"],
        "mock-transform"
    );
    assert_eq!(report["provider_transforms"][0]["status"], "succeeded");
    assert_eq!(report["provider_sinks"][0]["provider"], "mock-validator");
    assert_eq!(report["provider_sinks"][0]["status"], "failed");
    assert_eq!(
        report["provider_sinks"][0]["diagnostics"][0]["code"],
        "rule_failed"
    );
    assert_eq!(
        report["provider_sinks"][0]["diagnostics"][0]["row_index"],
        1
    );
    assert_eq!(
        report["provider_sinks"][0]["diagnostics"][0]["column"],
        "code"
    );
    assert_eq!(
        report["provider_sinks"][0]["diagnostics"][0]["rule_id"],
        "RULE-01"
    );
}
