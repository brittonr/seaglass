#[path = "tests/idempotency.rs"]
mod idempotency;
#[path = "tests/roundtrip.rs"]
mod roundtrip;

use super::*;
use crate::executor::audit_receipt::REDACTED_DIAGNOSTIC;
use crate::executor::materialization::MaterializationPolicy;
use crate::executor::planner::{
    memory_sink_plan, ExecutionPlan, PolicyOutcome, SchedulerPolicy, SinkPolicy,
    StreamingExecutionMode, StreamingModeSelection,
};
use crate::executor::ExecutionOptions;
use chrono::TimeZone;
use seaglass_registry_model::{
    AbiDiagnostic, CacheDecision, DiagnosticSeverity, ExecutionMode, ExecutionReceiptStatus,
    ProviderCapability,
};
use std::collections::HashSet;

pub(super) fn sample_provider_receipt(
    mode: ExecutionMode,
    status: ExecutionReceiptStatus,
    endpoint_ref: Option<&str>,
    output_data_hash: Option<&str>,
    diagnostics: Vec<AbiDiagnostic>,
) -> ProviderReceipt {
    ProviderReceipt {
        provider: "mock-validator".to_string(),
        provider_version: "0.1.0".to_string(),
        abi_version: "seaglass.plugin-abi.v1".to_string(),
        operation: "dry_run".to_string(),
        mode,
        product_kind: None,
        artifact_fingerprint: None,
        manifest_fingerprint: None,
        policy_fingerprint: None,
        runtime_budget_identity: None,
        adapter_fingerprint: None,
        params_hash: "a".repeat(64),
        input_schema_hash: None,
        input_data_hash: Some("b".repeat(64)),
        plan_hash: None,
        runner_hash: None,
        output_schema_hash: None,
        output_data_hash: output_data_hash.map(str::to_string),
        capabilities_used: vec![ProviderCapability::SinkWrite],
        cache_decision: CacheDecision::NotEligible,
        cache_denial_reason: None,
        endpoint_ref: endpoint_ref.map(str::to_string),
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status,
        diagnostics,
        provenance_edges: Vec::new(),
    }
}

pub(super) fn timestamped_options() -> ExecutionOptions {
    ExecutionOptions {
        execution_timestamp: Some(
            chrono::Utc
                .with_ymd_and_hms(2026, 5, 11, 23, 45, 0)
                .single()
                .expect("valid timestamp"),
        ),
        ..ExecutionOptions::default()
    }
}

pub(super) fn empty_plan() -> ExecutionPlan {
    ExecutionPlan {
        groups: Vec::new(),
        retained_output_keys: HashSet::new(),
        barrier_node_ids: HashSet::new(),
        scheduler: SchedulerPolicy::Sequential,
        sink: SinkPolicy::Memory,
        sink_plan: memory_sink_plan(),
        extra_sink_plans: std::collections::BTreeMap::new(),
        materialization: MaterializationPolicy::Lazy,
        outcome: PolicyOutcome::Supported,
        streaming_mode: StreamingModeSelection {
            mode: StreamingExecutionMode::Memory,
            reason: "streaming was not requested or selected".to_string(),
        },
    }
}

#[test]
fn projects_safe_sink_receipt_and_skips_source_receipts() {
    let digest = "c".repeat(64);
    let source = sample_provider_receipt(
        ExecutionMode::SourceRead,
        ExecutionReceiptStatus::Succeeded,
        Some("redacted:Source:read"),
        Some(&digest),
        vec![],
    );
    let sink = sample_provider_receipt(
        ExecutionMode::SinkWrite,
        ExecutionReceiptStatus::Succeeded,
        Some("redacted:MockValidator:verdict"),
        Some(&digest),
        vec![
            AbiDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: "validation_summary".to_string(),
                message: "evaluated=3 passed=2 failed=1".to_string(),
                path: None,
                row_index: None,
                column: None,
                rule_id: None,
                fix_hint: None,
            },
            AbiDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "rule_failed".to_string(),
                message: "missing required column value".to_string(),
                path: Some("rows[2].department_code".to_string()),
                row_index: Some(2),
                column: Some("department_code".to_string()),
                rule_id: Some("REQ-DEPT-01".to_string()),
                fix_hint: Some("populate department_code from lookup".to_string()),
            },
        ],
    );

    let projected = project_provider_sink_receipts(&[source, sink]);
    assert_eq!(projected.len(), 1);
    let entry = &projected[0];
    assert_eq!(entry.provider, "mock-validator");
    assert_eq!(entry.operation, "dry_run");
    assert_eq!(entry.status, "succeeded");
    assert_eq!(
        entry.endpoint_ref.as_deref(),
        Some("redacted:MockValidator:verdict")
    );
    assert_eq!(entry.output_data_hash.as_deref(), Some(digest.as_str()));
    assert_eq!(entry.diagnostics.len(), 2);
    assert_eq!(entry.diagnostics[0].severity, "info");
    assert_eq!(entry.diagnostics[0].code, "validation_summary");
    assert_eq!(entry.diagnostics[0].path, None);
    assert_eq!(entry.diagnostics[1].severity, "warning");
    assert_eq!(
        entry.diagnostics[1].path.as_deref(),
        Some("rows[2].department_code")
    );
}

#[test]
fn redacts_credentials_urls_private_paths_and_invalid_hashes() {
    let sink = sample_provider_receipt(
        ExecutionMode::SinkWrite,
        ExecutionReceiptStatus::Failed,
        Some("https://alice:hunter2@tenant.example/api"),
        Some("not-a-blake3-hash-password=secret"),
        vec![
            AbiDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: "Bearer leaked-token".to_string(),
                message: "Authorization: Bearer super-secret-jwt-999".to_string(),
                path: Some("/home/operator/.secrets/key.pem".to_string()),
                row_index: Some(0),
                column: Some("/home/operator/.secrets/col.txt".to_string()),
                rule_id: Some("token=secret-rule".to_string()),
                fix_hint: Some("use password=topsecretpassword".to_string()),
            },
            AbiDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: "rule_failed".to_string(),
                message: "connection failed password=topsecretpassword".to_string(),
                path: Some("https://bob:pw123@internal.example/endpoint".to_string()),
                row_index: None,
                column: None,
                rule_id: None,
                fix_hint: None,
            },
            AbiDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: "safe_summary".to_string(),
                message: "evaluated=2 passed=0 failed=2".to_string(),
                path: Some("rows[0].amount".to_string()),
                row_index: None,
                column: None,
                rule_id: None,
                fix_hint: None,
            },
        ],
    );

    let projected = project_provider_sink_receipt(&sink);
    assert_eq!(projected.status, "failed");
    assert!(projected
        .endpoint_ref
        .as_deref()
        .is_some_and(|value| value.starts_with("redacted:provider_endpoint:")));
    assert_eq!(projected.output_data_hash, None);
    assert_eq!(projected.diagnostics[0].code, REDACTED_DIAGNOSTIC);
    assert_eq!(projected.diagnostics[0].message, REDACTED_DIAGNOSTIC);
    assert_eq!(
        projected.diagnostics[0].path.as_deref(),
        Some(REDACTED_DIAGNOSTIC)
    );
    assert_eq!(projected.diagnostics[1].code, "rule_failed");
    assert_eq!(projected.diagnostics[1].message, REDACTED_DIAGNOSTIC);
    assert_eq!(
        projected.diagnostics[1].path.as_deref(),
        Some(REDACTED_DIAGNOSTIC)
    );
    assert_eq!(projected.diagnostics[2].code, "safe_summary");
    assert_eq!(
        projected.diagnostics[2].message,
        "evaluated=2 passed=0 failed=2"
    );
    assert_eq!(
        projected.diagnostics[2].path.as_deref(),
        Some("rows[0].amount")
    );

    let serialized = serde_json::to_string(&projected).expect("serialize projected receipt");
    for forbidden in [
        "hunter2",
        "tenant.example",
        "super-secret-jwt-999",
        "key.pem",
        "topsecretpassword",
        "pw123",
        "internal.example",
        "leaked-token",
    ] {
        assert!(
            !serialized.contains(forbidden),
            "projected receipt must not leak {forbidden}: {serialized}"
        );
    }
}
