use super::super::*;
use super::{empty_plan, sample_provider_receipt, timestamped_options};
use crate::executor::audit_receipt::{
    build_execution_failure_with_provider_receipts, build_execution_failure_with_provider_sinks,
    build_execution_receipt_with_provider_receipts, build_execution_receipt_with_provider_sinks,
    canonicalize_execution_failure_receipt, canonicalize_execution_receipt,
    decode_canonical_execution_failure_receipt, decode_canonical_execution_receipt,
    CacheAuditSummary, ExecutionFailureInput, ExecutionReceiptInput,
};
use crate::executor::frame_digest::FrameDigestMemo;
use crate::executor::planner::ExecutionFacts;
use crate::schema::Pipeline;
use polars::df;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_preserves::PreservesLimits;
use seaglass_registry_model::{
    AbiDiagnostic, DiagnosticSeverity, ExecutionMode, ExecutionReceiptStatus,
};

#[test]
fn canonical_success_and_failure_receipts_roundtrip_provider_sinks() {
    let pipeline = Pipeline::default();
    let frame = SharedDataFrame::from(df!["a" => [1_i64]].expect("frame"));
    let options = timestamped_options();
    let facts = ExecutionFacts::default();
    let plan = empty_plan();
    let memo = FrameDigestMemo::new();
    let sink = project_provider_sink_receipt(&sample_provider_receipt(
        ExecutionMode::SinkWrite,
        ExecutionReceiptStatus::Succeeded,
        Some("redacted:MockValidator:verdict"),
        Some(&"d".repeat(64)),
        vec![AbiDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: "dry_run_summary".to_string(),
            message: "evaluated=1 passed=1 failed=0".to_string(),
            path: None,
            row_index: None,
            column: None,
            rule_id: None,
            fix_hint: None,
        }],
    ));

    let without_sinks = build_execution_receipt_with_provider_sinks(
        ExecutionReceiptInput {
            pipeline: &pipeline,
            final_output: &frame,
            options: &options,
            facts: &facts,
            plan: &plan,
            cache: CacheAuditSummary { hits: 0, misses: 0 },
            diagnostics: &[],
            digest_memo: &memo,
            streamed_output_digest: None,
            rejected_rows: &[],
            export_effects: &[],
        },
        &[],
    )
    .expect("receipt without sinks");
    let without_json = serde_json::to_string(&without_sinks).expect("serialize");
    assert!(
        !without_json.contains("provider_sinks"),
        "empty provider_sinks must be omitted for byte-identical compatibility"
    );

    let with_sinks = build_execution_receipt_with_provider_sinks(
        ExecutionReceiptInput {
            pipeline: &pipeline,
            final_output: &frame,
            options: &options,
            facts: &facts,
            plan: &plan,
            cache: CacheAuditSummary { hits: 0, misses: 0 },
            diagnostics: &[],
            digest_memo: &memo,
            streamed_output_digest: None,
            rejected_rows: &[],
            export_effects: &[],
        },
        std::slice::from_ref(&sink),
    )
    .expect("receipt with sinks");
    assert_ne!(without_sinks.run_id, with_sinks.run_id);
    let canonical = canonicalize_execution_receipt(&with_sinks, PreservesLimits::default())
        .expect("canonicalize success receipt");
    let decoded =
        decode_canonical_execution_receipt(&canonical.packed_bytes, PreservesLimits::default())
            .expect("decode success receipt");
    assert_eq!(decoded, with_sinks);

    let failed_sink = ProviderSinkReceipt {
        status: "failed".to_string(),
        ..sink
    };
    let failure = build_execution_failure_with_provider_sinks(
        ExecutionFailureInput {
            pipeline: &pipeline,
            options: &options,
            facts: &facts,
            failed_phase: "sink",
            error: "provider sink returned failed status",
            diagnostics: &["provider sink returned failed status".to_string()],
            export_effects: &[],
        },
        std::slice::from_ref(&failed_sink),
    )
    .expect("failure receipt with sinks");
    let canonical_failure =
        canonicalize_execution_failure_receipt(&failure.receipt, PreservesLimits::default())
            .expect("canonicalize failure receipt");
    let decoded_failure = decode_canonical_execution_failure_receipt(
        &canonical_failure.packed_bytes,
        PreservesLimits::default(),
    )
    .expect("decode failure receipt");
    assert_eq!(decoded_failure, failure.receipt);
    assert_eq!(decoded_failure.provider_sinks, vec![failed_sink]);
}

#[test]
fn projects_source_receipts_and_roundtrips_with_sinks() {
    let digest = "e".repeat(64);
    let source_raw = sample_provider_receipt(
        ExecutionMode::SourceRead,
        ExecutionReceiptStatus::Succeeded,
        Some("redacted:MockSource:rows"),
        Some(&digest),
        vec![AbiDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: "source_summary".to_string(),
            message: "rows=2 columns=2".to_string(),
            path: None,
            row_index: None,
            column: None,
            rule_id: None,
            fix_hint: None,
        }],
    );
    let sink_raw = sample_provider_receipt(
        ExecutionMode::SinkWrite,
        ExecutionReceiptStatus::Succeeded,
        Some("redacted:MockValidator:verdict"),
        Some(&"f".repeat(64)),
        vec![],
    );
    let projected_sources =
        project_provider_source_receipts(&[source_raw.clone(), sink_raw.clone()]);
    assert_eq!(projected_sources.len(), 1);
    assert_eq!(projected_sources[0].provider, "mock-validator");
    assert_eq!(
        projected_sources[0].output_data_hash.as_deref(),
        Some(digest.as_str())
    );
    let projected_sinks = project_provider_sink_receipts(&[source_raw, sink_raw]);
    assert_eq!(projected_sinks.len(), 1);

    let pipeline = Pipeline::default();
    let frame = SharedDataFrame::from(df!["a" => [1_i64]].expect("frame"));
    let options = timestamped_options();
    let facts = ExecutionFacts::default();
    let plan = empty_plan();
    let memo = FrameDigestMemo::new();

    let sink_only = build_execution_receipt_with_provider_sinks(
        ExecutionReceiptInput {
            pipeline: &pipeline,
            final_output: &frame,
            options: &options,
            facts: &facts,
            plan: &plan,
            cache: CacheAuditSummary { hits: 0, misses: 0 },
            diagnostics: &[],
            digest_memo: &memo,
            streamed_output_digest: None,
            rejected_rows: &[],
            export_effects: &[],
        },
        &projected_sinks,
    )
    .expect("sink-only receipt");
    let sink_only_json = serde_json::to_string(&sink_only).expect("serialize sink-only");
    assert!(!sink_only_json.contains("provider_sources"));

    let both = build_execution_receipt_with_provider_receipts(
        ExecutionReceiptInput {
            pipeline: &pipeline,
            final_output: &frame,
            options: &options,
            facts: &facts,
            plan: &plan,
            cache: CacheAuditSummary { hits: 0, misses: 0 },
            diagnostics: &[],
            digest_memo: &memo,
            streamed_output_digest: None,
            rejected_rows: &[],
            export_effects: &[],
        },
        &projected_sources,
        &projected_sinks,
    )
    .expect("receipt with source and sink");
    assert_ne!(sink_only.run_id, both.run_id);
    let canonical = canonicalize_execution_receipt(&both, PreservesLimits::default())
        .expect("canonicalize both");
    let decoded =
        decode_canonical_execution_receipt(&canonical.packed_bytes, PreservesLimits::default())
            .expect("decode both");
    assert_eq!(decoded, both);
    assert_eq!(decoded.provider_sources, projected_sources);
    assert_eq!(decoded.provider_sinks, projected_sinks);

    let failed_source = ProviderSourceReceipt {
        status: "failed".to_string(),
        ..projected_sources[0].clone()
    };
    let failure = build_execution_failure_with_provider_receipts(
        ExecutionFailureInput {
            pipeline: &pipeline,
            options: &options,
            facts: &facts,
            failed_phase: "input",
            error: "provider source returned failed status",
            diagnostics: &["provider source returned failed status".to_string()],
            export_effects: &[],
        },
        std::slice::from_ref(&failed_source),
        &[],
    )
    .expect("failure receipt with source");
    let canonical_failure =
        canonicalize_execution_failure_receipt(&failure.receipt, PreservesLimits::default())
            .expect("canonicalize source failure");
    let decoded_failure = decode_canonical_execution_failure_receipt(
        &canonical_failure.packed_bytes,
        PreservesLimits::default(),
    )
    .expect("decode source failure");
    assert_eq!(decoded_failure.provider_sources, vec![failed_source]);
}
